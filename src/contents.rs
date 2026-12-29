//! The table of contents, which becomes one paragraph for each heading before any
//! output is made. Its page numbers are those of the layout.
use crate::{
    formatting::StyleResolver,
    layout::{DocumentTextPlan, HeadingNumbers, PageGeometry},
    model::{Content, Document, Element, ElementKind, Properties, Section, Unit, Value},
    properties::{boolean, number, object, text},
};
use std::{borrow::Cow, collections::BTreeMap};

/// The page number of each heading, by the name of the label within it.
pub(crate) type Pages = BTreeMap<String, usize>;

/// Word names the bookmarks of a table of contents so.
const LABEL: &str = "_Toc";
/// Marks what is written for an entry: on its first paragraph the levels that the
/// contents list, on its last the end, and on its links nothing but the mark.
pub(crate) const FIRST: &str = "__contents_first";
pub(crate) const LAST: &str = "__contents_last";
pub(crate) const ENTRY: &str = "__contents_entry";
pub(crate) const MARKS: [&str; 3] = [FIRST, LAST, ENTRY];
/// The room for the number of a heading, and the indent of each further level.
const NUMBER_ROOM: f64 = 22.0;
pub(crate) const LEVEL_INDENT: f64 = 11.0;
pub(crate) const SPACE_AFTER: f64 = 5.0;
const DEFAULT_LEVELS: f64 = 3.0;
const KEEP_TOGETHER: &str = "keep_together";

pub(crate) fn is_label(name: &str) -> bool {
    name.starts_with(LABEL)
}

/// The level of a style for entries, from its name without spaces and capitals.
pub(crate) fn style_level(name: &str) -> Option<usize> {
    let level = name.strip_prefix("toc")?.parse().ok()?;
    (1..=9).contains(&level).then_some(level)
}

struct Heading {
    level: usize,
    number: Option<String>,
    content: Vec<Content>,
    label: String,
}

/// A document whose contents are filled in, and a warning where they list nothing.
pub(crate) struct Resolved<'document> {
    pub document: Cow<'document, Document>,
    pub warnings: Vec<String>,
}

/// What stands for a heading whose page is not known.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Unplaced {
    /// The layout has yet to find its page.
    Awaited,
    /// The output does not have its page.
    Omitted,
}

fn is_contents(element: &Element) -> bool {
    element.kind == ElementKind::Contents
}

pub(crate) fn is_stated(document: &Document) -> bool {
    let within = |content: &[Content]| {
        content
            .iter()
            .any(|node| matches!(node, Content::Element(element) if element.holds(&is_contents)))
    };
    within(&document.content) || document.sections.iter().any(|part| within(&part.content))
}

pub(crate) fn resolve<'document>(
    document: &'document Document,
    pages: &Pages,
    unplaced: Unplaced,
) -> Resolved<'document> {
    if !is_stated(document) {
        return Resolved {
            document: Cow::Borrowed(document),
            warnings: Vec::new(),
        };
    }
    let leaders = (1..=9).map(|level| leader(document, level)).collect();
    let mut document = document.clone();
    let mut headings = Vec::new();
    let mut numbers = HeadingNumbers::default();
    let mut whole = None;
    // The sections hold the content of a document that has any.
    let sections = if document.sections.is_empty() {
        let whole = whole.insert(Section {
            page: document.page.clone(),
            margin: document.margin.clone(),
            columns: document.columns.clone(),
            content: std::mem::take(&mut document.content),
            ..Default::default()
        });
        std::slice::from_mut(whole)
    } else {
        &mut document.sections[..]
    };
    for section in &mut *sections {
        label(&mut section.content, &mut numbers, &mut headings);
    }
    if unplaced == Unplaced::Omitted {
        headings.retain(|heading| pages.contains_key(&heading.label));
    }
    let slots = document.layouts.iter().flat_map(|layout| &layout.slots);
    let filling = Filling {
        headings: &headings,
        leaders,
        pages,
        slots: slots
            .map(|slot| (slot.name.clone(), slot.properties.clone()))
            .collect(),
    };
    let body = document.properties.get("body") != Some(&Value::Boolean(false));
    let mut warnings = Vec::new();
    for section in &mut *sections {
        let on_slide = !section.body.unwrap_or(body);
        let width = PageGeometry::from_section(section).map_or(0.0, |geometry| {
            if on_slide {
                geometry.content_width()
            } else {
                geometry.column_width()
            }
        });
        let place = Place { width, on_slide };
        filling.fill(&mut section.content, place, &mut warnings);
    }
    // A document holds the content of its sections once more as a whole.
    document.content = sections
        .iter()
        .flat_map(|section| section.content.iter().cloned())
        .collect();
    Resolved {
        document: Cow::Owned(document),
        warnings,
    }
}

/// The leader of the last right tab stop that a style for entries has, or else dots.
fn leader(document: &Document, level: usize) -> Value {
    let style = StyleResolver::new(document).resolve_style(&format!("TOC{level}"));
    let is_right = |stop: &&Properties| {
        let alignment = ["alignment", "align"].map(|name| text(stop, name));
        stop.contains_key("right") || alignment.iter().any(|name| name == "right")
    };
    let stops = match style.paragraph.get("tabs") {
        Some(Value::Array(stops)) => &stops[..],
        Some(stop) => std::slice::from_ref(stop),
        None => &[],
    };
    let mut stops = stops.iter().filter_map(|stop| match stop {
        Value::Object(stop) => Some(stop),
        _ => None,
    });
    let leader = stops.rfind(is_right).map(|stop| text(stop, "leader"));
    Value::String(match leader {
        Some(leader) if leader.is_empty() => "none".into(),
        Some(leader) => leader,
        None => "dot".into(),
    })
}

/// The pages on which the layout has placed the headings.
pub(crate) fn pages(plan: &DocumentTextPlan) -> Pages {
    let mut pages = Pages::new();
    for page in &plan.pages {
        for name in page.anchors.keys().filter(|name| is_label(name)) {
            pages.entry(name.clone()).or_insert(page.page_number);
        }
    }
    pages
}

/// The labels of the headings within some content.
pub(crate) fn labels(content: &[Content]) -> Vec<String> {
    let mut output = Vec::new();
    for node in content {
        let Content::Element(element) = node else {
            continue;
        };
        let name = text(&element.attributes, "name");
        if element.kind == ElementKind::Label && is_label(&name) {
            output.push(name);
        }
        output.append(&mut labels(&element.children));
    }
    output
}

/// Gives each heading a label, and lists those that the contents show.
fn label(content: &mut [Content], numbers: &mut HeadingNumbers, headings: &mut Vec<Heading>) {
    for node in content {
        let Content::Element(element) = node else {
            continue;
        };
        if !element.holds(&|element| element.kind == ElementKind::Heading) {
            continue;
        }
        if element.kind != ElementKind::Heading {
            label(&mut element.children, numbers, headings);
            continue;
        }
        // A heading that is not listed counts among the numbers.
        let number_text = numbers.next(element).ok().flatten();
        if element.attributes.get("contents") == Some(&Value::Boolean(false)) {
            continue;
        }
        let label = format!("{LABEL}{:09}", headings.len() + 1);
        headings.push(Heading {
            level: number(&element.attributes, "level").unwrap_or(1.0).max(1.0) as usize,
            number: number_text,
            content: words(&element.children),
            label: label.clone(),
        });
        let name = Properties::from([("name".into(), Value::String(label))]);
        let label = made(ElementKind::Label, name, Vec::new());
        element.children.insert(0, label);
    }
}

/// The text of a heading with its formatting, without its notes and its links.
fn words(content: &[Content]) -> Vec<Content> {
    use ElementKind::*;
    let mut output = Vec::new();
    for node in content {
        match node {
            Content::Text(_) => output.push(node.clone()),
            Content::Element(element) => match element.kind {
                Footnote | Endnote | Comment | Label | Image => {}
                LineBreak | Break | Tab => output.push(Content::Text(" ".into())),
                Bookmark | Link => output.append(&mut words(&element.children)),
                _ => output.push(Content::Element(
                    Element {
                        children: words(&element.children),
                        ..(**element).clone()
                    }
                    .into(),
                )),
            },
        }
    }
    output
}

/// Where the entries stand.
#[derive(Clone, Copy)]
struct Place {
    width: f64,
    on_slide: bool,
}

struct Filling<'scope> {
    headings: &'scope [Heading],
    /// What leads to the page number of an entry of each level.
    leaders: Vec<Value>,
    pages: &'scope Pages,
    slots: Vec<(String, Properties)>,
}

impl Filling<'_> {
    /// Puts the entries in the place of the contents, over the width of its holder.
    fn fill(&self, content: &mut Vec<Content>, place: Place, warnings: &mut Vec<String>) {
        for node in std::mem::take(content) {
            match node {
                Content::Element(contents) if is_contents(&contents) => {
                    let mut entries = self.entries(&contents, place);
                    if place.on_slide && boolean(&contents.attributes, KEEP_TOGETHER) {
                        warnings.push("contents.keep_together has no effect on a slide".into());
                    }
                    if entries.is_empty() {
                        let source = contents.source_location.as_ref();
                        let source = source.map(|source| format!(" ({})", source.describe()));
                        warnings.push(format!(
                            "contents finds no heading to list{}",
                            source.unwrap_or_default()
                        ));
                    }
                    content.append(&mut entries);
                }
                Content::Element(mut element) if element.holds(&is_contents) => {
                    let width = self.inner_width(&element).unwrap_or(place.width);
                    let within = Place { width, ..place };
                    self.fill(&mut element.children, within, warnings);
                    content.push(Content::Element(element));
                }
                node => content.push(node),
            }
        }
    }

    /// The width that a box or a shape leaves to its text.
    fn inner_width(&self, element: &Element) -> Option<f64> {
        if !matches!(element.kind, ElementKind::Box | ElementKind::Shape) {
            return None;
        }
        let slot = text(&element.attributes, "slot");
        let slot = self.slots.iter().find(|(name, _)| *name == slot);
        let position =
            object(&element.attributes, "position").or_else(|| object(&slot?.1, "position"))?;
        let points =
            |value| Some(crate::drawings::length_in_drawing_units(value)? as f64 / 12700.0);
        let attributes = crate::drawings::text_attributes(&element.attributes);
        let margin = |side: &str| {
            object(&attributes, "margin")
                .and_then(|margin| points(margin.get(side)))
                .unwrap_or(0.0)
        };
        Some(points(position.get("width"))? - margin("left") - margin("right"))
    }

    fn entries(&self, contents: &Element, place: Place) -> Vec<Content> {
        let levels = number(&contents.attributes, "levels").unwrap_or(DEFAULT_LEVELS);
        let listed = |heading: &&Heading| heading.level as f64 <= levels;
        let headings: Vec<_> = self.headings.iter().filter(listed).collect();
        let mut entries: Vec<_> = headings
            .iter()
            .map(|heading| self.entry(heading, contents, place))
            .collect();
        if place.on_slide {
            return entries.into_iter().map(Content::from).collect();
        }
        if boolean(&contents.attributes, KEEP_TOGETHER) {
            // An entry stays with the next until one of the first level begins.
            let first = headings.iter().map(|heading| heading.level).min();
            for (entry, next) in entries.iter_mut().zip(headings.iter().skip(1)) {
                let kept = Value::Boolean(Some(next.level) != first);
                entry.attributes.insert("keep_with_next".into(), kept);
            }
        }
        // The marks of the field that Word has for the contents.
        if let Some(first) = entries.first_mut() {
            first.attributes.insert(FIRST.into(), Value::Number(levels));
        }
        if let Some(last) = entries.last_mut() {
            last.attributes.insert(LAST.into(), Value::Boolean(true));
        }
        entries.into_iter().map(Content::from).collect()
    }

    /// The text of a heading, a tab with dots and the number of its page.
    fn entry(&self, heading: &Heading, contents: &Element, place: Place) -> Element {
        let length = |value| Value::Length {
            value,
            unit: Unit::Point,
        };
        let stop = |position: f64, alignment: &str| {
            Properties::from([
                ("position".into(), length(position)),
                ("alignment".into(), Value::String(alignment.into())),
            ])
        };
        let mut stops = Vec::new();
        let mut children = Vec::new();
        if let Some(number) = &heading.number {
            stops.push(Value::Object(stop(
                NUMBER_ROOM * heading.level as f64,
                "left",
            )));
            children.push(Content::Text(number.clone()));
            children.push(made(ElementKind::Tab, Properties::new(), Vec::new()));
        }
        let mut edge = stop(place.width, "right");
        // PowerPoint draws no dots before a tab stop.
        if !place.on_slide {
            let leader = self.leaders[heading.level.min(9) - 1].clone();
            edge.insert("leader".into(), leader);
        }
        stops.push(Value::Object(edge));
        children.extend(heading.content.iter().cloned());
        children.push(made(ElementKind::Tab, Properties::new(), Vec::new()));
        let page = self.pages.get(&heading.label).copied().unwrap_or(1);
        let target = Value::String(heading.label.clone());
        let page = Properties::from([
            ("target".into(), target.clone()),
            ("display".into(), Value::String("page".into())),
            ("fallback".into(), Value::String(page.to_string())),
            (ENTRY.into(), Value::Boolean(true)),
        ]);
        children.push(made(ElementKind::Reference, page, Vec::new()));
        let link = Properties::from([
            ("target".into(), target),
            (ENTRY.into(), Value::Boolean(true)),
        ]);
        let style = format!("TOC{}", heading.level.min(9));
        Element {
            source_name: contents.source_name.clone(),
            source_location: contents.source_location.clone(),
            kind: ElementKind::Paragraph,
            attributes: Properties::from([
                ("style".into(), Value::String(style)),
                ("tabs".into(), Value::Array(stops)),
            ]),
            children: vec![made(ElementKind::Reference, link, children)],
        }
    }
}

fn made(kind: ElementKind, attributes: Properties, children: Vec<Content>) -> Content {
    Content::Element(
        Element {
            source_name: None,
            source_location: None,
            kind,
            attributes,
            children,
        }
        .into(),
    )
}

/// Whether an element was made for an entry of the contents.
pub(crate) fn is_entry(attributes: &Properties) -> bool {
    boolean(attributes, ENTRY)
}
