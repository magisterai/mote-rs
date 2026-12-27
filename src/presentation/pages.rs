//! The parts of a source in their order: text that makes its own pages, and
//! pages without a body, on which each thing stands where it is put. Every
//! output starts from these parts.
use crate::{
    layout::{LayoutStyleResolver, PageGeometry},
    model::{Content, Document, Element, ElementKind, Properties, Section, Unit, Value},
    properties::text,
};

/// The arguments of a section that concern a page without a body.
pub(crate) const PAGE_ARGUMENTS: [&str; 5] =
    ["name", "background", "layout", "duration", "advance_after"];

/// The arguments of `document` that the pages of a source take.
pub(crate) fn document_arguments(document: &Document) -> Vec<&'static str> {
    let mut arguments = vec![
        "page",
        "margin",
        "columns",
        "default_font",
        "default_size",
        "language",
        "body",
        "background",
    ];
    if parts(document).is_some() {
        arguments.extend(PAGE_ARGUMENTS);
    }
    arguments
}

/// Divides a document into its parts. Each page without a body is a section of
/// its own, which holds one slide. Returns nothing where the whole document is
/// text, and its sections are the parts.
pub(crate) fn parts(document: &Document) -> Option<Vec<Section>> {
    if is_deck(document) {
        return Some(slides_of(document));
    }
    let sections = sections(document);
    let has_body = |section: &Section| section.body.unwrap_or(document.body());
    if sections
        .iter()
        .all(|section| has_body(section) && !section.content.iter().any(is_slide))
    {
        return None;
    }
    let mut parts: Vec<Section> = Vec::new();
    for section in sections.iter() {
        let first = parts.len();
        if has_body(section) {
            for run in section
                .content
                .split_inclusive(is_slide)
                .flat_map(split_last_slide)
            {
                if let [Content::Element(slide)] = run
                    && slide.kind == ElementKind::Slide
                {
                    parts.push(page(document, section, slide.clone()));
                } else if run.iter().any(super::automatic::meaningful) {
                    let continues = parts.len() == first
                        && parts.last().is_none_or(|part| part.body != Some(false));
                    parts.push(Section {
                        content: run.to_vec(),
                        start: if continues {
                            section.start.clone()
                        } else {
                            String::new()
                        },
                        ..section.clone()
                    });
                }
            }
        } else {
            for segment in section.content.split(Content::is_page_break) {
                let slides = segment.iter().any(is_slide);
                for run in segment
                    .split_inclusive(is_slide)
                    .flat_map(split_last_slide)
                    .chain(segment.is_empty().then_some(segment))
                {
                    if let [Content::Element(slide)] = run
                        && slide.kind == ElementKind::Slide
                    {
                        parts.push(page(document, section, slide.clone()));
                    } else if !slides || run.iter().any(super::automatic::meaningful) {
                        parts.push(page(document, section, blank(run.to_vec())));
                    }
                }
            }
        }
        for part in parts.iter_mut().skip(first + 1) {
            part.page_numbering = Properties::new();
        }
    }
    Some(parts)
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
        (is_stated && section.body.unwrap_or(document.body()) && !is_deck(document)).then(|| {
            let plain = Section {
                properties: section.properties.clone(),
                page: section.page.clone(),
                margin: section.margin.clone(),
                ..Default::default()
            };
            page(document, &plain, blank(Vec::new()))
        })
    };
    sections.iter().map(backdrop).collect()
}

/// Takes the notes from a page, which become its attribute: a paragraph for each
/// block of their text.
pub(crate) fn take_notes(slide: &mut Element) {
    let mut paragraphs = vec![text(&slide.attributes, "notes")];
    slide.children.retain(|node| match node {
        Content::Element(notes) if notes.kind == ElementKind::SpeakerNotes => {
            collect_paragraphs(&notes.children, &mut paragraphs);
            false
        }
        _ => true,
    });
    paragraphs.retain(|paragraph| !paragraph.trim().is_empty());
    if !paragraphs.is_empty() {
        let notes = Value::String(paragraphs.join("\n\n"));
        slide.attributes.insert("notes".into(), notes);
    }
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

/// Returns the slides of a deck in the older spelling as pages.
fn slides_of(document: &Document) -> Vec<Section> {
    let mut slides = super::segmentation::slides(&document.content);
    if slides.is_empty() {
        slides.push(blank(Vec::new()));
    }
    let size = super::deck_size(&document.presentation).unwrap_or(super::WIDE);
    let length = |units: i64| Value::Length {
        value: units as f64 / 12700.0,
        unit: Unit::Point,
    };
    let page = Properties::from([
        ("width".into(), length(size.width)),
        ("height".into(), length(size.height)),
    ]);
    slides
        .into_iter()
        .map(|slide| Section {
            body: Some(false),
            page: page.clone(),
            content: vec![Content::Element(slide)],
            ..Default::default()
        })
        .collect()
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

/// Whether a source is a deck in the older spelling: it declares a presentation,
/// or holds explicit slides and nothing else, and states of no part that it has
/// no body.
pub(crate) fn is_deck(document: &Document) -> bool {
    let states_body = document.properties.contains_key("body")
        || document
            .sections
            .iter()
            .any(|section| section.body.is_some());
    let mut content = document
        .content
        .iter()
        .filter(|node| super::automatic::meaningful(node))
        .peekable();
    document.presentation.declared
        || !states_body && content.peek().is_some() && content.all(is_slide)
}

/// Separates the slide that ends a run from what stands before it.
fn split_last_slide(run: &[Content]) -> impl Iterator<Item = &[Content]> {
    let (before, slide) = match run.split_last() {
        Some((last, before)) if is_slide(last) => (before, std::slice::from_ref(last)),
        _ => (run, [].as_slice()),
    };
    [before, slide].into_iter().filter(|part| !part.is_empty())
}

fn is_slide(node: &Content) -> bool {
    matches!(node, Content::Element(element) if element.kind == ElementKind::Slide)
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

/// The section of one page, whose slide takes the page arguments that it does
/// not state itself from the section, or else from the document.
fn page(document: &Document, section: &Section, mut slide: Element) -> Section {
    for name in PAGE_ARGUMENTS {
        let stated = section
            .properties
            .get(name)
            .or_else(|| document.properties.get(name));
        if let Some(value) = stated
            && !slide.attributes.contains_key(name)
        {
            slide.attributes.insert(name.into(), value.clone());
        }
    }
    Section {
        body: Some(false),
        columns: Default::default(),
        content: vec![Content::Element(slide)],
        start: String::new(),
        ..section.clone()
    }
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

/// The header or the footer of a page as a box of a slide, in the style that a
/// document gives it.
pub(super) fn story(document: &Document, part: &Section, is_header: bool) -> Option<Element> {
    let (story, style) = if is_header {
        (&part.header, "Header")
    } else {
        (&part.footer, "Footer")
    };
    if story.content.is_empty() {
        return None;
    }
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
    Some(Element {
        kind: ElementKind::Box,
        attributes: Properties::from([
            (
                "name".into(),
                Value::String(if is_header { "Header" } else { "Footer" }.into()),
            ),
            ("text".into(), Value::Object(text)),
        ]),
        ..blank(story.content.clone())
    })
}
