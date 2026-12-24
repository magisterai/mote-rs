use super::{
    Error, block_quotes, check_attributes, headings, lists, numbering::Numbering, paragraphs,
    styles::Styles, xml,
};
use crate::model::{Content, Document, ElementKind, Value};

#[derive(Default)]
pub(super) struct DocumentState {
    pub numbering: Numbering,
    pub table_cell_depth: usize,
    pub figure_depth: usize,
    pub resources: super::resources::Resources,
}

pub(super) fn write_document(
    document: &Document,
    styles: &Styles<'_>,
    state: &mut DocumentState,
) -> Result<String, Error> {
    let body = super::sections::write(document, styles, state)?;
    Ok(format!(
        r#"{}<w:document{attributes}><w:body>{body}</w:body></w:document>"#,
        xml::HEADER,
        attributes = xml::ROOT_ATTRIBUTES
    ))
}

pub(super) fn write_blocks(
    content: &[Content],
    styles: &Styles<'_>,
    state: &mut DocumentState,
) -> Result<String, Error> {
    let mut body = String::new();
    let mut at_flow_start =
        state.table_cell_depth == 0 && state.figure_depth == 0 && !state.resources.notes.writing;
    let mut previous_table = false;
    let mut pending_column_break = false;
    // A page break that follows a paragraph or a heading is written at its
    // end. A paragraph that holds the break alone needs a line of room, and
    // Word leaves a page empty where the page before the break has none.
    let mut after_paragraph = false;
    for content in content {
        if let Some(labels) = crate::references::standalone_labels(content) {
            state.resources.pending_bookmarks.extend(labels);
            continue;
        }
        let Content::Element(element) = content else {
            return Err(Error::Unsupported(
                "top-level text outside a paragraph".into(),
            ));
        };
        let _scope = super::diagnostics::enter_element(element);
        if previous_table && element.kind == ElementKind::Table {
            body.push_str("<w:p/>");
        }
        previous_table = element.kind == ElementKind::Table;
        if element.kind == ElementKind::Break {
            check_attributes(&element.attributes, &["type"], "break");
            let kind = element
                .attributes
                .get("type")
                .map(Value::to_text)
                .unwrap_or_else(|| "page".into());
            let paragraph = break_paragraph(&kind)?;
            if !state.resources.pending_bookmarks.is_empty() {
                let (opening, identifiers) =
                    super::references::start_pending(&mut state.resources)?;
                body.push_str(
                    &paragraph
                        .replacen("<w:p>", &format!("<w:p>{opening}"), 1)
                        .replace(
                            "</w:p>",
                            &format!("{}</w:p>", super::references::end_pending(&identifiers)),
                        ),
                );
                at_flow_start = false;
                continue;
            }
            if pending_column_break {
                body.push_str(break_paragraph("column")?);
            }
            pending_column_break = kind == "column";
            if !pending_column_break {
                if kind == "page" && after_paragraph && body.ends_with("</w:p>") {
                    body.insert_str(
                        body.len() - "</w:p>".len(),
                        "<w:r><w:br w:type=\"page\"/></w:r>",
                    );
                } else {
                    body.push_str(paragraph);
                }
                at_flow_start = false;
            }
            after_paragraph = false;
            continue;
        }
        after_paragraph = false;
        let leading_column_break = std::mem::take(&mut pending_column_break);
        // A block that is written as a paragraph begins with the break. A
        // paragraph that holds the break alone leaves its mark, an empty line,
        // at the head of the next column in Word, and is therefore given the
        // least height.
        let begins_with_break = matches!(
            element.kind,
            ElementKind::Paragraph
                | ElementKind::Heading
                | ElementKind::Blockquote
                | ElementKind::Raw
                | ElementKind::Divider
                | ElementKind::DefinitionList
        ) || crate::drawings::flows(element);
        if leading_column_break && !begins_with_break {
            body.push_str(break_paragraph("column")?);
        }
        let mut numbering_reference = None;
        let attributes = match element.kind {
            ElementKind::Figure => {
                body.push_str(&super::captions::write_figure(element, styles, state)?);
                at_flow_start = false;
                continue;
            }
            ElementKind::Caption => {
                body.push_str(&super::captions::write_caption(
                    element,
                    "figure",
                    &Default::default(),
                    styles,
                    state,
                )?);
                at_flow_start = false;
                continue;
            }
            ElementKind::Table => {
                body.push_str(&super::tables::write(element, styles, state)?);
                at_flow_start = false;
                continue;
            }
            ElementKind::Chart => {
                body.push_str(&super::charts::write(element, &mut state.resources)?);
                at_flow_start = false;
                continue;
            }
            ElementKind::Math => {
                body.push_str(&paragraphs::write(
                    &Default::default(),
                    std::slice::from_ref(content),
                    styles,
                    None,
                    false,
                    &mut state.resources,
                )?);
                at_flow_start = false;
                continue;
            }
            ElementKind::Line => {
                state
                    .resources
                    .warnings
                    .push("DOCX omits standalone line geometry".into());
                if !state.resources.pending_bookmarks.is_empty() {
                    body.push_str(&paragraphs::write(
                        &Default::default(),
                        &[],
                        styles,
                        None,
                        false,
                        &mut state.resources,
                    )?);
                }
                at_flow_start = false;
                continue;
            }
            ElementKind::Shape | ElementKind::Group => {
                body.push_str(&super::shapes::write(
                    element,
                    styles,
                    state,
                    leading_column_break,
                )?);
                at_flow_start = false;
                continue;
            }
            ElementKind::Image => {
                body.push_str(&super::images::write(
                    element,
                    styles,
                    &mut state.resources,
                )?);
                at_flow_start = false;
                continue;
            }
            ElementKind::Raw | ElementKind::Divider | ElementKind::DefinitionList => {
                body.push_str(&super::block_content::write(
                    element,
                    styles,
                    state,
                    leading_column_break,
                )?);
                at_flow_start = false;
                continue;
            }
            ElementKind::Paragraph => element.attributes.clone(),
            ElementKind::Heading => {
                let level = headings::level(element)? - 1;
                numbering_reference = state
                    .numbering
                    .for_heading(element, level)?
                    .map(|identifier| (identifier, level));
                headings::attributes(element, at_flow_start || leading_column_break)?
            }
            ElementKind::Blockquote => {
                body.push_str(&block_quotes::write(
                    element,
                    styles,
                    leading_column_break,
                    state,
                )?);
                at_flow_start = false;
                continue;
            }
            ElementKind::List | ElementKind::OrderedList => {
                body.push_str(&lists::write(element, 0, styles, state)?);
                at_flow_start = false;
                continue;
            }
            _ => {
                return Err(Error::Unsupported(format!(
                    "{} content",
                    element.kind.as_text()
                )));
            }
        };
        body.push_str(&paragraphs::write(
            &attributes,
            &element.children,
            styles,
            numbering_reference,
            leading_column_break,
            &mut state.resources,
        )?);
        at_flow_start = false;
        after_paragraph = true;
    }
    if pending_column_break {
        body.push_str(break_paragraph("column")?);
    }
    if !state.resources.pending_bookmarks.is_empty() {
        body.push_str(&paragraphs::write(
            &Default::default(),
            &[],
            styles,
            None,
            false,
            &mut state.resources,
        )?);
    }
    Ok(body)
}

fn break_paragraph(kind: &str) -> Result<&'static str, Error> {
    match kind {
        "page" => Ok("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>"),
        "column" => Ok(concat!(
            "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"20\" ",
            "w:lineRule=\"exact\"/></w:pPr><w:r><w:br w:type=\"column\"/></w:r></w:p>"
        )),
        // A paragraph that holds a line break alone occupies two lines in Word.
        "line" => Ok("<w:p/>"),
        _ => Err(Error::Unsupported(format!("break type {kind:?}"))),
    }
}
