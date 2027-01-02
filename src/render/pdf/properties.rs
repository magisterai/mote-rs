//! What a PDF states of itself: its title, its language, and whether it is accessible.
use super::{Objects, structure::Structure};
use crate::layout::{DocumentTextPlan, PageOperation, Role};
use pdf_writer::{Name, Pdf, Ref, TextStr};

pub(super) struct Written<'pages> {
    pub catalog: Ref,
    pub page_tree: Ref,
    pub pages: &'pages [Ref],
    /// Whether the file holds all of its fonts.
    pub is_embedded: bool,
}

pub(super) fn write(
    plan: &DocumentTextPlan,
    structure: Structure,
    written: Written,
    document: &mut Pdf,
    objects: &mut Objects,
    warnings: &mut Vec<String>,
) {
    let title = plan.title.clone().or_else(|| first_heading(plan));
    let silent = structure.undescribed_figures();
    if silent > 0 {
        let figures = if silent == 1 {
            "a figure has".to_owned()
        } else {
            format!("{silent} figures have")
        };
        warnings.push(format!(
            "{figures} no alternative text, and a screen reader cannot tell what is shown"
        ));
    }
    if plan.language.is_none() && !structure.is_empty() {
        warnings.push(
            "the document states no language, and a screen reader may pronounce its text wrongly"
                .into(),
        );
    }
    let is_accessible = silent == 0
        && written.is_embedded
        && plan.language.is_some()
        && title.is_some()
        && !structure.is_empty()
        && !structure.has_loose_links;
    let root = (!structure.is_empty()).then(|| structure.write(document, objects, written.pages));
    let metadata = objects.allocate();
    let described = description(title.as_deref(), is_accessible);
    document.metadata(metadata, described.as_bytes());
    if let Some(title) = &title {
        let information = objects.allocate();
        document.document_info(information).title(TextStr(title));
    }
    let mut catalog = document.catalog(written.catalog);
    catalog.pages(written.page_tree).metadata(metadata);
    if let Some(language) = &plan.language {
        catalog.lang(TextStr(language));
    }
    if let Some(root) = root {
        catalog.pair(Name(b"StructTreeRoot"), root);
        catalog.mark_info().marked(true);
    }
    if title.is_some() {
        catalog.viewer_preferences().display_doc_title(true);
    }
}

/// The words of the first heading, by which a document without a title is known.
fn first_heading(plan: &DocumentTextPlan) -> Option<String> {
    plan.pages.iter().find_map(|page| {
        let is_heading = |operation: &PageOperation| {
            matches!(operation, PageOperation::BeginPart(part)
                if matches!(part.role, Role::Heading(_)))
        };
        let begun = page.operations.iter().position(is_heading)?;
        let lines = page.operations[begun..]
            .iter()
            .take_while(|operation| !matches!(operation, PageOperation::EndPart));
        let words: String = lines
            .filter_map(|operation| match operation {
                PageOperation::Text(index) => Some(&page.lines[*index].line.fragments),
                _ => None,
            })
            .flatten()
            .map(|fragment| fragment.text.as_str())
            .collect();
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        (!words.is_empty()).then_some(words)
    })
}

/// The same as an XMP packet, which alone can claim PDF/UA.
fn description(title: Option<&str>, is_accessible: bool) -> String {
    let title = title
        .and_then(|title| crate::xml::escape(title).ok())
        .map(|title| {
            format!(
                "<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">{title}</rdf:li></rdf:Alt></dc:title>"
            )
        })
        .unwrap_or_default();
    let claim = if is_accessible {
        "<pdfuaid:part>1</pdfuaid:part>"
    } else {
        ""
    };
    format!(
        concat!(
            "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>",
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">",
            "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
            "<rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" ",
            "xmlns:pdfuaid=\"http://www.aiim.org/pdfua/ns/id/\">{title}{claim}</rdf:Description>",
            "</rdf:RDF></x:xmpmeta><?xpacket end=\"r\"?>"
        ),
        title = title,
        claim = claim,
    )
}
