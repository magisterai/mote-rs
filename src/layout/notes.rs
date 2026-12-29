//! Stable note selection, numbering, and page reservations for native document flow.
use super::{
    LayoutError, LayoutStyleResolver, PageGeometry, TextLine, TextPage, spacing::collapsed_spacing,
};
use crate::{
    measurement::TextMeasurer,
    model::{Content, Element, ElementKind, Properties, Section, Value},
};
use std::collections::{BTreeMap, BTreeSet};
mod flow;
pub(super) use flow::FlowContext;
mod placement;

pub(super) const NUMBER: &str = "__layout_note_number";
/// The height of the separator rule above the foot of its line, as a part of
/// the size of the text of the separator paragraph.
const SEPARATOR_HEIGHT: f64 = 0.48;

struct NoteLine {
    line: TextLine,
    /// The space above the first line of a further paragraph.
    gap: f64,
}
struct Note {
    lines: Vec<NoteLine>,
    /// The space above the first and below the last paragraph of the note.
    before: f64,
    after: f64,
    /// The left edge of the text area of the section that holds the reference.
    left: f64,
    /// The width of the text area of the section that holds the reference.
    width: f64,
}
impl Note {
    fn height(&self) -> f64 {
        let lines = self.lines.iter();
        lines.map(|line| line.gap + line.line.height).sum()
    }
}
/// A context in which a note story cannot be placed, so that the note keeps
/// its content inline.
#[derive(Clone, Copy)]
enum Obstacle {
    Header,
    Footer,
    SectionColumns,
    LastSectionColumns,
    EnclosingNote,
    Container(ElementKind),
    OutsideParagraph,
    UnstableContent,
}
impl Obstacle {
    fn reason(self) -> String {
        match self {
            Self::Header => "a note story cannot be placed in a header".into(),
            Self::Footer => "a note story cannot be placed in a footer".into(),
            Self::SectionColumns => {
                "a note story cannot be placed in a section with more than one column".into()
            }
            Self::LastSectionColumns => {
                "the endnotes cannot be placed after a last section with more than one column"
                    .into()
            }
            Self::EnclosingNote => "a note story cannot be placed inside another note".into(),
            Self::Container(kind) => {
                let name = kind.as_text().replace('_', " ");
                let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
                    "an"
                } else {
                    "a"
                };
                format!("a note story cannot be placed inside {article} {name}")
            }
            Self::OutsideParagraph => {
                "a note story cannot be placed outside the text of a paragraph".into()
            }
            Self::UnstableContent => {
                "a note story cannot hold another block than a paragraph, a page number or a reference".into()
            }
        }
    }
}
#[derive(Default)]
pub(super) struct NoteLayout {
    footnotes: Vec<Note>,
    endnotes: Vec<Note>,
    /// The height of the separator before the notes, which Word sets as a
    /// paragraph of the default style with its space after.
    separator_band: f64,
    /// The height of the separator rule above the foot of that paragraph, its
    /// space after included.
    separator_rise: f64,
    separator_after: f64,
    endnote_footer_heights: Vec<f64>,
    /// The geometry of the last section, in which the endnotes are set.
    endnote_geometry: PageGeometry,
    endnote_obstacle: Option<Obstacle>,
    pages: BTreeMap<usize, Vec<usize>>,
    assigned: BTreeSet<usize>,
    pub warnings: Vec<String>,
}
impl NoteLayout {
    pub fn prepare(
        sections: &mut [Section],
        total: usize,
        styles: &LayoutStyleResolver<'_>,
        measurer: &mut TextMeasurer<'_>,
        images: &crate::media::ImageCatalog,
    ) -> Result<Self, LayoutError> {
        let mut layout = Self::default();
        let separator = styles.paragraph(&empty_paragraph());
        layout.separator_band = separator.line_height + separator.spacing_after;
        layout.separator_after = separator.spacing_after;
        // Word draws the rule in the line of the separator paragraph, about
        // half the size of its text above the foot of the line without the
        // space that a line multiple adds, as its exports of the notes cases
        // show for default and for styled paragraphs.
        let mut sample = empty_paragraph();
        sample.children.push(Content::Text("x".into()));
        // The width of the frame does not bear on a line of one letter.
        let trailing = super::paragraphs::plan_paragraph_text(
            &sample,
            f64::from(u16::MAX),
            styles,
            measurer,
            false,
        )?
        .lines
        .first()
        .map_or(0.0, |line| line.trailing_space);
        layout.separator_rise = separator.spacing_after
            + trailing
            + SEPARATOR_HEIGHT * separator.text.measurement.size_points;
        if let Some(last) = sections.last() {
            layout.endnote_geometry = PageGeometry::from_section(last)?;
            if layout.endnote_geometry.column_count > 1 {
                layout.endnote_obstacle = Some(Obstacle::LastSectionColumns);
            }
        }
        for section in sections.iter_mut() {
            let geometry = PageGeometry::from_section(section)?;
            let section_obstacle = (geometry.column_count > 1).then_some(Obstacle::SectionColumns);
            for (content, obstacle) in [
                (&mut section.content, section_obstacle),
                (&mut section.header.content, Some(Obstacle::Header)),
                (&mut section.footer.content, Some(Obstacle::Footer)),
            ] {
                layout.select(content, obstacle, false, styles, measurer, geometry)?;
            }
        }
        if let Some(last) = sections.last()
            && !layout.endnotes.is_empty()
        {
            let mut stories = super::stories::StoryLayout {
                styles,
                measurer,
                images,
            };
            layout.endnote_footer_heights =
                stories.footer_heights(last, layout.endnote_geometry, total)?;
        }
        Ok(layout)
    }
    fn select(
        &mut self,
        content: &mut [Content],
        obstacle: Option<Obstacle>,
        inline: bool,
        styles: &LayoutStyleResolver<'_>,
        measurer: &mut TextMeasurer<'_>,
        geometry: PageGeometry,
    ) -> Result<(), LayoutError> {
        for node in content {
            let Content::Element(element) = node else {
                continue;
            };
            let is_note = |element: &Element| {
                matches!(element.kind, ElementKind::Footnote | ElementKind::Endnote)
            };
            if !element.holds(&is_note) {
                continue;
            }
            if is_note(element) {
                element.attributes.remove(NUMBER);
                // Nested notes are terminal for selection, but their fallback still warns.
                self.select(
                    &mut element.children,
                    Some(Obstacle::EnclosingNote),
                    true,
                    styles,
                    measurer,
                    geometry,
                )?;
                let (geometry, kind_obstacle) = if element.kind == ElementKind::Footnote {
                    (geometry, None)
                } else {
                    (self.endnote_geometry, self.endnote_obstacle)
                };
                let obstacle = obstacle
                    .or((!inline).then_some(Obstacle::OutsideParagraph))
                    .or(kind_obstacle)
                    .or((!stable_content(&element.children)).then_some(Obstacle::UnstableContent));
                if let Some(obstacle) = obstacle {
                    self.warnings.push(format!(
                        "native {} content is flattened inline because {}",
                        element.kind.as_text(),
                        obstacle.reason()
                    ));
                } else {
                    let sequence = if element.kind == ElementKind::Footnote {
                        &mut self.footnotes
                    } else {
                        &mut self.endnotes
                    };
                    let number = sequence.len() + 1;
                    let marker = if element.kind == ElementKind::Footnote {
                        number.to_string()
                    } else {
                        crate::numbering::format_counter(number as u64, "lower_roman")
                            .unwrap_or_else(|_| number.to_string())
                    };
                    let note = measure(element, &marker, styles, measurer, geometry)?;
                    sequence.push(note);
                    element
                        .attributes
                        .insert(NUMBER.into(), Value::Number(number as f64));
                    if has_bookmarks(&element.children) {
                        self.warnings.push(
                            "native note text retains bookmarks without a placed destination"
                                .into(),
                        );
                    }
                }
                continue;
            }
            let (children_inline, visible) = child_flow(element.kind, inline);
            let inner_obstacle = if visible {
                None
            } else if children_inline {
                Some(Obstacle::OutsideParagraph)
            } else {
                Some(Obstacle::Container(element.kind))
            };
            self.select(
                &mut element.children,
                obstacle.or(inner_obstacle),
                children_inline,
                styles,
                measurer,
                geometry,
            )?;
        }
        Ok(())
    }
    /// The height of some footnotes from the first line to the space after the last.
    fn stack_height(&self, numbers: &[usize]) -> f64 {
        let mut height = 0.0;
        let mut after = 0.0;
        for (index, number) in numbers.iter().enumerate() {
            let note = &self.footnotes[number - 1];
            if index > 0 {
                height += collapsed_spacing(after, note.before);
            }
            height += note.height();
            after = note.after;
        }
        height + after
    }
    /// The height of the separator above a note with some space before it.
    fn separator_height(&self, before: f64) -> f64 {
        self.separator_band + (before - self.separator_after).max(0.0)
    }
    /// The notes of a page together with further ones that no page has yet.
    fn joined(&self, page: usize, numbers: &[usize]) -> Vec<usize> {
        let mut joined = self.pages.get(&page).cloned().unwrap_or_default();
        for number in numbers {
            if !self.assigned.contains(number) && !joined.contains(number) {
                joined.push(*number);
            }
        }
        joined
    }
    /// The foot of a page belongs to the section that owns the page, which is an
    /// earlier section if a continuous section shares the page.
    fn foot(pages: &[TextPage], page: usize, geometry: PageGeometry) -> f64 {
        pages
            .get(page - 1)
            .and_then(|page| page.geometry)
            .unwrap_or(geometry.on_page(page))
            .content_bottom()
    }
    /// The height that further notes take from the body of a page.
    pub fn further_height(
        &self,
        page: usize,
        numbers: &[usize],
        pages: &[TextPage],
        geometry: PageGeometry,
    ) -> f64 {
        let foot = Self::foot(pages, page, geometry);
        let present = self.pages.get(&page).map_or(&[][..], Vec::as_slice);
        self.body_bottom(present, foot) - self.body_bottom(&self.joined(page, numbers), foot)
    }
    /// Gives a page the notes to which it refers, in their order.
    pub fn assign(
        &mut self,
        page: usize,
        numbers: &[usize],
        pages: &mut [TextPage],
        geometry: PageGeometry,
    ) {
        let mut joined = self.joined(page, numbers);
        if joined.is_empty() {
            return;
        }
        joined.sort_unstable();
        self.assigned.extend(&joined);
        let bottom = self.body_bottom(&joined, Self::foot(pages, page, geometry));
        pages[page - 1].note_body_bottom = Some(bottom);
        self.pages.insert(page, joined);
    }
    /// Returns the lowest position of body text above the given footnotes on
    /// a page whose text area ends at `content_bottom`.
    fn body_bottom(&self, numbers: &[usize], content_bottom: f64) -> f64 {
        let height = self.stack_height(numbers);
        if height <= 0.0 {
            content_bottom
        } else {
            let before = self.footnotes[numbers[0] - 1].before;
            content_bottom - height - self.separator_height(before)
        }
    }
}
fn child_flow(kind: ElementKind, inline: bool) -> (bool, bool) {
    use ElementKind::*;
    match kind {
        Paragraph | Heading | Blockquote | Raw | Caption | ListItem | Term | Definition => {
            (true, true)
        }
        List | OrderedList | DefinitionList | Table | Row | Cell => (false, true),
        Strong | Emphasis | Underline | Strike | Highlight | SmallCaps | Subscript
        | Superscript | Span | Code | Link | Bookmark | Comment => (true, inline),
        _ => (false, false),
    }
}
fn stable_content(content: &[Content]) -> bool {
    content.iter().all(|node| match node {
        Content::Element(element) if element.kind == ElementKind::Paragraph => {
            stable_content_inline(&element.children)
        }
        node => stable_content_inline(std::slice::from_ref(node)),
    })
}

fn stable_content_inline(content: &[Content]) -> bool {
    !content.iter().any(|node| match node {
        Content::Element(element)
            if matches!(element.kind, ElementKind::Footnote | ElementKind::Endnote) =>
        {
            contains_dynamic(&element.children)
        }
        Content::Element(element) => {
            element.is_block()
                || element.kind.is_table_part()
                || matches!(
                    element.kind,
                    ElementKind::PageNumber | ElementKind::Reference
                )
                || !stable_content_inline(&element.children)
        }
        _ => false,
    })
}
fn contains_dynamic(content: &[Content]) -> bool {
    content.iter().any(|node| matches!(node, Content::Element(element) if matches!(element.kind, ElementKind::PageNumber | ElementKind::Reference) || contains_dynamic(&element.children)))
}
fn has_bookmarks(content: &[Content]) -> bool {
    content.iter().any(|node| matches!(node, Content::Element(element) if element.kind == ElementKind::Bookmark || has_bookmarks(&element.children)))
}
fn empty_paragraph() -> Element {
    Element {
        source_name: None,
        source_location: None,
        kind: ElementKind::Paragraph,
        attributes: Properties::new(),
        children: Vec::new(),
    }
}
fn measure(
    element: &Element,
    marker: &str,
    styles: &LayoutStyleResolver<'_>,
    measurer: &mut TextMeasurer<'_>,
    geometry: PageGeometry,
) -> Result<Note, LayoutError> {
    let width = geometry.width - geometry.margin_left - geometry.margin_right;
    let mut note = Note {
        lines: Vec::new(),
        before: 0.0,
        after: 0.0,
        left: geometry.margin_left,
        width,
    };
    let mut blocks = crate::notes::blocks(element, styles.document());
    if blocks.is_empty() {
        blocks.push(Content::Element(empty_paragraph().into()));
    }
    for (index, block) in blocks.iter_mut().enumerate() {
        let Content::Element(paragraph) = block else {
            continue;
        };
        if index == 0 {
            let prefix = Content::Text(format!("{marker} "));
            paragraph.children.insert(0, prefix);
        }
        let planned =
            super::paragraphs::plan_paragraph_text(paragraph, width, styles, measurer, false)?;
        let mut gap = planned.style.spacing_before;
        if index == 0 {
            note.before = std::mem::take(&mut gap);
        } else {
            gap = collapsed_spacing(note.after, gap);
        }
        note.after = planned.style.spacing_after;
        for mut line in planned.lines {
            for fragment in &mut line.fragments {
                fragment.anchors.clear();
            }
            note.lines.push(NoteLine {
                line,
                gap: std::mem::take(&mut gap),
            });
        }
    }
    Ok(note)
}
