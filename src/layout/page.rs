//! Painter-neutral page plans and composition of prepared content.
use super::{ListMarker, ListMarkerKind, PageGeometry, PageOperation, TextLine};

/// Word sets the marks that lead to a tab stop at multiples of their width from the
/// edge of the page, so that those of several lines stand below each other.
fn place_leader(fragment: &mut super::TextFragment) {
    let Some(mark) = fragment.leader else { return };
    let first = (fragment.x / mark - LEADER_TOLERANCE).ceil();
    let end = ((fragment.x + fragment.advance) / mark + LEADER_TOLERANCE).floor();
    let count = (end - first).max(0.0);
    let sign: String = fragment.text.chars().take(1).collect();
    fragment.text = sign.repeat(count as usize);
    fragment.x = first * mark;
    fragment.width = count * mark;
    fragment.advance = fragment.width;
}
const LEADER_TOLERANCE: f64 = 1e-6;

#[cfg(test)]
mod tests;

/// Absolute text positions. Painting and non-text block layout are separate stages.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedTextLine {
    pub top: f64,
    pub line: TextLine,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextPage {
    /// Section geometry of the physical page; absent on manually assembled plans.
    pub geometry: Option<PageGeometry>,
    pub section_index: usize,
    pub page_number: usize,
    /// Whether no text flows through the page, which holds what is put on it.
    pub without_body: bool,
    /// Whether the page is left empty, so that the section after it begins on an odd
    /// or an even one. It has neither a header nor a footer.
    pub is_left_empty: bool,
    pub lines: Vec<PlacedTextLine>,
    pub anchors: std::collections::BTreeMap<String, [f64; 2]>,
    pub operations: Vec<PageOperation>,
    /// Body-flow boundary after reserving space for notes on this page.
    pub note_body_bottom: Option<f64>,
    /// The drawings with a place that lie behind the text of the page, and those
    /// in front of it. A finished plan has them among its operations.
    pub behind: Vec<TextPage>,
    pub in_front: Vec<TextPage>,
}
impl TextPage {
    /// Puts the drawings with a place behind and in front of the text, which the
    /// whole page must hold before.
    pub(super) fn compose(&mut self) {
        if self.behind.is_empty() && self.in_front.is_empty() {
            return;
        }
        let mut page = Self {
            geometry: self.geometry,
            section_index: self.section_index,
            page_number: self.page_number,
            note_body_bottom: self.note_body_bottom,
            ..Self::default()
        };
        for drawing in std::mem::take(&mut self.behind) {
            page.append_content(drawing);
        }
        let in_front = std::mem::take(&mut self.in_front);
        page.append_content(std::mem::take(self));
        for drawing in in_front {
            page.append_content(drawing);
        }
        *self = page;
    }

    /// Puts a page behind all that this one holds.
    pub(crate) fn lay_upon(&mut self, backdrop: Self) {
        self.behind.push(backdrop);
        self.compose();
    }

    /// Append drawing content without changing the receiving page's geometry,
    /// numbering or flow state. Text operations retain their local line identity.
    pub(crate) fn append_content(&mut self, page: Self) {
        let offset = self.lines.len();
        self.lines.extend(page.lines);
        self.anchors.extend(page.anchors);
        self.operations.extend(
            page.operations
                .into_iter()
                .map(|operation| match operation {
                    PageOperation::Text(index) => PageOperation::Text(index + offset),
                    other => other,
                }),
        );
    }

    /// Translate a prepared fragment before appending it. Clip rectangles and
    /// rotation centers move with the content; extents and stroke widths do not.
    pub(super) fn append_content_at(&mut self, mut content: Self, origin: [f64; 2]) {
        for line in &mut content.lines {
            line.top += origin[1];
            line.line.translate(origin[0], origin[1]);
        }
        for position in content.anchors.values_mut() {
            position[0] += origin[0];
            position[1] += origin[1];
        }
        for operation in &mut content.operations {
            operation.translate(origin);
        }
        self.append_content(content);
    }

    pub(super) fn place_anchors(&mut self, names: &[String], position: [f64; 2]) {
        for name in names {
            self.anchors.entry(name.clone()).or_insert(position);
        }
    }
    pub(super) fn push_line(&mut self, mut line: PlacedTextLine) {
        line.line.fragments.iter_mut().for_each(place_leader);
        for fragment in &line.line.fragments {
            self.place_anchors(&fragment.anchors, [fragment.x, line.top]);
            if let Some(checked) = fragment.checkbox {
                let size = fragment.style.measurement.size_points;
                self.operations
                    .push(PageOperation::ListMarker(Box::new(ListMarker {
                        kind: ListMarkerKind::Task,
                        checked,
                        slot: [fragment.x, line.top, size, line.line.height],
                        baseline: fragment.baseline,
                        font_size: size,
                        color: fragment.style.color.clone(),
                        text: None,
                    })));
            }
        }
        for fragment in &line.line.fragments {
            for operation in fragment
                .picture
                .iter()
                .flat_map(|picture| &picture.operations)
            {
                let mut operation = operation.clone();
                operation.translate([fragment.x, fragment.top]);
                self.operations.push(operation);
            }
        }
        self.operations.push(PageOperation::Text(self.lines.len()));
        self.lines.push(line);
    }
    pub fn text_lines(&self) -> impl Iterator<Item = &TextLine> {
        self.lines
            .iter()
            .map(|placed| &placed.line)
            .chain(
                self.operations
                    .iter()
                    .filter_map(|operation| match operation {
                        PageOperation::ListMarker(marker) => marker.text.as_ref(),
                        _ => None,
                    }),
            )
    }
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DocumentTextPlan {
    pub geometry: PageGeometry,
    pub pages: Vec<TextPage>,
    /// The title that the document states, and the tag of its language.
    pub title: Option<String>,
    pub language: Option<String>,
    /// Observable layout fallbacks shared by every painter.
    pub warnings: Vec<String>,
}
