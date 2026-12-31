use super::{
    Error, numbering, paragraph_properties, run_properties::RunFormatting, runs, styles::Styles,
    xml,
};
use crate::model::{Content, Properties};

pub(super) fn write(
    attributes: &Properties,
    children: &[Content],
    styles: &Styles<'_>,
    numbering_reference: Option<(usize, u8)>,
    leading_column_break: bool,
    resources: &mut super::resources::Resources,
) -> Result<String, Error> {
    write_content(
        attributes,
        children,
        styles,
        numbering_reference,
        leading_column_break,
        resources,
        false,
    )
}

pub(super) fn write_flattened(
    attributes: &Properties,
    children: &[Content],
    styles: &Styles<'_>,
    numbering_reference: Option<(usize, u8)>,
    leading_column_break: bool,
    resources: &mut super::resources::Resources,
) -> Result<String, Error> {
    write_content(
        attributes,
        children,
        styles,
        numbering_reference,
        leading_column_break,
        resources,
        true,
    )
}

fn write_content(
    attributes: &Properties,
    children: &[Content],
    styles: &Styles<'_>,
    numbering_reference: Option<(usize, u8)>,
    leading_column_break: bool,
    resources: &mut super::resources::Resources,
    flatten_blocks: bool,
) -> Result<String, Error> {
    let mut attributes = attributes.clone();
    let first = attributes.remove(crate::contents::FIRST);
    let last = attributes.remove(crate::contents::LAST);
    let is_empty = children
        .iter()
        .all(|child| matches!(child, Content::Text(text) if text.is_empty()));
    let mark = match numbering_reference {
        Some(_) => Some(numbering::item_mark(
            children,
            &resources.active_text,
            styles,
        )?),
        None if is_empty => Some(resources.active_text.clone()),
        None => crate::formatting::lone_empty_span(children)
            .map(|span| resources.active_text.for_element(span, styles))
            .transpose()?,
    };
    let mut paragraph = opening(
        &attributes,
        styles,
        numbering_reference,
        mark.as_ref(),
        resources,
    )?;
    if let Some(levels) = first {
        paragraph.push_str(&format!(
            concat!(
                r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
                r#"<w:r><w:instrText xml:space="preserve"> TOC \o "1-{}" \h \z \u </w:instrText></w:r>"#,
                r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#
            ),
            levels.to_text()
        ));
    }
    let (bookmarks, bookmark_identifiers) = super::references::start_pending(resources)?;
    paragraph.push_str(&bookmarks);
    if leading_column_break {
        paragraph.push_str("<w:r><w:br w:type=\"column\"/></w:r>");
    }
    let write_inlines = if flatten_blocks {
        runs::write_flattened_inlines
    } else {
        runs::write_inlines
    };
    paragraph.push_str(&write_inlines(children, styles, resources)?);
    paragraph.push_str(&super::references::end_pending(&bookmark_identifiers));
    if last.is_some() {
        paragraph.push_str(r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#);
    }
    paragraph.push_str("</w:p>");
    Ok(paragraph)
}

/// The beginning of a paragraph. The mark at its end gives an empty one its height, and a list its
/// number, so that it has the format of the text there.
pub(super) fn opening(
    attributes: &Properties,
    styles: &Styles<'_>,
    numbering_reference: Option<(usize, u8)>,
    mark: Option<&RunFormatting>,
    resources: &mut super::resources::Resources,
) -> Result<String, Error> {
    let mut attributes = attributes.clone();
    for field in remove_run_attributes(&mut attributes) {
        resources.warnings.push(format!("paragraph.{field} is retained but has no editable paragraph effect; use an inline span or a named style"));
    }
    let mut properties = paragraph_properties::children();
    let style = attributes
        .remove("style")
        .map(|value| value.to_text())
        .filter(|name| !name.is_empty());
    if let Some(name) = &style
        && let Some(identifier) = styles.reference(name, "style")
    {
        properties.push(format!(
            "<w:pStyle w:val=\"{}\"/>",
            xml::escape(identifier)?
        ));
    }
    if let Some((identifier, level)) = numbering_reference {
        properties.push(numbering::paragraph_reference(identifier, level));
    }
    if let Some(mark) = mark {
        properties.push(numbering::marker_format(mark, styles)?);
    }
    styles.replace_tabs(&mut attributes, style.as_deref().unwrap_or("Normal"));
    paragraph_properties::collect(&attributes, &mut properties)?;
    let properties = properties.write();
    let mut paragraph = String::from("<w:p>");
    if !properties.is_empty() {
        paragraph.push_str(&format!("<w:pPr>{properties}</w:pPr>"));
    }
    Ok(paragraph)
}

pub(super) fn remove_run_attributes(attributes: &mut Properties) -> Vec<&'static str> {
    crate::properties::PARAGRAPH_RUN_ATTRIBUTES
        .into_iter()
        .filter(|field| attributes.remove(*field).is_some())
        .collect()
}
