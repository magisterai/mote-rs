use super::{
    Error, builtin_styles, check_attributes, configuration, diagnostics, headings,
    paragraph_properties,
    run_properties::{self, RunFormatting},
    values, xml,
};
use crate::{
    contents,
    formatting::{ResolutionIssue, StyleResolver},
    model::{Document, Properties, StyleDeclaration, StyleKind, Unit, Value, normalize_style_name},
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Styles<'document> {
    pub document: &'document Document,
    identifiers: BTreeMap<String, String>,
    builtin_needed: BTreeSet<String>,
}

impl<'document> Styles<'document> {
    pub fn new(document: &'document Document) -> Result<Self, Error> {
        let mut identifiers = BTreeMap::new();
        let mut used = BTreeSet::new();
        for name in document.styles.keys() {
            let base: String = name.chars().filter(char::is_ascii_alphanumeric).collect();
            let base = if base.is_empty() {
                "Style".into()
            } else {
                base
            };
            let mut identifier = base.clone();
            let mut suffix = 2;
            while !used.insert(identifier.clone()) {
                identifier = format!("{base}{suffix}");
                suffix += 1;
            }
            identifiers.insert(name.clone(), identifier);
        }
        for &builtin in builtin_styles::NAMES {
            if !identifiers
                .keys()
                .any(|name| normalize_style_name(name) == normalize_style_name(builtin))
            {
                if !used.insert(builtin.into()) {
                    return Err(Error::InvalidValue(format!(
                        "style identifier collides with {builtin}"
                    )));
                }
                identifiers.insert(builtin.into(), builtin.into());
            }
        }
        let result = Self {
            document,
            identifiers,
            builtin_needed: builtin_styles::needed(document)?,
        };
        for declaration in document.styles.values() {
            result.resolved_run(&declaration.name)?;
        }
        Ok(result)
    }

    fn declared_or_built_in(&self, name: &str) -> Option<&str> {
        if let Some(identifier) = self.identifiers.get(name) {
            return Some(identifier);
        }
        let normalized = normalize_style_name(name);
        if normalized.is_empty() {
            return None;
        }
        self.identifiers
            .iter()
            .find(|(candidate, _)| normalize_style_name(candidate) == normalized)
            .map(|(_, identifier)| identifier.as_str())
    }

    /// The identifier of a style that the document declares or the writer supplies.
    pub fn identifier(&self, name: &str) -> Result<&str, Error> {
        self.declared_or_built_in(name)
            .ok_or_else(|| Error::Unsupported(format!("unresolved style reference {name:?}")))
    }

    /// The identifier of the style that an authored attribute names. A name that
    /// no style bears is reported and yields nothing, so that the reference is
    /// left out, as the native and the presentation outputs leave an undeclared
    /// style without effect.
    pub fn reference(&self, name: &str, attribute: &str) -> Option<&str> {
        let identifier = self.declared_or_built_in(name);
        if identifier.is_none() {
            diagnostics::ignore_undeclared_style(attribute, name);
        }
        identifier
    }

    /// Whether a style is based on itself, which is reported.
    fn is_cyclic(&self, name: &str) -> bool {
        let issues = StyleResolver::new(self.document).resolve_style(name).issues;
        let is_cyclic = issues
            .iter()
            .any(|issue| matches!(issue, ResolutionIssue::CyclicStyle(_)));
        if is_cyclic {
            super::diagnostics::ignore("style", "based_on", "the style is based on itself");
        }
        is_cyclic
    }

    /// Whether `Normal` gives paragraphs a space before them.
    pub fn spaces_before(&self) -> bool {
        let normal = StyleResolver::new(self.document).resolve_style("Normal");
        let paragraph = &normal.paragraph;
        let nested = crate::properties::object(paragraph, "spacing");
        let stated = paragraph.get("spacing_before").or_else(|| {
            let spacing = nested?;
            spacing
                .get("before")
                .or_else(|| spacing.get("spacing_before"))
        });
        stated.is_some_and(|before| values::twips(before).is_ok_and(|before| before > 0))
    }

    /// Clears the tab stops of a style where others are stated in their place, since Word adds
    /// those to the ones that it has.
    pub fn replace_tabs(&self, properties: &mut Properties, style: &str) {
        let positions = |value: &Value| -> Vec<i64> {
            let stops = paragraph_properties::tab_stops(value).unwrap_or_default();
            let position = |stop| paragraph_properties::tab_position(stop).ok();
            stops.iter().filter_map(position).collect()
        };
        let Some(own) = properties.get("tabs") else {
            return;
        };
        // The styles that Word supplies are based on the common one.
        let is_supplied = !style.is_empty() && !self.declared(style);
        let style = if is_supplied { "Normal" } else { style };
        let inherited = StyleResolver::new(self.document).resolve_style(style);
        let mut cleared = inherited
            .paragraph
            .get("tabs")
            .map(positions)
            .unwrap_or_default();
        let kept = positions(own);
        cleared.retain(|position| !kept.contains(position));
        if cleared.is_empty() {
            return;
        }
        let mut stops = paragraph_properties::tab_stops(own).unwrap_or_default();
        stops.extend(cleared.into_iter().map(|position| {
            let value = position as f64 / 20.0;
            let unit = Unit::Point;
            Properties::from([
                ("position".into(), Value::Length { value, unit }),
                ("alignment".into(), Value::String("clear".into())),
            ])
        }));
        let stops = stops.into_iter().map(Value::Object).collect();
        properties.insert("tabs".into(), Value::Array(stops));
    }

    pub fn resolved_run(&self, name: &str) -> Result<Properties, Error> {
        self.identifier(name)?;
        let resolved = StyleResolver::new(self.document).resolve_style(name);
        if !self.declared(name)
            && matches!(
                builtin_styles::canonical_name(name),
                Some("Code" | "Hyperlink")
            )
        {
            return Ok(builtin_styles::run_properties(name));
        }
        Ok(resolved.run)
    }

    pub fn write(&self) -> Result<String, Error> {
        let mut content = configuration::document_defaults(self.document)?;
        if !self.declared("Normal") {
            content.push_str("<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>");
        }
        for level in 1..=6 {
            let name = format!("Heading{level}");
            if self.builtin_needed.contains(&name) && !self.declared(&name) {
                content.push_str(&builtin_styles::write_heading(
                    level,
                    self.identifier("Normal")?,
                ));
            }
        }
        for level in 1..=6 {
            let heading = format!("Heading{level}");
            let name = format!("{heading}{}", headings::UNLISTED);
            if self.builtin_needed.contains(&name) && !self.declared(&name) {
                content.push_str(&format!(r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="{name}"><w:name w:val="Heading {level} Unlisted"/><w:basedOn w:val="{}"/><w:next w:val="{}"/><w:pPr><w:outlineLvl w:val="9"/></w:pPr></w:style>"#, self.identifier(&heading)?, self.identifier("Normal")?));
            }
        }
        if self.builtin_needed.contains("Hyperlink") && !self.declared("Hyperlink") {
            content.push_str("<w:style w:type=\"character\" w:styleId=\"Hyperlink\"><w:name w:val=\"Hyperlink\"/><w:uiPriority w:val=\"99\"/><w:unhideWhenUsed/><w:rPr><w:color w:val=\"0563C1\"/><w:u w:val=\"single\"/></w:rPr></w:style>");
        }
        for name in ["Header", "Footer"] {
            if self.builtin_needed.contains(name) && !self.declared(name) {
                content.push_str(&format!(r#"<w:style w:type="paragraph" w:styleId="{name}"><w:name w:val="{name}"/><w:basedOn w:val="{}"/><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr><w:rPr><w:color w:val="6B7280"/></w:rPr></w:style>"#, self.identifier("Normal")?));
            }
        }
        for level in 1..=9 {
            let name = format!("TOC{level}");
            if self.builtin_needed.contains(&name) && !self.declared(&name) {
                let after = contents::SPACE_AFTER * 20.0;
                let left = contents::LEVEL_INDENT * 20.0 * f64::from(level - 1);
                content.push_str(&format!(r#"<w:style w:type="paragraph" w:styleId="{name}"><w:name w:val="toc {level}"/><w:basedOn w:val="{normal}"/><w:next w:val="{normal}"/><w:uiPriority w:val="39"/><w:unhideWhenUsed/><w:pPr><w:spacing w:after="{after}"/><w:ind w:left="{left}"/></w:pPr></w:style>"#, normal = self.identifier("Normal")?));
            }
        }
        if self.builtin_needed.contains("Caption") && !self.declared("Caption") {
            content.push_str(&format!("<w:style w:type=\"paragraph\" w:styleId=\"Caption\"><w:name w:val=\"Caption\"/><w:basedOn w:val=\"{}\"/><w:pPr><w:spacing w:after=\"160\" w:line=\"276\" w:lineRule=\"auto\"/></w:pPr><w:rPr><w:i/><w:iCs/><w:color w:val=\"666666\"/></w:rPr></w:style>", self.identifier("Normal")?));
        }
        if self.builtin_needed.contains("BlockQuote") && !self.declared("BlockQuote") {
            let formatting = RunFormatting {
                properties: builtin_styles::run_properties("BlockQuote"),
                ..RunFormatting::default()
            };
            content.push_str(&format!("<w:style w:type=\"paragraph\" w:styleId=\"BlockQuote\"><w:name w:val=\"Block Quote\"/><w:basedOn w:val=\"{}\"/><w:pPr><w:spacing w:before=\"120\" w:after=\"120\" w:line=\"276\" w:lineRule=\"auto\"/><w:ind w:left=\"720\"/></w:pPr><w:rPr>{}</w:rPr></w:style>", self.identifier("Normal")?, formatting.write_declaration(self)?));
        }
        for name in ["HorizontalRule", "DefinitionTerm", "Definition"] {
            if self.builtin_needed.contains(name) && !self.declared(name) {
                content.push_str(&super::block_content::write_style(name, self)?);
            }
        }
        if self.builtin_needed.contains("Code") && !self.declared("Code") {
            let formatting = RunFormatting {
                properties: self.resolved_run("Code")?,
                ..RunFormatting::default()
            };
            content.push_str(&format!("<w:style w:type=\"character\" w:styleId=\"Code\"><w:name w:val=\"Code\"/><w:rPr>{}</w:rPr></w:style>", formatting.write_declaration(self)?));
        }
        if self.builtin_needed.contains("CodeBlock") && !self.declared("CodeBlock") {
            content.push_str(&super::block_content::write_style("CodeBlock", self)?);
        }
        for declaration in self.document.styles.values() {
            content.push_str(&self.write_declaration(declaration)?);
        }
        Ok(xml::word_part("styles", &content))
    }

    fn declared(&self, name: &str) -> bool {
        self.document
            .styles
            .keys()
            .any(|candidate| normalize_style_name(candidate) == normalize_style_name(name))
    }

    fn write_declaration(&self, declaration: &StyleDeclaration) -> Result<String, Error> {
        let _scope = diagnostics::enter("style", declaration.source_location.as_ref());
        if declaration.kind == StyleKind::Table {
            return super::tables::write_style(declaration, self);
        }
        let mut accepted = paragraph_properties::ATTRIBUTES.to_vec();
        accepted.extend_from_slice(run_properties::ATTRIBUTES);
        accepted.extend_from_slice(&[
            "type",
            "based_on",
            "next",
            "link",
            "paragraph",
            "run",
            "background",
            "first_line_indent",
            "hanging_indent",
            "table",
        ]);
        check_attributes(&declaration.properties, &accepted, "style");
        let default = if declaration.name == "Normal" && declaration.kind == StyleKind::Paragraph {
            " w:default=\"1\""
        } else {
            ""
        };
        let mut result = format!(
            "<w:style w:type=\"{}\"{default} w:styleId=\"{}\"><w:name w:val=\"{}\"/>",
            declaration.kind.as_text(),
            xml::escape(self.identifier(&declaration.name)?)?,
            xml::escape(&word_name(&declaration.name))?
        );
        for (name, word_name) in [("based_on", "basedOn"), ("next", "next"), ("link", "link")] {
            if let Some(reference) = declaration
                .properties
                .get(name)
                .map(Value::to_text)
                .filter(|name| !name.is_empty())
                && let Some(identifier) = self.reference(&reference, name)
                && !(name == "based_on" && self.is_cyclic(&declaration.name))
            {
                result.push_str(&format!(
                    "<w:{word_name} w:val=\"{}\"/>",
                    xml::escape(identifier)?
                ));
            }
        }
        if declaration.kind == StyleKind::Paragraph {
            result.push_str("<w:qFormat/>");
            let mut paragraph_fields = paragraph_properties::ATTRIBUTES.to_vec();
            paragraph_fields.extend_from_slice(&[
                "background",
                "first_line_indent",
                "hanging_indent",
            ]);
            let mut properties = declaration_group(declaration, "paragraph", &paragraph_fields)?;
            let parent = crate::properties::text(&declaration.properties, "based_on");
            self.replace_tabs(&mut properties, &parent);
            let paragraph = paragraph_properties::write_declaration(&properties)?;
            if !paragraph.is_empty() {
                result.push_str(&format!("<w:pPr>{paragraph}</w:pPr>"));
            }
        } else if declaration.properties.contains_key("paragraph") {
            super::diagnostics::ignore("style", "paragraph", "a character style has no paragraph");
        }
        let mut run_fields = run_properties::ATTRIBUTES.to_vec();
        run_fields.extend_from_slice(&["fill", "background"]);
        let run = declaration_group(declaration, "run", &run_fields)?;
        let formatting = RunFormatting {
            properties: run,
            ..RunFormatting::default()
        };
        let properties = formatting.write_declaration(self)?;
        if !properties.is_empty() {
            result.push_str(&format!("<w:rPr>{properties}</w:rPr>"));
        }
        result.push_str("</w:style>");
        Ok(result)
    }
}

/// The name by which Word knows a style of its own for headings, contents or notes.
fn word_name(name: &str) -> String {
    let normalized = normalize_style_name(name);
    let level = normalized
        .strip_prefix("heading")
        .and_then(|level| level.parse().ok());
    let note = crate::notes::STYLES
        .iter()
        .find(|(_, name)| normalize_style_name(name) == normalized);
    if let Some((_, name)) = note {
        return format!("{} text", name.to_lowercase());
    }
    match (level, contents::style_level(&normalized)) {
        (Some(level @ 1..=9), _) => format!("heading {level}"),
        (_, Some(level)) => format!("toc {level}"),
        _ => name.into(),
    }
}

fn declaration_group(
    declaration: &StyleDeclaration,
    group: &str,
    fields: &[&str],
) -> Result<Properties, Error> {
    let mut result: Properties = declaration
        .properties
        .iter()
        .filter(|(name, _)| fields.contains(&name.as_str()))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    if let Some(nested) = declaration.properties.get(group) {
        result.extend(values::object(nested)?.clone());
    }
    Ok(result)
}
