//! What a list item, a quotation or a cell of a slide shows of an object that it
//! cannot hold. Every output writes the same in its place, so that none refuses
//! a document for what stands where.
use crate::{
    drawings::wrap::around,
    model::{Content, Document, Element, ElementKind, Properties, Value},
    properties::{object, text},
};
use std::{borrow::Cow, collections::BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Holder {
    /// The text of a document, which holds everything but a box.
    Flow,
    /// A page without a body, or a group.
    Page,
    Box,
    /// A cell or a shape of a slide, which holds paragraphs alone.
    Frame,
    /// A list item, a quotation or a definition, which is one paragraph.
    Passage,
}

/// A place in a document: what holds the content, whether directly, and whether on
/// a slide.
#[derive(Clone, Copy)]
struct Place {
    holder: Holder,
    name: &'static str,
    direct: bool,
    slide: bool,
    /// Whether in a cell of a document, whose items hold paragraphs of their own.
    cell: bool,
}

impl Place {
    fn root(slide: bool) -> Self {
        Self {
            holder: if slide { Holder::Page } else { Holder::Flow },
            name: if slide { "page without a body" } else { "text" },
            direct: true,
            slide,
            cell: false,
        }
    }

    fn within(self, element: &Element) -> Self {
        use ElementKind::*;
        let (holder, name) = match element.kind {
            ListItem => (Holder::Passage, "list item"),
            Blockquote => (Holder::Passage, "quotation"),
            Term | Definition => (Holder::Passage, "definition"),
            Box => (Holder::Box, "box"),
            Group => (Holder::Page, "group"),
            Cell | Shape if self.slide => (Holder::Frame, element.kind.as_text()),
            Cell | Shape | Footnote | Endnote | Comment => (Holder::Flow, element.kind.as_text()),
            _ => (self.holder, self.name),
        };
        Self {
            holder,
            name,
            direct: false,
            cell: self.cell || element.kind == Cell && !self.slide,
            ..self
        }
    }

    fn holds(self, element: &Element) -> bool {
        use ElementKind::*;
        use Holder::{Flow, Frame, Page, Passage};
        match element.kind {
            Box => self.holder == Page,
            Notes => self.direct && self.holder == Page,
            // A header or a footer of a slide is parted at its pictures.
            Image => !self.slide || self.direct || !matches!(self.holder, Frame | Passage),
            Table | Chart => !matches!(self.holder, Frame | Passage),
            Shape | Group | Line => matches!(self.holder, Flow | Page),
            Break | Figure | Caption | DefinitionList | Raw => {
                self.slide || self.holder != Holder::Passage
            }
            _ => true,
        }
    }
}

/// Returns the document with simpler content in the place of what its holder
/// cannot hold, and a warning for each.
pub(crate) fn contained(document: &Document) -> (Cow<'_, Document>, BTreeSet<String>) {
    let (mut document, mut warnings) = simplified(document);
    if parts(&document).any(|(content, holds)| has_idle_statement(content, holds)) {
        let document = document.to_mut();
        let body = document.body();
        drop_idle_statements(&mut document.content, body, &mut warnings);
        for section in &mut document.sections {
            let holds = section.body.unwrap_or(body);
            drop_idle_statements(&mut section.content, holds, &mut warnings);
            for content in section.story_contents_mut() {
                drop_idle_statements(content, false, &mut warnings);
            }
        }
    }
    (document, warnings)
}

/// The contents of a document, and whether each is its text, which runs about an object.
fn parts(document: &Document) -> impl Iterator<Item = (&[Content], bool)> {
    let body = document.body();
    let whole = std::iter::once((&document.content[..], body));
    whole.chain(document.sections.iter().flat_map(move |section| {
        let own = (&section.content[..], section.body.unwrap_or(body));
        let stories = section.stories().map(|story| (&story.content[..], false));
        std::iter::once(own).chain(stories)
    }))
}

/// What an object states of the text of its document, although it stands in a cell, a shape, a note,
/// a header or upon a page without a body: that the text runs about it, or that it moves with it.
fn idle_statements(element: &Element) -> [bool; 2] {
    let position = object(&element.attributes, "position");
    let is_kept = position.is_some_and(|position| text(position, "anchor") == "paragraph");
    [around(&element.attributes).is_some(), is_kept]
}

fn has_idle_statement(content: &[Content], holds: bool) -> bool {
    elements(content).any(|element| {
        !holds && idle_statements(element).contains(&true)
            || has_idle_statement(&element.children, false)
    })
}

fn drop_idle_statements(content: &mut [Content], holds: bool, warnings: &mut BTreeSet<String>) {
    if !has_idle_statement(content, holds) {
        return;
    }
    for node in content {
        let Content::Element(element) = node else {
            continue;
        };
        if !holds {
            let [parts_text, is_kept] = idle_statements(element);
            let location = element.source_location.as_ref();
            let location = location
                .map(|location| format!(" ({})", location.describe()))
                .unwrap_or_default();
            let kind = element.kind.as_text();
            if parts_text {
                element.attributes.remove("wrap");
                warnings.insert(format!(
                    "{kind}.wrap has no effect here, since only the text of a document runs about an object{location}"
                ));
            }
            if is_kept && let Some(Value::Object(position)) = element.attributes.get_mut("position")
            {
                position.remove("anchor");
                warnings.insert(format!(
                    "{kind}.position.anchor has no effect here, since an object moves only with the text of a document{location}"
                ));
            }
        }
        drop_idle_statements(&mut element.children, false, warnings);
    }
}

/// The same with regard to what is too much for its holder.
fn simplified(document: &Document) -> (Cow<'_, Document>, BTreeSet<String>) {
    let mut warnings = BTreeSet::new();
    let slide = !document.body();
    let is_slide = |body: Option<bool>| body.map_or(slide, |body| !body);
    let root = Place::root(slide);
    let stories = |section: &crate::model::Section| {
        let place = Place::root(false);
        section
            .stories()
            .any(|story| misplaced(&story.content, place))
    };
    // The sections hold the content of a document that has any.
    let is_misplaced = if document.sections.is_empty() {
        misplaced(&document.content, root)
    } else {
        document.sections.iter().any(|section| {
            misplaced(&section.content, Place::root(is_slide(section.body))) || stories(section)
        })
    };
    if !is_misplaced {
        return (Cow::Borrowed(document), warnings);
    }
    let mut document = document.clone();
    if document.sections.is_empty() {
        contain(&mut document.content, root, &mut warnings);
    }
    for section in &mut document.sections {
        let place = Place::root(is_slide(section.body));
        contain(&mut section.content, place, &mut warnings);
        for content in section.story_contents_mut() {
            contain(content, Place::root(false), &mut warnings);
        }
    }
    (Cow::Owned(document), warnings)
}

/// Leaves of a header or a footer what a box of a slide holds as its text.
pub(crate) fn contain_story(content: &mut Vec<Content>, warnings: &mut BTreeSet<String>) {
    let place = Place {
        holder: Holder::Frame,
        name: "header or footer",
        direct: true,
        slide: true,
        cell: false,
    };
    contain(content, place, warnings);
}

/// Whether the paragraphs of the content flow into one.
fn joins_paragraphs(content: &[Content], place: Place) -> bool {
    let paragraphs = elements(content).filter(|element| element.kind == ElementKind::Paragraph);
    place.holder == Holder::Passage && !place.cell && paragraphs.count() > 1
}

/// Whether the pictures of the content take lines of their own, since they stand
/// among paragraphs that flow into one, and not within a sentence.
fn parts_pictures(content: &[Content], place: Place) -> bool {
    let mut paragraphs = elements(content).filter(|element| element.kind == ElementKind::Paragraph);
    place.holder == Holder::Passage && !place.cell && paragraphs.next().is_some()
}

fn misplaced(content: &[Content], place: Place) -> bool {
    joins_paragraphs(content, place)
        || parts_pictures(content, place)
            && elements(content).any(|element| element.kind == ElementKind::Image)
        || content.iter().any(|node| {
            matches!(node, Content::Element(element)
            if !place.holds(element) || misplaced(&element.children, place.within(element)))
        })
}

fn contain(content: &mut Vec<Content>, place: Place, warnings: &mut BTreeSet<String>) {
    let mut output: Vec<Content> = Vec::new();
    let mut parted = false;
    let joins = joins_paragraphs(content, place);
    let parts = parts_pictures(content, place);
    for node in std::mem::take(content) {
        let replaced = matches!(&node, Content::Element(element) if !place.holds(element));
        let is_picture =
            matches!(&node, Content::Element(element) if element.kind == ElementKind::Image);
        let is_line = replaced || parts && is_picture;
        let begins_paragraph = joins
            && matches!(&node, Content::Element(element) if element.kind == ElementKind::Paragraph);
        let mut nodes = match node {
            Content::Element(element) if replaced => {
                replacement(element.into_inner(), place, warnings)
            }
            Content::Element(mut element) => {
                let within = place.within(&element);
                contain(&mut element.children, within, warnings);
                vec![Content::Element(element)]
            }
            text => vec![text],
        };
        if place.holder == Holder::Passage {
            if nodes.is_empty() {
                continue;
            }
            // The text of an object is a line of its own in the paragraph.
            if (is_line || parted)
                && output.iter().any(Content::is_meaningful)
                && nodes.iter().any(Content::is_meaningful)
            {
                output.push(inline(ElementKind::LineBreak, Vec::new()));
                parted = false;
            } else if begins_paragraph && output.iter().any(Content::is_meaningful) {
                // As the paragraphs of a Markdown item are parted.
                output.push(Content::Text("\n\n".into()));
            }
            parted |= is_line;
        }
        output.append(&mut nodes);
    }
    *content = output;
}

/// What stands in the place of an element that its holder does not hold.
fn replacement(
    mut element: Element,
    place: Place,
    warnings: &mut BTreeSet<String>,
) -> Vec<Content> {
    use ElementKind::*;
    // Literal text is the same in a line, and a figure is but its content.
    let silent = matches!(element.kind, Raw | Figure | Caption | DefinitionList);
    if !silent {
        let effect = match element.kind {
            Image | Chart => "is described in words in",
            Break | Notes | Line => "is left out of",
            _ => "is written as its text in",
        };
        let location = element
            .source_location
            .as_ref()
            .map(|location| format!(" ({})", location.describe()))
            .unwrap_or_default();
        warnings.insert(format!(
            "{} {effect} a {}{location}",
            element.kind.as_text(),
            place.name
        ));
    }
    if element.kind == Box && place.holder == Holder::Flow {
        contain(&mut element.children, place, warnings);
        return element.children;
    }
    let lines = lines(&element);
    if place.holder == Holder::Passage {
        let mut output = Vec::new();
        for (index, line) in lines.into_iter().enumerate() {
            if index > 0 {
                output.push(inline(LineBreak, Vec::new()));
            }
            output.extend(line);
        }
        return output;
    }
    lines
        .into_iter()
        .map(|line| inline(Paragraph, line))
        .collect()
}

/// The text of an object, line by line.
fn lines(element: &Element) -> Vec<Vec<Content>> {
    use ElementKind::*;
    match element.kind {
        Image | Chart => {
            let described = ["alt", "title", "src"]
                .iter()
                .map(|name| text(&element.attributes, name))
                .find(|description| !description.is_empty())
                .unwrap_or_else(|| element.kind.as_text().into());
            let described = described.trim_matches(['[', ']']);
            vec![vec![Content::Text(format!("[{described}]"))]]
        }
        Break | Notes | Line => Vec::new(),
        Row => {
            let mut line = Vec::new();
            for (index, cell) in elements(&element.children).enumerate() {
                if index > 0 {
                    line.push(inline(Tab, Vec::new()));
                }
                for (index, part) in lines(cell).into_iter().enumerate() {
                    if index > 0 {
                        line.push(Content::Text(" ".into()));
                    }
                    line.extend(part);
                }
            }
            vec![line]
        }
        Raw => {
            let mut code = element.clone();
            code.kind = Code;
            code.attributes.remove("language");
            vec![vec![Content::Element(code.into())]]
        }
        Paragraph | Heading => vec![element.children.clone()],
        _ => {
            let mut output: Vec<Vec<Content>> = Vec::new();
            let mut continues = false;
            for node in &element.children {
                let block = match node {
                    Content::Element(child) if child.is_block() || child.kind == Row => Some(child),
                    _ => None,
                };
                match block {
                    Some(child) if child.kind == Math => {
                        output.push(vec![node.clone()]);
                    }
                    Some(child) if !matches!(child.kind, LineBreak | Tab) => {
                        output.extend(lines(child));
                    }
                    _ if continues => {
                        output.last_mut().expect("a line began").push(node.clone());
                        continue;
                    }
                    _ if node.is_meaningful() => {
                        output.push(vec![node.clone()]);
                        continues = true;
                        continue;
                    }
                    _ => continue,
                }
                continues = false;
            }
            output
        }
    }
}

fn elements(content: &[Content]) -> impl Iterator<Item = &Element> {
    content.iter().filter_map(|node| match node {
        Content::Element(element) => Some(&**element),
        Content::Text(_) => None,
    })
}

fn inline(kind: ElementKind, children: Vec<Content>) -> Content {
    Content::Element(
        Element {
            source_name: None,
            source_location: None,
            kind,
            attributes: Properties::new(),
            children,
        }
        .into(),
    )
}
