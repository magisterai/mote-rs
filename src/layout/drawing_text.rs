//! Shared paragraph measurement, fitting and clipping for drawing text.
use crate::drawings::{LINE_SPACING_REDUCTION, SCALE, paragraphs::DrawingParagraph};
use crate::{
    layout::{
        LayoutError, LineSpacing, ListMarker, ListMarkerKind, PageOperation, ParagraphText,
        PlacedTextLine, TextLine, TextPage, TextRun, TextStyle,
    },
    measurement::{Spacing, TextMeasurer},
    model::{Properties, Value},
    properties::{number, object, text},
};
#[derive(Clone, Copy)]
pub(crate) enum TextFrame {
    Drawing,
    TableCell,
}
/// How much smaller the text of a frame is than it states.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Shrinking {
    /// The share that is left of its size.
    pub scale: f64,
    /// What is taken from line spacings that are multiples.
    pub reduction: f64,
}
impl Shrinking {
    pub const NONE: Self = Self {
        scale: 1.0,
        reduction: 0.0,
    };
    /// The size of letters, which PowerPoint draws at whole points.
    pub fn size(self, size: f64) -> f64 {
        if self.scale == 1.0 {
            size
        } else {
            (size * self.scale).round().max(1.0)
        }
    }
    pub fn line_spacing(self, spacing: LineSpacing) -> LineSpacing {
        match spacing {
            LineSpacing::Multiple(multiple) => {
                LineSpacing::Multiple((multiple - self.reduction).max(0.0))
            }
            spacing => spacing,
        }
    }
    fn by(scale: f64) -> Self {
        Self {
            scale,
            ..Self::NONE
        }
    }
    /// What a text states in place of the size at which it would fit.
    fn stated(attributes: &Properties) -> Option<Self> {
        let share = |name| Some(number(attributes, name)? / 100.0);
        let (scale, reduction) = (share(SCALE), share(LINE_SPACING_REDUCTION));
        (scale.is_some() || reduction.is_some()).then(|| Self {
            scale: scale.unwrap_or(1.0),
            reduction: reduction.unwrap_or(0.0),
        })
    }
}
pub(crate) struct FittedText {
    pub page: TextPage,
    pub shrinking: Shrinking,
    pub height_delta: f64,
    /// The height in points of the paragraphs, with their spacing, at the
    /// width of the frame.
    pub text_height: f64,
    /// The distance in points by which the lowest glyph outline of the text
    /// falls below the frame, where the text is cut off.
    pub overflow: f64,
}
/// The size in points from which PowerPoint kerns text, as the master of a deck
/// states it.
const LEAST_KERNED_SIZE: f64 = 12.0;
/// The overflow below which the text of a frame is taken to fit. A lesser
/// overflow cuts no visible part of a glyph.
const OVERFLOW_TOLERANCE: f64 = 0.5;
impl FittedText {
    pub fn empty() -> Self {
        Self {
            page: TextPage::default(),
            shrinking: Shrinking::NONE,
            height_delta: 0.0,
            text_height: 0.0,
            overflow: 0.0,
        }
    }
    pub fn is_cut_off(&self) -> bool {
        self.overflow > OVERFLOW_TOLERANCE
    }
}
fn points(value: Option<&Value>, fallback: f64) -> f64 {
    crate::drawings::length_in_drawing_units(value)
        .map(|value| value as f64 / 12700.0)
        .unwrap_or(fallback)
}
/// The paragraphs of a frame as they are laid out: shrunk to fit it, with
/// the alignment of the frame and the spacing that the frame leaves them.
pub(crate) fn within_frame(
    paragraphs: &[DrawingParagraph],
    alignment: &str,
    shrinking: Shrinking,
    frame: TextFrame,
) -> Vec<DrawingParagraph> {
    let mut output = Vec::new();
    let count = paragraphs.len();
    for (index, paragraph) in paragraphs.iter().enumerate() {
        let mut style = paragraph.style.clone();
        let mut runs = paragraph.runs.clone();
        let mut marker = paragraph.marker.clone();
        if matches!(frame, TextFrame::TableCell) {
            style.indent_left = 0.0;
            style.indent_right = 0.0;
            style.first_line = 0.0;
            if index + 1 == count {
                style.spacing_after = 0.0;
            }
        }
        // PowerPoint ignores the space before the first paragraph of a text
        // box or cell, and after the last paragraph of a cell. Word keeps it, and
        // leaves the greater of the two spaces between paragraphs.
        if style.word_exact_baseline {
            let above = index.checked_sub(1).map(|index| &paragraphs[index].style);
            let taken = above.map_or(0.0, |style| style.spacing_after);
            style.spacing_before = (style.spacing_before - taken).max(0.0);
        } else if index == 0 {
            style.spacing_before = 0.0;
        }
        if !alignment.is_empty() {
            style.alignment = alignment.into();
        }
        // What is stated in points between lines and paragraphs, and the indents, stay as
        // they are.
        if shrinking != Shrinking::NONE {
            let sizes = runs.iter_mut().map(|run| &mut run.style.measurement);
            let of_marker = marker
                .iter_mut()
                .map(|marker| &mut marker.style.measurement);
            for measurement in sizes.chain(of_marker).chain([&mut style.text.measurement]) {
                measurement.size_points = shrinking.size(measurement.size_points);
            }
            style.line_spacing = shrinking.line_spacing(style.line_spacing);
            style.line_height = style.line_spacing.height(&style.text);
        }
        if is_slide(&style) {
            runs.iter_mut()
                .for_each(|run| space_on_slide(&mut run.style));
        }
        output.push(DrawingParagraph {
            role: paragraph.role.clone(),
            style,
            runs,
            marker,
            task: paragraph.task,
        });
    }
    output
}
fn space_on_slide(style: &mut TextStyle) {
    style.spacing = Spacing {
        added: style.spacing.added,
        ..slide_spacing(style.measurement.size_points)
    };
}
fn is_slide(style: &super::ParagraphStyle) -> bool {
    style.whole_point_baseline && !style.word_exact_baseline
}
fn plan_paragraphs(
    paragraphs: &[DrawingParagraph],
    width: f64,
    alignment: &str,
    shrinking: Shrinking,
    frame: TextFrame,
    measurer: &mut TextMeasurer<'_>,
) -> Result<(Vec<ParagraphText>, f64), LayoutError> {
    let mut output = Vec::new();
    let mut total = 0.0;
    let framed = within_frame(paragraphs, alignment, shrinking, frame);
    for (mut paragraph, original) in framed.into_iter().zip(paragraphs) {
        if paragraph.marker.is_some() {
            add_native_marker(&mut paragraph, original.style.first_line, measurer)?;
        }
        let DrawingParagraph { style, runs, .. } = paragraph;
        let result = super::paragraphs::plan_resolved_paragraph(
            style,
            Default::default(),
            &runs,
            width,
            measurer,
            false,
        )?;
        total += result.style.spacing_before
            + result.style.spacing_after
            + result.lines.iter().map(|line| line.height).sum::<f64>();
        output.push(result);
    }
    Ok((output, total))
}
pub(crate) fn fit(
    paragraphs: &[DrawingParagraph],
    bounds: [f64; 4],
    attributes: &Properties,
    measurer: &mut TextMeasurer<'_>,
) -> Result<FittedText, LayoutError> {
    fit_with_frame(paragraphs, bounds, attributes, TextFrame::Drawing, measurer)
}
pub(crate) fn fit_with_frame(
    paragraphs: &[DrawingParagraph],
    bounds: [f64; 4],
    attributes: &Properties,
    frame: TextFrame,
    measurer: &mut TextMeasurer<'_>,
) -> Result<FittedText, LayoutError> {
    let empty = Properties::new();
    let margin = object(attributes, "margin").unwrap_or(&empty);
    for name in ["left", "right", "top", "bottom"] {
        if let Some(value) = margin.get(name)
            && crate::drawings::length_in_drawing_units(Some(value)).is_none()
        {
            return Err(LayoutError::InvalidGeometry("invalid drawing text margin"));
        }
    }
    let left = points(margin.get("left"), 0.0);
    let top = points(margin.get("top"), 0.0);
    let mut content = [
        bounds[0] + left,
        bounds[1] + top,
        (bounds[2] - left - points(margin.get("right"), 0.0)).max(1.0),
        (bounds[3] - top - points(margin.get("bottom"), 0.0)).max(1.0),
    ];
    let initial_height = content[3];
    let alignment = text(attributes, "alignment");
    let (mut planned, mut total) = plan_paragraphs(
        paragraphs,
        content[2],
        &alignment,
        Shrinking::NONE,
        frame,
        measurer,
    )?;
    let mut shrinking = Shrinking::NONE;
    let shrinks = text(attributes, "fit") == "shrink";
    if let Some(stated) = Shrinking::stated(attributes).filter(|_| shrinks) {
        shrinking = stated;
    } else if shrinks && total > content[3] {
        let mut low = 0.1;
        let mut high = 1.0;
        for _ in 0..14 {
            let candidate = (low + high) / 2.0;
            let (_, height) = plan_paragraphs(
                paragraphs,
                content[2],
                &alignment,
                Shrinking::by(candidate),
                frame,
                measurer,
            )?;
            if height <= content[3] {
                low = candidate
            } else {
                high = candidate
            }
        }
        let mut scale = low;
        let anchor = paragraphs
            .iter()
            .flat_map(|paragraph| {
                std::iter::once(paragraph.style.text.measurement.size_points).chain(
                    paragraph
                        .runs
                        .iter()
                        .map(|run| run.style.measurement.size_points),
                )
            })
            .fold(0.0, f64::max);
        if anchor > 0.0 {
            let effective = anchor * scale;
            let mut quantized = effective.round();
            if quantized > 0.0 {
                let candidate = quantized / anchor;
                if candidate > scale
                    && plan_paragraphs(
                        paragraphs,
                        content[2],
                        &alignment,
                        Shrinking::by(candidate),
                        frame,
                        measurer,
                    )?
                    .1 > content[3] + 0.25
                {
                    quantized = effective.floor();
                }
                if quantized > 0.0 {
                    scale = quantized / anchor;
                }
            }
        }
        shrinking = Shrinking::by(scale);
    } else if text(attributes, "fit") == "resize_shape" && total > content[3] {
        content[3] = total;
    }
    if shrinking != Shrinking::NONE {
        (planned, total) = plan_paragraphs(
            paragraphs, content[2], &alignment, shrinking, frame, measurer,
        )?;
    }
    let mut top = content[1]
        + match text(attributes, "vertical_alignment").as_str() {
            "center" | "middle" => ((content[3] - total) / 2.0).max(0.0),
            "bottom" => (content[3] - total).max(0.0),
            _ => 0.0,
        };
    let mut page = TextPage::default();
    // PowerPoint clips overflowing text at the bottom of its box but draws a
    // line that rises above the top, as one in close spacing may.
    let mut clip = content;
    if !paragraphs
        .iter()
        .any(|paragraph| paragraph.style.word_exact_baseline)
    {
        let first = planned
            .first()
            .and_then(|paragraph| paragraph.lines.first());
        let overflow = planned
            .iter()
            .flat_map(|paragraph| &paragraph.lines)
            .flat_map(|line| &line.fragments)
            .filter_map(|fragment| fragment.formula.as_ref().map(|_| -fragment.top))
            .chain(first.map(rise_above_top))
            .fold(0.0, f64::max);
        clip[1] -= overflow;
        clip[3] += overflow;
    }
    // The shadow of a letter within the frame may lie beyond it.
    let runs = paragraphs.iter().flat_map(|paragraph| &paragraph.runs);
    let reach = runs
        .filter_map(|run| run.style.shadow.as_ref())
        .map(|shadow| shadow.blur + shadow.offset[0].hypot(shadow.offset[1]))
        .fold(0.0, f64::max);
    let [left, upper, width, height] = clip;
    page.operations.push(PageOperation::PushClip([
        left - reach,
        upper - reach,
        width + 2.0 * reach,
        height + 2.0 * reach,
    ]));
    let origin = top;
    let mut lowest_outline = f64::NEG_INFINITY;
    let mut outline = super::Outline::default();
    let mut above = None;
    for (paragraph, original) in planned.into_iter().zip(paragraphs) {
        let meaning = original.meaning(above);
        outline.begin(&meaning);
        above = meaning.item;
        let parts = if original.runs.iter().all(|run| run.text.trim().is_empty()) {
            Vec::new()
        } else {
            outline.paragraph()
        };
        // PowerPoint sets every baseline a whole number of points below the
        // top of the text.
        let whole_points =
            paragraph.style.whole_point_baseline && !paragraph.style.word_exact_baseline;
        top += paragraph.style.spacing_before;
        if let Some(checked) = original.task
            && let Some(line) = paragraph.lines.first()
        {
            let marker = PageOperation::ListMarker(Box::new(ListMarker {
                kind: ListMarkerKind::Task,
                checked,
                slot: [
                    content[0] + paragraph.first_frame.x,
                    top,
                    paragraph.style.text.measurement.size_points,
                    line.height,
                ],
                baseline: top + line.baseline,
                font_size: paragraph.style.text.measurement.size_points,
                color: paragraph.style.text.color.clone(),
                text: None,
            }));
            page.within(&outline.label(), |page| page.operations.push(marker));
        }
        for mut line in paragraph.lines {
            let height = line.height;
            line.translate(content[0], top);
            if whole_points {
                let offset = line.baseline - origin;
                line.translate(0.0, offset.round() - offset);
            }
            // The outlines are read only for a line that may pass the frame.
            if top + height > clip[1] + clip[3] {
                for fragment in &line.fragments {
                    if let Some([_, bottom]) = fragment.outline() {
                        lowest_outline = lowest_outline.max(bottom);
                    }
                }
            }
            page.within(&parts, |page| {
                page.push_line(PlacedTextLine { top, line });
            });
            top += height;
        }
        top += paragraph.style.spacing_after;
    }
    page.operations.push(PageOperation::PopClip);
    Ok(FittedText {
        page,
        shrinking,
        height_delta: (content[3] - initial_height).max(0.0),
        text_height: total,
        overflow: (lowest_outline - (clip[1] + clip[3])).max(0.0),
    })
}

/// Returns how far the letters and the highlights of the first line of a frame rise
/// above its top, once the baseline lies at a whole number of points.
fn rise_above_top(line: &TextLine) -> f64 {
    let letters = line
        .fragments
        .iter()
        .filter(|fragment| fragment.top < 0.5)
        .filter_map(|fragment| fragment.outline().map(|[top, _]| top));
    let highlights = line.highlights.iter().map(|highlight| highlight.top);
    let top = letters.chain(highlights).fold(f64::INFINITY, f64::min);
    line.baseline - line.baseline.round() - top
}

fn slide_spacing(size: f64) -> Spacing {
    Spacing {
        kerned: size >= LEAST_KERNED_SIZE,
        eighths: true,
        added: 0,
    }
}

/// Puts the marker of an item before its text, which begins at the indent of the item.
fn add_native_marker(
    paragraph: &mut DrawingParagraph,
    first_line: f64,
    measurer: &mut TextMeasurer<'_>,
) -> Result<(), LayoutError> {
    let slide = paragraph.style.whole_point_baseline && !paragraph.style.word_exact_baseline;
    let mut style = match &paragraph.marker {
        Some(marker) if !slide => marker.style.clone(),
        _ => paragraph.style.text.clone(),
    };
    if slide
        && paragraph.task.is_none()
        && let Some(first) = paragraph.runs.iter().find(|run| !run.text.is_empty())
    {
        // PowerPoint draws a bullet or a number in the font, the size and the
        // colour of the first word, and does not underline it.
        style.measurement = first.style.measurement.clone();
        style.color.clone_from(&first.style.color);
    }
    let spacing = if slide {
        space_on_slide(&mut style);
        slide_spacing(style.measurement.size_points)
    } else {
        Spacing::default()
    };
    let mut prefix = Vec::new();
    let space = measurer
        .measure(&style.measurement, " ", spacing)?
        .measurement;
    if paragraph.task.is_some() {
        let mut spacer = TextRun::new(" ", style.clone());
        spacer.fixed_advance = Some(style.measurement.size_points + space.layout_width);
        spacer.preserve_space = true;
        prefix.push(spacer);
    } else if let Some(marker) = &paragraph.marker {
        let mut run = TextRun::new(marker.text.clone(), style.clone());
        run.style.list_marker = true;
        if !marker.ordered {
            run.text = super::lists::set_bullet(&mut run.style, &marker.text, slide, measurer);
        }
        let advance = measurer
            .measure(&run.style.measurement, &run.text, spacing)?
            .measurement
            .layout_width;
        let hanging = if first_line < 0.0 {
            -first_line
        } else {
            advance + space.paint_width
        };
        prefix.push(run);
        let mut spacer = TextRun::new(" ", style);
        spacer.preserve_space = true;
        // The text of a slide follows at once upon a marker that fills its indent.
        let least = if slide { 0.0 } else { space.paint_width };
        spacer.fixed_advance = Some((hanging - advance).max(least));
        prefix.push(spacer);
    }
    prefix.append(&mut paragraph.runs);
    paragraph.runs = prefix;
    Ok(())
}
