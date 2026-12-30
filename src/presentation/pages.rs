//! The parts of a source in their order: text that makes its own pages, and
//! pages without a body, on which each thing stands where it is put. Every
//! output starts from these parts.
use crate::{
    layout::{LayoutStyleResolver, PageGeometry},
    model::{Content, Document, Element, ElementKind, Properties, Section, Unit, Value},
    properties::text,
};

/// The arguments of a section that concern the pages without a body in it.
pub(crate) const PAGE_ARGUMENTS: [&str; 5] =
    ["title", "background", "layout", "duration", "advance_after"];

/// The arguments of `document` that the pages of a source take. A title is that
/// of a single page.
pub(crate) fn document_arguments(document: &Document) -> Vec<&'static str> {
    let mut arguments = vec![
        "page",
        "margin",
        "columns",
        "default_font",
        "default_size",
        "default_tab",
        "language",
        "body",
        "background",
    ];
    if parts(document).is_some() {
        arguments.extend(&PAGE_ARGUMENTS[1..]);
    }
    arguments
}

/// Divides a document into its parts. Each page without a body is a section of
/// its own, which holds one slide. Returns nothing where the whole document is
/// text, and its sections are the parts.
pub(crate) fn parts(document: &Document) -> Option<Vec<Section>> {
    let sections = sections(document);
    let has_body = |section: &Section| section.body.unwrap_or(document.body());
    if sections.iter().all(has_body) {
        return None;
    }
    let mut parts = Vec::new();
    for section in sections.iter() {
        if has_body(section) {
            parts.push(section.clone());
            continue;
        }
        for (index, content) in section.content.split(Content::is_page_break).enumerate() {
            let mut part = page(document, section, content, index == 0);
            if index > 0 {
                part.page_numbering = Properties::new();
            }
            // Each page is a section of its own, and only the first of them is the
            // first page of the section.
            for story in [&mut part.header, &mut part.footer] {
                let first = story.first.take().filter(|_| index == 0);
                if let Some(first) = first {
                    *story = *first;
                }
            }
            parts.push(part);
        }
    }
    Some(parts)
}

/// A document as PPTX holds it. One that is text alone is divided into pages without
/// a body: one for each heading of the first level and for each page break.
pub(crate) fn slides_of(document: &Document) -> std::borrow::Cow<'_, Document> {
    if parts(document).is_some() {
        return std::borrow::Cow::Borrowed(document);
    }
    let begins_page = |node: &Content| {
        matches!(node, Content::Element(element) if element.kind == ElementKind::Heading
            && matches!(text(&element.attributes, "level").as_str(), "" | "1"))
    };
    let mut pages = Vec::new();
    for section in sections(document).iter() {
        let mut page = Section {
            body: Some(false),
            page: Properties::from([("size".into(), Value::String("16:9".into()))]),
            content: Vec::new(),
            ..section.clone()
        };
        let segments = section.content.split(Content::is_page_break);
        for content in segments.flat_map(|segment| segment.chunk_by(|_, next| !begins_page(next))) {
            if content.iter().any(Content::is_meaningful) {
                page.content = content.to_vec();
                pages.push(page.clone());
                page.properties.remove("title");
            }
        }
        if pages.is_empty() {
            pages.push(page);
        }
    }
    std::borrow::Cow::Owned(Document {
        sections: pages,
        ..document.clone()
    })
}

/// A document without any text with a body states the font of a slide for all that it
/// shows, its headers and footers too, where it states none itself.
pub(crate) fn with_font(document: &Document) -> std::borrow::Cow<'_, Document> {
    let is_deck =
        parts(document).is_some_and(|parts| parts.iter().all(|part| part.body == Some(false)));
    if !is_deck || document.defaults.contains_key("default_font") {
        return std::borrow::Cow::Borrowed(document);
    }
    let declared = ["body", "default"]
        .into_iter()
        .find(|name| document.fonts.contains_key(*name));
    let mut document = document.clone();
    document.defaults.insert(
        "default_font".into(),
        Value::String(declared.unwrap_or(super::BODY_FONT).into()),
    );
    std::borrow::Cow::Owned(document)
}

/// The sections of a document, of which one that states none is a single one.
pub(crate) fn sections(document: &Document) -> std::borrow::Cow<'_, [Section]> {
    if !document.sections.is_empty() {
        return std::borrow::Cow::Borrowed(&document.sections);
    }
    std::borrow::Cow::Owned(vec![Section {
        page: document.page.clone(),
        margin: document.margin.clone(),
        columns: document.columns.clone(),
        content: document.content.clone(),
        ..Default::default()
    }])
}

/// What lies behind the pages of the sections through which text flows: an empty
/// page with the background, for each section that has one.
pub(crate) fn backdrops(document: &Document, sections: &[Section]) -> Vec<Option<Section>> {
    let backdrop = |section: &Section| {
        let is_stated = section.properties.contains_key("background")
            || document.properties.contains_key("background");
        (is_stated && section.body.unwrap_or(document.body())).then(|| {
            let plain = Section {
                header: Default::default(),
                footer: Default::default(),
                ..section.clone()
            };
            page(document, &plain, &[], false)
        })
    };
    sections.iter().map(backdrop).collect()
}

/// Takes the notes from a page, and returns their text: a paragraph for each of
/// their blocks.
pub(crate) fn take_notes(slide: &mut Element) -> String {
    let mut paragraphs = Vec::new();
    slide.children.retain(|node| match node {
        Content::Element(notes) if notes.kind == ElementKind::Notes => {
            collect_paragraphs(&notes.children, &mut paragraphs);
            false
        }
        _ => true,
    });
    paragraphs.retain(|paragraph| !paragraph.trim().is_empty());
    paragraphs.join("\n\n")
}

fn collect_paragraphs(content: &[Content], paragraphs: &mut Vec<String>) {
    for node in content {
        match node {
            Content::Element(element)
                if matches!(
                    element.kind,
                    ElementKind::List | ElementKind::OrderedList | ElementKind::Blockquote
                ) =>
            {
                collect_paragraphs(&element.children, paragraphs);
            }
            _ => paragraphs.push(crate::tables::plain_text(std::slice::from_ref(node))),
        }
    }
}

/// Returns the document of the parts through which text flows.
pub(crate) fn text_of(document: &Document, parts: &[Section]) -> Document {
    let sections: Vec<_> = parts
        .iter()
        .filter(|part| part.body != Some(false))
        .cloned()
        .collect();
    Document {
        content: sections
            .iter()
            .flat_map(|section| section.content.iter().cloned())
            .collect(),
        sections,
        ..document.clone()
    }
}

/// Whether a page without a body states its number.
pub(crate) fn state_numbers(parts: &[Section]) -> bool {
    parts.iter().any(|part| {
        part.body == Some(false) && crate::layout::fields::holds_page_number(&part.content)
    })
}

/// Returns the numbers of the pages without a body in a plan of the parts, or
/// none where no such page states its number.
pub(crate) fn numbers(parts: &[Section], plan: &crate::layout::DocumentTextPlan) -> Vec<usize> {
    if !state_numbers(parts) {
        return Vec::new();
    }
    plan.pages
        .iter()
        .filter(|page| page.without_body)
        .map(|page| page.page_number)
        .collect()
}

pub(crate) fn blank(children: Vec<Content>) -> Element {
    Element {
        source_name: None,
        source_location: None,
        kind: ElementKind::Slide,
        attributes: Properties::new(),
        children,
    }
}

/// The section of one page, whose slide takes the page arguments from the
/// section, or else from the document. The first page of a section has its title.
fn page(document: &Document, section: &Section, content: &[Content], is_first: bool) -> Section {
    let mut slide = blank(content.to_vec());
    for name in PAGE_ARGUMENTS {
        let stated = section.properties.get(name);
        let stated = match name {
            "title" => stated.filter(|_| is_first),
            // That of the document gives way to the background of a layout.
            "background" => stated,
            _ => stated.or_else(|| document.properties.get(name)),
        };
        if let Some(value) = stated {
            slide.attributes.insert(name.into(), value.clone());
        }
    }
    slide.source_name = section.background_source_name.clone();
    let mut page = Section {
        body: Some(false),
        columns: Default::default(),
        content: vec![Content::Element(slide.into())],
        start: String::new(),
        ..section.clone()
    };
    // A page on which the margins leave no room, as that of a small diagram, has
    // none.
    if PageGeometry::from_section(&page).is_err() {
        let sides = ["top", "right", "bottom", "left", "header", "footer"];
        page.margin = sides.map(|side| (side.into(), Value::Number(0.0))).into();
    }
    page
}

/// The area within the margins of a page, in drawing units.
pub(super) fn area(geometry: &PageGeometry) -> [i64; 4] {
    [
        geometry.margin_left,
        geometry.margin_top,
        geometry.content_width().max(1.0),
        (geometry.content_bottom() - geometry.margin_top).max(1.0),
    ]
    .map(|points| (points * 12700.0).round() as i64)
}

/// Text of a header or a footer as a box of a slide, in the style that a document
/// gives it.
pub(super) fn story(document: &Document, content: Vec<Content>, is_header: bool) -> Element {
    let style = if is_header { "Header" } else { "Footer" };
    let mut paragraph = blank(Vec::new());
    paragraph.kind = ElementKind::Paragraph;
    paragraph
        .attributes
        .insert("style".into(), Value::String(style.into()));
    let style = LayoutStyleResolver::new(document).paragraph(&paragraph);
    let measurement = &style.text.measurement;
    let (bold, italic) = crate::layout::styles::emphasis(measurement.variant);
    let mut text = Properties::from([
        ("font".into(), Value::String(measurement.font.clone())),
        (
            "size".into(),
            Value::Length {
                value: measurement.size_points,
                unit: Unit::Point,
            },
        ),
        (
            "color".into(),
            Value::String(format!("#{}", style.text.color)),
        ),
        ("bold".into(), Value::Boolean(bold)),
        ("italic".into(), Value::Boolean(italic)),
    ]);
    if !style.alignment.is_empty() {
        text.insert("alignment".into(), Value::String(style.alignment));
    }
    Element {
        kind: ElementKind::Box,
        attributes: Properties::from([
            (
                "name".into(),
                Value::String(if is_header { "Header" } else { "Footer" }.into()),
            ),
            ("text".into(), Value::Object(text)),
        ]),
        ..blank(content)
    }
}
