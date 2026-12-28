use super::{Error, check_attributes, fonts, styles::Styles, values, xml};
use crate::{
    drawings::drawingml::{polar, thousandths},
    layout::TextStyle,
    model::{Element, ElementKind, Properties, Value},
    text_effects,
};

pub(super) const ATTRIBUTES: &[&str] = &[
    "font",
    "size",
    "color",
    "highlight",
    "bold",
    "italic",
    "underline",
    "small_caps",
    "strike",
    "double_strike",
    "capitalization",
    "letter_spacing",
    "opacity",
    "shadow",
];

#[derive(Clone, Default)]
pub(super) struct RunFormatting {
    pub properties: Properties,
    pub character_style: Option<String>,
    pub fixed_tabs: bool,
    pub underline_style: String,
    pub underline_color: String,
    pub subscript: bool,
    pub superscript: bool,
}

impl RunFormatting {
    pub fn for_element(&self, element: &Element, styles: &Styles<'_>) -> Result<Self, Error> {
        let mut result = self.clone();
        match element.kind {
            ElementKind::Span => {
                let mut supported = ATTRIBUTES.to_vec();
                supported.extend(["style", "preserve_space"]);
                supported.extend([text_effects::SIZE, text_effects::COLOR]);
                check_attributes(&element.attributes, &supported, "span");
                if let Some(name) = element
                    .attributes
                    .get("style")
                    .map(Value::to_text)
                    .filter(|name| !name.is_empty())
                {
                    result.apply_character_style(&name, styles)?;
                }
                result.properties.extend(
                    element
                        .attributes
                        .iter()
                        .filter(|(name, value)| {
                            (ATTRIBUTES.contains(&name.as_str())
                                || [text_effects::SIZE, text_effects::COLOR]
                                    .contains(&name.as_str()))
                                && !(name.as_str() == "font" && value.to_text().is_empty())
                        })
                        .map(|(name, value)| (name.clone(), value.clone())),
                );
            }
            ElementKind::Strong | ElementKind::Emphasis => {
                check_attributes(&element.attributes, &[], element.kind.as_text());
                let property = if element.kind == ElementKind::Strong {
                    "bold"
                } else {
                    "italic"
                };
                result
                    .properties
                    .insert(property.into(), Value::Boolean(true));
            }
            ElementKind::Underline => {
                let mut supported = ATTRIBUTES.to_vec();
                supported.push("style");
                check_attributes(&element.attributes, &supported, "underline");
                result
                    .properties
                    .insert("underline".into(), Value::Boolean(true));
                result.properties.extend(
                    element
                        .attributes
                        .iter()
                        .filter(|(name, _)| ATTRIBUTES.contains(&name.as_str()))
                        .map(|(name, value)| (name.clone(), value.clone())),
                );
                if let Some(value) = element.attributes.get("style") {
                    result.underline_style = value.to_text();
                }
                result.underline_color = element
                    .attributes
                    .get("color")
                    .map(values::color)
                    .transpose()?
                    .unwrap_or_default();
            }
            ElementKind::Strike
            | ElementKind::Highlight
            | ElementKind::SmallCaps
            | ElementKind::Subscript
            | ElementKind::Superscript => {
                let mut allowed = vec!["style", "font", "size", "color"];
                match element.kind {
                    ElementKind::Strike => allowed.push("kind"),
                    ElementKind::Highlight => allowed.push("fill"),
                    _ => {}
                }
                check_attributes(&element.attributes, &allowed, element.kind.as_text());
                match element.kind {
                    ElementKind::Strike => {
                        let name =
                            if crate::properties::text(&element.attributes, "kind") == "double" {
                                "double_strike"
                            } else {
                                "strike"
                            };
                        result.properties.insert(name.into(), Value::Boolean(true));
                    }
                    ElementKind::SmallCaps => {
                        result
                            .properties
                            .insert("small_caps".into(), Value::Boolean(true));
                    }
                    ElementKind::Subscript | ElementKind::Superscript => {
                        result.subscript = element.kind == ElementKind::Subscript;
                        result.superscript = !result.subscript;
                    }
                    ElementKind::Highlight => {
                        result.properties.remove("highlight");
                        if let Some(fill) = element.attributes.get("fill") {
                            result.properties.insert("highlight".into(), fill.clone());
                        }
                    }
                    _ => unreachable!(),
                }
            }
            ElementKind::Code | ElementKind::Raw => {
                check_attributes(
                    &element.attributes,
                    &["style", "preserve_space", "language"],
                    "code",
                );
                let name = element
                    .attributes
                    .get("style")
                    .map(Value::to_text)
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| "Code".into());
                result.apply_character_style(&name, styles)?;
                if let Some(preserve_space) = element.attributes.get("preserve_space")
                    && values::boolean(preserve_space)?
                {
                    result.fixed_tabs = true;
                }
            }
            _ => {
                return Err(Error::Unsupported(format!(
                    "{} inline content",
                    element.kind.as_text()
                )));
            }
        }
        Ok(result)
    }

    pub(super) fn apply_character_style(
        &mut self,
        name: &str,
        styles: &Styles<'_>,
    ) -> Result<(), Error> {
        let Some(identifier) = styles.reference(name, "style") else {
            return Ok(());
        };
        let supplied = styles.resolved_run(name)?;
        self.character_style = Some(identifier.into());
        // Character styles replace only the inherited direct properties they supply.
        if supplied
            .get("font")
            .is_some_and(|value| !value.to_text().is_empty())
        {
            self.properties.remove("font");
        }
        for property in ["size", "color", "underline"]
            .iter()
            .chain(&text_effects::ATTRIBUTES)
            .copied()
        {
            if supplied.contains_key(property) {
                self.properties.remove(property);
            }
        }
        // Word reverses these where the style of the paragraph or of the table states
        // them as well, unless the run states them itself.
        for property in ["bold", "italic", "small_caps"] {
            if let Some(value) = supplied.get(property) {
                self.properties.insert(property.into(), value.clone());
            }
        }
        if supplied.contains_key("underline") {
            self.underline_style.clear();
            self.underline_color.clear();
        }
        if ["fill", "background", "highlight"]
            .iter()
            .any(|name| supplied.contains_key(*name))
        {
            self.properties.remove("highlight");
        }
        if supplied.contains_key("strike") || supplied.contains_key("double_strike") {
            self.properties.remove("strike");
            self.properties.remove("double_strike");
        }
        Ok(())
    }

    pub fn write(&self, styles: &Styles<'_>) -> Result<String, Error> {
        self.write_properties(styles, false)
    }

    pub fn write_declaration(&self, styles: &Styles<'_>) -> Result<String, Error> {
        self.write_properties(styles, true)
    }

    fn write_properties(&self, styles: &Styles<'_>, declaration: bool) -> Result<String, Error> {
        let mut supported = ATTRIBUTES.to_vec();
        if declaration {
            supported.extend_from_slice(&["fill", "background"]);
        }
        supported.extend([text_effects::SIZE, text_effects::COLOR]);
        check_attributes(&self.properties, &supported, "run");
        let mut result = String::new();
        if let Some(name) = &self.character_style {
            result.push_str(&format!("<w:rStyle w:val=\"{}\"/>", xml::escape(name)?));
        }
        if let Some(name) = self.properties.get("font") {
            result.push_str(&fonts::run_fonts(styles.document, &name.to_text())?);
        }
        let mut toggled = self.properties.clone();
        if let Some(capitalization) = toggled.get("capitalization") {
            let is_upper = capitalization.to_text() == "upper";
            toggled.insert("capitalization".into(), Value::Boolean(is_upper));
        }
        for (name, word_names) in [
            ("bold", &["b", "bCs"][..]),
            ("italic", &["i", "iCs"][..]),
            ("capitalization", &["caps"][..]),
            ("small_caps", &["smallCaps"][..]),
            ("strike", &["strike"][..]),
            ("double_strike", &["dstrike"][..]),
        ] {
            if let Some(value) = toggled.get(name) {
                let enabled = values::boolean(value)?;
                for word_name in word_names {
                    result.push_str(&if enabled {
                        format!("<w:{word_name}/>")
                    } else {
                        format!("<w:{word_name} w:val=\"0\"/>")
                    });
                }
            }
        }
        if let Some(color) = self.properties.get("color") {
            result.push_str(&format!("<w:color w:val=\"{}\"/>", values::color(color)?));
        }
        if let Some(units) =
            crate::drawings::length_in_drawing_units(self.properties.get("letter_spacing"))
        {
            let twips = (units as f64 / 635.0).round();
            result.push_str(&format!("<w:spacing w:val=\"{twips}\"/>"));
        }
        if declaration {
            for name in ["fill", "background", "highlight"] {
                if let Some(color) = self.properties.get(name) {
                    result.push_str(&shading(color)?);
                }
            }
        }
        if let Some(size) = self.properties.get("size") {
            let size = values::half_points(size)?;
            if declaration && size == 0 {
                return Err(Error::InvalidValue(
                    "declared Word style size must be positive".into(),
                ));
            }
            if size > 0 {
                result.push_str(&format!(
                    "<w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/>"
                ));
            }
        }
        if let Some(underline) = self.properties.get("underline") {
            let enabled = values::boolean(underline)?;
            let underline = if enabled {
                values::underline_style(&self.underline_style)
            } else {
                "none"
            };
            let color = if enabled && !self.underline_color.is_empty() {
                format!(" w:color=\"{}\"", xml::escape(&self.underline_color)?)
            } else {
                String::new()
            };
            result.push_str(&format!("<w:u w:val=\"{underline}\"{color}/>"));
        }
        if self.subscript {
            result.push_str("<w:vertAlign w:val=\"subscript\"/>");
        }
        if self.superscript {
            result.push_str("<w:vertAlign w:val=\"superscript\"/>");
        }
        if !declaration && let Some(highlight) = self.properties.get("highlight") {
            result.push_str(&shading(highlight)?);
        }
        let mut style = TextStyle::default();
        text_effects::apply(&mut style, &self.properties, true);
        let known = |known: &str, stated: &str| {
            let value = self.properties.get(known);
            value.or_else(|| self.properties.get(stated)).cloned()
        };
        if let Some(size) =
            crate::drawings::length_in_drawing_units(known(text_effects::SIZE, "size").as_ref())
        {
            style.measurement.size_points = size as f64 / 12700.0;
        }
        style.color = known(text_effects::COLOR, "color")
            .map(|color| values::color(&color))
            .transpose()?
            .unwrap_or_else(|| "000000".into());
        result.push_str(&effects(&style));
        Ok(result)
    }
}

/// The opacity and the shadow of a text, of which Word states the transparency. Word
/// scales a shadow by the size of its text, which the values written undo.
pub(super) fn effects(style: &TextStyle) -> String {
    let transparency = |alpha: u8| 100_000 - thousandths(alpha);
    let mut output = String::new();
    if let Some(shadow) = &style.shadow {
        let scale = text_effects::word_scale(style.full_size());
        let [blur, distance, direction] = polar(shadow, scale);
        output.push_str(&format!(
            concat!(
                r#"<w14:shadow w14:blurRad="{}" w14:dist="{}" w14:dir="{}" w14:sx="100000" "#,
                r#"w14:sy="100000" w14:kx="0" w14:ky="0" w14:algn="tl">"#,
                r#"<w14:srgbClr w14:val="{}"><w14:alpha w14:val="{}"/></w14:srgbClr></w14:shadow>"#
            ),
            blur,
            distance,
            direction,
            shadow.color,
            transparency(shadow.alpha)
        ));
    }
    if style.alpha < 255 {
        output.push_str(&format!(
            concat!(
                r#"<w14:textFill><w14:solidFill><w14:srgbClr w14:val="{}">"#,
                r#"<w14:alpha w14:val="{}"/></w14:srgbClr></w14:solidFill></w14:textFill>"#
            ),
            style.color,
            transparency(style.alpha)
        ));
    }
    output
}

fn shading(color: &Value) -> Result<String, Error> {
    Ok(format!(
        "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"/>",
        values::color(color)?
    ))
}
