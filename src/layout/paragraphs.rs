use super::{
    Alignment, LayoutError, LayoutStyleResolver, LineOptions, ParagraphBorders, ParagraphStyle,
    TextLine, TextRun, plan_text, resolve_inline,
};
use crate::{
    measurement::TextMeasurer,
    model::{Element, ElementKind},
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineFrame {
    pub x: f64,
    pub width: f64,
}
/// The frames of the lines of a paragraph, relative to its container.
pub(super) struct LineFrames {
    pub first: LineFrame,
    pub continuation: LineFrame,
}
impl LineFrames {
    /// Returns the frames that the indents of `style` leave in a container of
    /// the given width. The frames keep a least width of twelve points, or
    /// the width of a narrower container.
    pub(super) fn within(style: &ParagraphStyle, container_width: f64) -> Self {
        let width = (container_width - style.indent_left - style.indent_right)
            .max(container_width.min(12.0));
        let origin = style.indent_left.min(container_width - width);
        Self {
            first: LineFrame {
                x: origin + style.first_line,
                width: width - style.first_line,
            },
            continuation: LineFrame { x: origin, width },
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct ParagraphText {
    pub style: ParagraphStyle,
    pub borders: ParagraphBorders,
    pub is_empty: bool,
    pub first_frame: LineFrame,
    pub continuation_frame: LineFrame,
    /// Line geometry is paragraph-relative; vertical positions are not stacked.
    pub lines: Vec<TextLine>,
    /// How far the bullet or the number of the paragraph stands to the right of its place, beside
    /// an object.
    pub(super) marker_shift: f64,
    /// The first rows, where objects beside them part or move them.
    pub(super) rows: Vec<RowBox>,
    /// The first page and column in which each of the first lines may stand.
    pub(super) not_before: Vec<(usize, usize)>,
}

/// What the shading and the borders of a paragraph follow in a row beside an object.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct RowBox {
    /// The height above the row, in which an object lies.
    pub skip: f64,
    /// The ends of the pieces that hold text, from the container.
    pub pieces: Vec<[f64; 2]>,
}

impl ParagraphText {
    /// Returns the box of the paragraph, which its shading and its borders
    /// follow on every line: the box begins at the first line or at the
    /// continuation lines, whichever begin further left, and ends at the right
    /// indent.
    pub fn box_frame(&self) -> LineFrame {
        let left = self.first_frame.x.min(self.continuation_frame.x);
        LineFrame {
            x: left,
            width: self.continuation_frame.x + self.continuation_frame.width - left,
        }
    }
    /// Gives the first and the last line the room of the borders above and below.
    pub(super) fn add_border_room(&mut self) {
        let top = self.borders.top_outset();
        if let Some(first) = self.lines.first_mut() {
            first.translate(0.0, top);
            first.height += top;
        }
        if let Some(last) = self.lines.last_mut() {
            last.height += self.borders.bottom_outset();
        }
    }
    /// Returns the frame of a line of the paragraph, relative to its
    /// container.
    pub(super) fn line_frame(&self, line_index: usize) -> LineFrame {
        if line_index == 0 {
            self.first_frame
        } else {
            self.continuation_frame
        }
    }
}

/// Resolve and measure one paragraph or heading before pagination and decoration.
/// Borders, tab stops, numbering and page requests require the document planner.
pub fn plan_paragraph_text(
    element: &Element,
    container_width: f64,
    styles: &LayoutStyleResolver<'_>,
    measurer: &mut TextMeasurer<'_>,
    layout_kerning: bool,
) -> Result<ParagraphText, LayoutError> {
    if !matches!(element.kind, ElementKind::Paragraph | ElementKind::Heading) {
        return Err(LayoutError::InvalidGeometry(
            "paragraph text planning requires a paragraph or heading",
        ));
    }
    if !container_width.is_finite() || container_width <= 0.0 {
        return Err(LayoutError::InvalidGeometry(
            "paragraph width must be finite and positive",
        ));
    }
    let style = styles.paragraph(element);
    let runs = resolve_inline(&element.children, &style.text, styles);
    plan_resolved_paragraph(
        style,
        styles.borders(element),
        &runs,
        container_width,
        measurer,
        layout_kerning,
    )
}

pub(super) fn plan_resolved_paragraph(
    style: ParagraphStyle,
    borders: ParagraphBorders,
    runs: &[TextRun],
    container_width: f64,
    measurer: &mut TextMeasurer<'_>,
    layout_kerning: bool,
) -> Result<ParagraphText, LayoutError> {
    let LineFrames {
        first: first_frame,
        continuation: continuation_frame,
    } = LineFrames::within(&style, container_width);
    let mut options = line_options(&style, container_width);
    options.layout_kerning = layout_kerning;
    let mut lines = plan_text(runs, &options, measurer)?;
    for line in &mut lines {
        line.translate(continuation_frame.x, 0.0);
    }
    let mut text = ParagraphText {
        borders,
        is_empty: runs.is_empty(),
        style,
        first_frame,
        continuation_frame,
        lines,
        marker_shift: 0.0,
        rows: Vec::new(),
        not_before: Vec::new(),
    };
    text.add_border_room();
    Ok(text)
}

/// How the lines of a paragraph are set in a container of the given width.
pub(super) fn line_options(style: &ParagraphStyle, container_width: f64) -> LineOptions {
    let LineFrame { x: origin, width } = LineFrames::within(style, container_width).continuation;
    LineOptions {
        width,
        first_indent: style.first_line,
        base_style: style.text.clone(),
        base_line_height: Some(style.line_height),
        spacing: style.line_spacing,
        alignment: match style.alignment.as_str() {
            "center" => Alignment::Center,
            "right" => Alignment::Right,
            "justify" => Alignment::Justify,
            _ => Alignment::Left,
        },
        tab_stops: Some(style.tab_stops.clone()),
        tab_origin: origin,
        tab_interval: style.tab_interval,
        word_exact_baseline: style.word_exact_baseline,
        whole_point_baseline: style.whole_point_baseline,
        mark_font: style.mark_font.clone(),
        ..Default::default()
    }
}
