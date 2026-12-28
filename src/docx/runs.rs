use super::{
    Error, check_attributes, diagnostics, run_properties::RunFormatting, styles::Styles,
    whitespace, xml,
};
use crate::model::{Content, ElementKind};

pub(super) fn write_inlines(
    children: &[Content],
    styles: &Styles<'_>,
    resources: &mut super::resources::Resources,
) -> Result<String, Error> {
    validate_controls(children)?;
    let formatting = resources.active_text.clone();
    if formatting.fixed_tabs {
        return write_formatted(children, &formatting, styles, resources);
    }
    write_formatted(
        &whitespace::trim_line_edges(children),
        &formatting,
        styles,
        resources,
    )
}

/// Preserve block boundaries during whitespace trimming before taking their inline text.
pub(super) fn write_flattened_inlines(
    children: &[Content],
    styles: &Styles<'_>,
    resources: &mut super::resources::Resources,
) -> Result<String, Error> {
    validate_controls(children)?;
    let formatting = resources.active_text.clone();
    let children = if formatting.fixed_tabs {
        children.to_vec()
    } else {
        whitespace::trim_line_edges(children)
    };
    write_formatted(
        &flatten_block_content(&children)?,
        &formatting,
        styles,
        resources,
    )
}

fn validate_controls(children: &[Content]) -> Result<(), Error> {
    for child in children {
        if let Content::Element(element) = child {
            let _scope = diagnostics::enter_element(element);
            if matches!(element.kind, ElementKind::LineBreak | ElementKind::Tab) {
                check_attributes(&element.attributes, &[], element.kind.as_text());
                continue;
            }
            validate_controls(&element.children)?;
        }
    }
    Ok(())
}

pub(super) fn write_formatted(
    children: &[Content],
    formatting: &RunFormatting,
    styles: &Styles<'_>,
    resources: &mut super::resources::Resources,
) -> Result<String, Error> {
    let mut result = String::new();
    for child in children {
        let _scope = match child {
            Content::Element(element) => Some(diagnostics::enter_element(element)),
            Content::Text(_) => None,
        };
        match child {
            Content::Text(text) => result.push_str(&write_text(text, formatting, styles)?),
            Content::Element(element)
                if matches!(element.kind, ElementKind::LineBreak | ElementKind::Tab) =>
            {
                result.push_str(if element.kind == ElementKind::Tab {
                    "<w:r><w:tab/></w:r>"
                } else {
                    "<w:r><w:br/></w:r>"
                });
            }
            Content::Element(element)
                if matches!(element.kind, ElementKind::Bookmark | ElementKind::Label) =>
            {
                let (opening, identifier) = super::references::start(element, resources)?;
                result.push_str(&opening);
                if element.kind == ElementKind::Bookmark {
                    result.push_str(&write_formatted(
                        &element.children,
                        formatting,
                        styles,
                        resources,
                    )?);
                }
                result.push_str(&super::references::end(identifier));
            }
            Content::Element(element)
                if matches!(element.kind, ElementKind::Footnote | ElementKind::Endnote) =>
            {
                result.push_str(&super::notes::write_reference(
                    element, formatting, styles, resources,
                )?);
            }
            Content::Element(element) if element.kind == ElementKind::Checkbox => {
                result.push_str(&resources.controls.write_checkbox(
                    &element.attributes,
                    crate::properties::boolean(&element.attributes, "checked"),
                    styles,
                    formatting,
                    &mut resources.warnings,
                )?);
            }
            Content::Element(element) if element.kind == ElementKind::Field => {
                result.push_str(&super::controls::write_field(
                    &element.attributes,
                    formatting,
                    styles,
                )?);
            }
            Content::Element(element) if element.kind == ElementKind::Comment => {
                result.push_str(&super::comments::write_reference(
                    element, formatting, styles, resources,
                )?);
            }
            Content::Element(element) if element.kind == ElementKind::Math => {
                result.push_str(&super::math::write(element, formatting, resources)?);
            }
            Content::Element(element) if element.kind == ElementKind::Reference => {
                result.push_str(&super::references::write(
                    element, formatting, styles, resources,
                )?);
            }
            Content::Element(element) if element.kind == ElementKind::PageNumber => {
                let instruction = if crate::properties::text(&element.attributes, "kind") == "total"
                {
                    "NUMPAGES"
                } else {
                    "PAGE"
                };
                let number_format = crate::properties::text(&element.attributes, "format");
                let format_switch = if number_format.is_empty() {
                    String::new()
                } else {
                    format!(
                        r" \* {}",
                        super::sections::field_number_format(&number_format)
                    )
                };
                let properties = formatting.write(styles)?;
                let properties = if properties.is_empty() {
                    properties
                } else {
                    format!("<w:rPr>{properties}</w:rPr>")
                };
                result.push_str(&format!(r#"<w:fldSimple w:instr=" {instruction}{format_switch} \* MERGEFORMAT "><w:r>{properties}<w:t>1</w:t></w:r></w:fldSimple>"#));
            }
            Content::Element(element) if element.kind == ElementKind::Image => {
                if let Some(image) = super::images::write_run(element, resources)? {
                    result.push_str(&image);
                } else {
                    let label = super::values::first_text(&element.attributes, &["alt", "src"])
                        .unwrap_or_default();
                    result.push_str(&write_text(
                        &format!("[Image: {label}]"),
                        formatting,
                        styles,
                    )?);
                }
            }
            Content::Element(element) if element.kind == ElementKind::Link => {
                check_attributes(
                    &element.attributes,
                    &["url", "title", "tooltip", "target"],
                    "link",
                );
                let url = element
                    .attributes
                    .get("url")
                    .map(crate::model::Value::to_text)
                    .unwrap_or_default();
                if url.is_empty() {
                    result.push_str(&write_formatted(
                        &element.children,
                        formatting,
                        styles,
                        resources,
                    )?);
                } else {
                    let relationship = resources.hyperlink(&url);
                    let mut linked = formatting.clone();
                    linked.apply_character_style("Hyperlink", styles)?;
                    let tooltip = crate::model::link_tooltip(&element.attributes)
                        .map(|tooltip| {
                            super::xml::escape(&tooltip)
                                .map(|tooltip| format!(" w:tooltip=\"{tooltip}\""))
                        })
                        .transpose()?
                        .unwrap_or_default();
                    result.push_str(&format!(
                        "<w:hyperlink r:id=\"{relationship}\"{tooltip} w:history=\"1\">"
                    ));
                    result.push_str(&write_formatted(
                        &element.children,
                        &linked,
                        styles,
                        resources,
                    )?);
                    result.push_str("</w:hyperlink>");
                }
            }
            Content::Element(element) => {
                let formatting = formatting.for_element(element, styles)?;
                result.push_str(&write_formatted(
                    &element.children,
                    &formatting,
                    styles,
                    resources,
                )?);
            }
        }
    }
    Ok(result)
}

pub(super) fn write_text(
    text: &str,
    formatting: &RunFormatting,
    styles: &Styles<'_>,
) -> Result<String, Error> {
    if text.is_empty() {
        return Ok(String::new());
    }
    let mut result = String::from("<w:r>");
    let properties = formatting.write(styles)?;
    if !properties.is_empty() {
        result.push_str(&format!("<w:rPr>{properties}</w:rPr>"));
    }
    for (line_index, line) in text.split('\n').enumerate() {
        if line_index > 0 {
            result.push_str("<w:br/>");
        }
        for (part_index, part) in line.split('\t').enumerate() {
            if part_index > 0 {
                result.push_str(if formatting.fixed_tabs {
                    "<w:t xml:space=\"preserve\">    </w:t>"
                } else {
                    "<w:tab/>"
                });
            }
            if !part.is_empty() {
                result.push_str(&format!(
                    "<w:t xml:space=\"preserve\">{}</w:t>",
                    xml::escape(part)?
                ));
            }
        }
    }
    result.push_str("</w:r>");
    Ok(result)
}

pub(super) fn flatten_block_content(children: &[Content]) -> Result<Vec<Content>, Error> {
    let mut result = Vec::new();
    for child in children {
        if let Content::Element(element) = child
            && element.is_block()
            && !matches!(element.kind, ElementKind::Image | ElementKind::Math)
        {
            let _scope = diagnostics::enter_element(element);
            // Nested block structure supplies inline text without independent
            // paragraph layout or numbering.
            let supported: &[&str] = match element.kind {
                ElementKind::Paragraph
                | ElementKind::Heading
                | ElementKind::Blockquote
                | ElementKind::Divider => {
                    result.extend(flatten_block_content(&element.children)?);
                    continue;
                }
                ElementKind::List | ElementKind::OrderedList => {
                    &["id", "start", "restart", "format", "level"]
                }
                ElementKind::ListItem => &["marker", "level"],
                _ => {
                    return Err(Error::Unsupported(format!(
                        "{} inside inline block content",
                        element.kind.as_text()
                    )));
                }
            };
            check_attributes(&element.attributes, supported, diagnostics::name(element));
            result.extend(flatten_block_content(&element.children)?);
        } else {
            result.push(child.clone());
        }
    }
    Ok(result)
}
