use super::{HighlightRectangle, TextLine};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleRole {
    Generic,
    Divider,
    ChartAxis,
    ChartGridline,
    ColumnSeparator,
    NoteSeparator,
    TableBorder,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub role: RuleRole,
    pub start: [f64; 2],
    pub end: [f64; 2],
    pub width: f64,
    pub color: String,
}

/// Ordered page operations refer to text lines stored on the same page.
#[derive(Debug, Clone, PartialEq)]
pub enum PageOperation {
    PushRotation {
        degrees: f64,
        center: [f64; 2],
    },
    PopRotation,
    /// Draws the operations up to the matching `PopLayer` as one picture, to
    /// which the affine map and the opacity then apply. The map sends a point
    /// `(x, y)` to `(a x + c y + e, b x + d y + f)` for the coefficients
    /// `[a, b, c, d, e, f]`.
    PushLayer {
        matrix: [f64; 6],
        opacity: f64,
    },
    PopLayer,
    Path(PaintedPath),
    PaintedRectangle {
        bounds: [f64; 4],
        fill: Option<PathPaint>,
        stroke: Option<PathStroke>,
    },
    Text(usize),
    PushClip([f64; 4]),
    PopClip,
    Stroke {
        rule: Rule,
        dash: Vec<f64>,
        round_cap: bool,
    },
    Image(Box<super::PositionedImage>),
    OutlineRectangle {
        bounds: [f64; 4],
        width: f64,
        color: String,
    },
    Rectangle(HighlightRectangle),
    Rule(Rule),
    ListMarker(Box<ListMarker>),
    /// What follows up to the matching `EndPart` is the content of a part of the document.
    BeginPart(std::sync::Arc<super::Part>),
    EndPart,
}

impl PageOperation {
    /// An area of one color, which may show what lies behind it.
    pub(crate) fn area([x, top, width, height]: [f64; 4], color: String, alpha: u8) -> Self {
        if alpha == 255 {
            return Self::Rectangle(HighlightRectangle {
                x,
                top,
                width,
                height,
                color,
            });
        }
        let (right, bottom) = (x + width, top + height);
        Self::Path(PaintedPath {
            points: vec![[x, top], [right, top], [right, bottom], [x, bottom]],
            further: Vec::new(),
            closed: true,
            fill: Some(PathPaint::solid(color, alpha)),
            stroke: None,
        })
    }

    /// The edges of what the operation paints, without the width of its lines.
    pub(crate) fn edges(&self, lines: &[super::PlacedTextLine]) -> Option<[f64; 4]> {
        let of_bounds =
            |[left, top, width, height]: [f64; 4]| [left, top, left + width, top + height];
        match self {
            Self::Path(path) => {
                let points = path.points.iter().chain(path.further.iter().flatten());
                points
                    .map(|[x, y]| [*x, *y, *x, *y])
                    .reduce(|first, second| {
                        [
                            first[0].min(second[0]),
                            first[1].min(second[1]),
                            first[2].max(second[2]),
                            first[3].max(second[3]),
                        ]
                    })
            }
            Self::PaintedRectangle { bounds, .. } | Self::OutlineRectangle { bounds, .. } => {
                Some(of_bounds(*bounds))
            }
            Self::Stroke { rule, .. } | Self::Rule(rule) => {
                let ([left, top], [right, bottom]) = (rule.start, rule.end);
                Some([
                    left.min(right),
                    top.min(bottom),
                    left.max(right),
                    top.max(bottom),
                ])
            }
            Self::Image(image) => Some(of_bounds(image.clip)),
            Self::Rectangle(rectangle) => Some(of_bounds([
                rectangle.x,
                rectangle.top,
                rectangle.width,
                rectangle.height,
            ])),
            Self::ListMarker(marker) => Some(of_bounds(marker.slot)),
            Self::Text(index) => {
                let placed = &lines[*index];
                let line = &placed.line;
                Some(of_bounds([line.x, placed.top, line.width, line.height]))
            }
            _ => None,
        }
    }
    /// Moves what the operation paints.
    pub fn translate(&mut self, [horizontal, vertical]: [f64; 2]) {
        let move_point = |point: &mut [f64; 2]| {
            point[0] += horizontal;
            point[1] += vertical;
        };
        let move_bounds = |bounds: &mut [f64; 4]| {
            bounds[0] += horizontal;
            bounds[1] += vertical;
        };
        match self {
            Self::PushRotation { center, .. } => move_point(center),
            Self::PushLayer { matrix, .. } => {
                // The map T M T⁻¹ of the displaced layer differs from M in its
                // constant terms alone.
                let [first, second, third, fourth, ..] = *matrix;
                matrix[4] += horizontal - first * horizontal - third * vertical;
                matrix[5] += vertical - second * horizontal - fourth * vertical;
            }
            Self::Path(path) => {
                let contours = std::iter::once(&mut path.points).chain(&mut path.further);
                contours.flatten().for_each(move_point);
                if let Some(fill) = &mut path.fill {
                    fill.translate(move_point);
                }
            }
            Self::PaintedRectangle { bounds, fill, .. } => {
                move_bounds(bounds);
                if let Some(fill) = fill {
                    fill.translate(move_point);
                }
            }
            Self::OutlineRectangle { bounds, .. } | Self::PushClip(bounds) => move_bounds(bounds),
            Self::Stroke { rule, .. } | Self::Rule(rule) => {
                move_point(&mut rule.start);
                move_point(&mut rule.end);
            }
            Self::Image(image) => {
                move_bounds(&mut image.bounds);
                move_bounds(&mut image.clip);
                image.contours.iter_mut().flatten().for_each(move_point);
            }
            Self::Rectangle(rectangle) => {
                rectangle.x += horizontal;
                rectangle.top += vertical;
            }
            Self::ListMarker(marker) => {
                move_bounds(&mut marker.slot);
                marker.baseline += vertical;
                if let Some(text) = &mut marker.text {
                    text.translate(horizontal, vertical);
                }
            }
            Self::Text(_)
            | Self::PopClip
            | Self::PopRotation
            | Self::PopLayer
            | Self::BeginPart(_)
            | Self::EndPart => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PathPaint {
    /// The first of its colors where there is a gradient.
    pub color: String,
    pub alpha: u8,
    pub gradient: Option<std::sync::Arc<Gradient>>,
}
impl PathPaint {
    pub fn solid(color: String, alpha: u8) -> Self {
        Self {
            color,
            alpha,
            gradient: None,
        }
    }
    /// Moves the area of a gradient with what it fills.
    fn translate(&mut self, move_point: impl Fn(&mut [f64; 2])) {
        if let Some(gradient) = &mut self.gradient {
            match &mut std::sync::Arc::make_mut(gradient).area {
                GradientArea::Axis(ends) => ends.iter_mut().for_each(move_point),
                GradientArea::Circle { center, .. } => move_point(center),
            }
        }
    }
}
/// Several colors, each at its place from 0 to 1 along an area of the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Gradient {
    pub stops: Vec<(f64, String)>,
    pub area: GradientArea,
}
#[derive(Debug, Clone, PartialEq)]
pub enum GradientArea {
    /// From the first point to the second, and across the line between them.
    Axis([[f64; 2]; 2]),
    /// From the center outward.
    Circle { center: [f64; 2], radius: f64 },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineCap {
    #[default]
    Flat,
    Round,
    Square,
}
#[derive(Debug, Clone, PartialEq)]
pub struct PathStroke {
    pub paint: PathPaint,
    pub width: f64,
    pub dash: Vec<f64>,
    pub cap: LineCap,
}
/// Returns the dash pattern and the cap of a line of the given style, as Office
/// draws the presets `dash` and `dot`. A dash is four widths long and a dot is
/// one, with three widths after each. A round end lies within that length. A
/// square end is seen only where the line itself ends, and is left out.
pub(crate) fn dashes(style: &str, width: f64, cap: LineCap) -> (Vec<f64>, LineCap) {
    let (length, gap) = match style {
        "dashed" => (4.0 * width, 3.0 * width),
        "dotted" => (width, 3.0 * width),
        _ => return (Vec::new(), cap),
    };
    if cap == LineCap::Round {
        let length = (length - width).max(width / 100.0).max(0.01);
        return (vec![length, gap + width], cap);
    }
    (vec![length, gap], LineCap::Flat)
}
/// A painter-neutral polygon or open polyline in page coordinates. A fill covers
/// a point that the polygon encloses an odd number of times, as Office fills a
/// shape.
#[derive(Debug, Clone, PartialEq)]
pub struct PaintedPath {
    pub points: Vec<[f64; 2]>,
    /// The other contours of an area that has several, each of them closed.
    pub further: Vec<Vec<[f64; 2]>>,
    pub closed: bool,
    pub fill: Option<PathPaint>,
    pub stroke: Option<PathStroke>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListMarkerKind {
    Bullet,
    Ordered,
    Task,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListMarker {
    pub kind: ListMarkerKind,
    pub checked: bool,
    pub slot: [f64; 4],
    pub baseline: f64,
    pub font_size: f64,
    pub color: String,
    pub text: Option<TextLine>,
}

/// The MS Gothic ballot box glyphs, U+2610 and U+2612, that Word and PowerPoint
/// draw for a task marker, in thousandths of an em from the glyph origin with y
/// upward. The glyph advance is one em.
const UNCHECKED_TASK: &[&[[f64; 2]]] = &[
    &[
        [132.8125, 0.0],
        [132.8125, 734.375],
        [871.09375, 734.375],
        [871.09375, 0.0],
    ],
    &[
        [171.875, 46.875],
        [828.125, 46.875],
        [828.125, 687.5],
        [171.875, 687.5],
    ],
];
const CHECKED_TASK: &[&[[f64; 2]]] = &[
    &[
        [132.8125, -11.71875],
        [132.8125, 722.65625],
        [867.1875, 722.65625],
        [867.1875, -11.71875],
    ],
    &[
        [171.875, 35.15625],
        [824.21875, 35.15625],
        [824.21875, 675.78125],
        [171.875, 675.78125],
    ],
    &[
        [769.53125, 652.34375],
        [800.78125, 621.09375],
        [535.15625, 351.5625],
        [800.78125, 85.9375],
        [769.53125, 54.6875],
        [500.0, 320.3125],
        [234.375, 54.6875],
        [203.125, 85.9375],
        [468.75, 351.5625],
        [203.125, 621.09375],
        [234.375, 652.34375],
        [500.0, 386.71875],
    ],
];

impl ListMarker {
    /// Returns the centre and radius of a bullet in page coordinates. Word draws
    /// the U+2022 bullet of a list with the ArialMT glyph, a disc of radius 0.1238
    /// em centred 0.177 em after the glyph origin and 0.3503 em above the baseline;
    /// the glyph origin is the left edge of the marker's slot.
    /// Whether the bullet is drawn as its glyph in the paragraph's font, as
    /// Word draws it. A core PDF font, which has no file, has a disc instead.
    pub fn glyph_bullet(&self) -> bool {
        self.text
            .as_ref()
            .and_then(|line| line.fragments.first())
            .is_some_and(|fragment| fragment.font.bytes.is_some() || fragment.text != "•")
    }

    pub fn bullet_disc(&self) -> ([f64; 2], f64) {
        let size = self.font_size;
        (
            [self.slot[0] + 0.177 * size, self.baseline - 0.3503 * size],
            0.1238 * size,
        )
    }

    /// Returns the closed contours of a task marker's glyph in page coordinates,
    /// to be filled with the even-odd rule. The glyph origin is the left edge of
    /// the slot on the marker's baseline.
    pub fn task_contours(&self) -> Vec<Vec<[f64; 2]>> {
        let scale = self.font_size / 1000.0;
        let glyph = if self.checked {
            CHECKED_TASK
        } else {
            UNCHECKED_TASK
        };
        glyph
            .iter()
            .map(|contour| {
                contour
                    .iter()
                    .map(|[x, y]| [self.slot[0] + x * scale, self.baseline - y * scale])
                    .collect()
            })
            .collect()
    }
}

#[derive(Default)]
pub(super) struct ParagraphPainting {
    /// The page, the column and the shading of the last line, the space after its paragraph, and
    /// how far the line reaches.
    pending_fill: Option<(usize, usize, HighlightRectangle, f64, RowSpans)>,
    /// The page, the column and the bottom of the last line placed, and the
    /// space after its paragraph.
    previous_line: Option<(usize, usize, f64, f64)>,
    outline: super::Outline,
}
impl ParagraphPainting {
    pub fn clear_fill(&mut self) {
        self.pending_fill = None;
        self.previous_line = None;
    }
    pub fn place_line(
        &mut self,
        page: &mut super::TextPage,
        prepared: &super::blocks::PreparedParagraph,
        placement: super::LinePlacement,
    ) {
        let paragraph = &prepared.text;
        if placement.line_index == 0 || !self.outline.is_begun() {
            self.outline.begin(&prepared.meaning);
        }
        if placement.line_index == 0 {
            page.place_anchors(&prepared.anchors, [placement.frame.x, placement.top]);
        }
        let mut line = paragraph.lines[placement.line_index].clone();
        let relative_frame = paragraph.line_frame(placement.line_index);
        let horizontal = placement.frame.x - relative_frame.x;
        line.translate(horizontal, placement.top);
        // The box of a paragraph joined to the one before it begins where that
        // paragraph ended, if both lie in one column of one page.
        let joined_top =
            self.previous_line
                .filter(|(previous_page, previous_column, bottom, _)| {
                    placement.line_index == 0
                        && prepared.joined_above
                        && *previous_page == placement.page_number
                        && *previous_column == placement.column_index
                        && *bottom < placement.top
                });
        // The space after the paragraph above belongs to that paragraph, and
        // any further space before this one takes the shading of this one.
        let shaded_from = joined_top.map(|(_, _, bottom, spacing_after)| {
            bottom + (placement.top - bottom).min(spacing_after.max(0.0))
        });
        let joined_top = joined_top.map(|(_, _, bottom, _)| bottom);
        if !paragraph.is_empty {
            self.previous_line = Some((
                placement.page_number,
                placement.column_index,
                placement.top + placement.height,
                paragraph.style.spacing_after,
            ));
            // Word carries the shading of a paragraph across the space after
            // it only to a paragraph with which it shares its borders.
            if (paragraph.style.fill.is_some() || joined_top.is_some())
                && !prepared.separate_above
                && let Some((previous_page, previous_column, previous, spacing_after, spans)) =
                    self.pending_fill.take()
                && previous_page == placement.page_number
                && previous_column == placement.column_index
            {
                let gap = placement.top - previous.top - previous.height;
                if gap > 0.001 && spacing_after > 0.0 {
                    let edges = [previous.x, previous.x + previous.width];
                    for [left, right] in spans.within(edges) {
                        page.operations
                            .push(PageOperation::Rectangle(HighlightRectangle {
                                x: left,
                                width: right - left,
                                top: previous.top + previous.height,
                                height: gap.min(spacing_after),
                                ..previous.clone()
                            }));
                    }
                }
            }
            self.pending_fill = None;
            let spans = RowSpans::of(paragraph, placement.line_index, horizontal);
            if let Some(color) = &paragraph.style.fill {
                let box_frame = paragraph.box_frame();
                let [left, right] = shading_reach(&paragraph.borders);
                let edges = [
                    horizontal + box_frame.x - left,
                    horizontal + box_frame.x + box_frame.width + right,
                ];
                let whole = HighlightRectangle {
                    x: edges[0],
                    top: placement.top + spans.skip,
                    width: edges[1] - edges[0],
                    height: placement.height - spans.skip,
                    color: color.clone(),
                };
                // The space before a joined paragraph that exceeds the space
                // after the paragraph above it takes the lower shading.
                let above = shaded_from.filter(|top| placement.top - top > 0.001);
                for [left, right] in spans.within(edges) {
                    let rectangle = HighlightRectangle {
                        x: left,
                        width: right - left,
                        ..whole.clone()
                    };
                    if let Some(top) = above {
                        page.operations
                            .push(PageOperation::Rectangle(HighlightRectangle {
                                top,
                                height: placement.top - top,
                                ..rectangle.clone()
                            }));
                    }
                    page.operations.push(PageOperation::Rectangle(rectangle));
                }
                self.pending_fill = Some((
                    placement.page_number,
                    placement.column_index,
                    whole,
                    paragraph.style.spacing_after,
                    spans.clone(),
                ));
            }
            paint_borders(page, paragraph, &placement, horizontal, joined_top, &spans);
        } else {
            self.pending_fill = None;
            self.previous_line = None;
        }
        if placement.line_index == 0
            && let Some(prepared_marker) = &prepared.marker
        {
            let mut marker = prepared_marker.marker.clone();
            let slot_width = if prepared_marker.hanging == 0.0 {
                marker
                    .text
                    .as_ref()
                    .map_or(marker.font_size, |text| text.width.max(1.0))
            } else {
                prepared_marker.hanging
            };
            let slot_left = horizontal + paragraph.marker_shift + paragraph.continuation_frame.x
                - prepared_marker.hanging;
            marker.slot = if marker.kind == ListMarkerKind::Task {
                [line.x, placement.top, marker.font_size, placement.height]
            } else {
                [slot_left, placement.top, slot_width, placement.height]
            };
            marker.baseline = line.baseline;
            if let Some(text) = &mut marker.text {
                let horizontal = if marker.kind == ListMarkerKind::Bullet {
                    slot_left + text.width.min(marker.slot[2]) / 2.0 - text.width / 2.0
                } else {
                    slot_left
                };
                text.translate(horizontal - text.x, line.baseline - text.baseline);
            }
            page.within(&self.outline.label(), |page| {
                let marker = PageOperation::ListMarker(Box::new(marker));
                page.operations.push(marker);
            });
        }
        let line = super::PlacedTextLine {
            top: placement.top,
            line,
        };
        if paragraph.is_empty {
            page.push_line(line);
        } else {
            page.within(&self.outline.paragraph(), |page| page.push_line(line));
        }
    }
}

/// How far a row of a paragraph reaches across its column, beside the objects there.
#[derive(Clone, Default)]
struct RowSpans {
    skip: f64,
    /// The ends of the pieces on the page, with nothing where the row is that of the paragraph.
    pieces: Vec<[Option<f64>; 2]>,
}
impl RowSpans {
    fn of(paragraph: &super::ParagraphText, index: usize, horizontal: f64) -> Self {
        let Some(row) = paragraph.rows.get(index) else {
            return Self::default();
        };
        let frame = paragraph.continuation_frame;
        let end = frame.x + frame.width + paragraph.style.indent_right;
        let pieces = row.pieces.iter().map(|[left, right]| {
            let is_cut = [*left > 0.0, *right < end - 0.01];
            // The box stands off the text of a piece as at the edges of a column.
            [
                is_cut[0].then_some(horizontal + left - SIDE_RULE_CLEARANCE),
                is_cut[1].then_some(horizontal + right + SIDE_RULE_CLEARANCE),
            ]
        });
        Self {
            skip: row.skip,
            pieces: pieces.collect(),
        }
    }
    /// What the row takes of the room between two edges.
    fn within(&self, [left, right]: [f64; 2]) -> Vec<[f64; 2]> {
        if self.pieces.is_empty() {
            return vec![[left, right]];
        }
        let pieces = self.pieces.iter().map(|[first, last]| {
            [
                first.unwrap_or(left).max(left),
                last.unwrap_or(right).min(right),
            ]
        });
        pieces.filter(|[first, last]| first < last).collect()
    }
    /// Whether an edge of the paragraph is that of the row as well.
    fn reaches(&self, side: usize) -> bool {
        let outermost = if side == 0 {
            self.pieces.first()
        } else {
            self.pieces.last()
        };
        outermost.is_none_or(|piece| piece[side].is_none())
    }
}

/// The distance that Word leaves between the box of a paragraph and the space of
/// a side rule, whatever the width of the rule, and the distance by which the
/// shading and the top and bottom rules pass the box on a side without a rule.
/// Word's PDF export, whose device unit is 0.48 point, shows three units at
/// every width from 0.5 to 6 points and every space from 0 to 20 points; 1.5
/// points is the round length within that unit.
pub(super) const SIDE_RULE_CLEARANCE: f64 = 1.5;

/// Returns the distances by which the shading passes the left and the right
/// edge of the box of a paragraph. Word measures both from the right rule: the
/// shading reaches that rule, passes the left edge by the space of that rule
/// only where a left rule stands, and otherwise keeps the clearance alone. The
/// shading passes under a rule whose inner edge it meets, so that no seam shows
/// between the two.
fn shading_reach(borders: &crate::layout::ParagraphBorders) -> [f64; 2] {
    let Some(right) = &borders.right else {
        return [SIDE_RULE_CLEARANCE; 2];
    };
    let left = borders.left.as_ref().map_or(0.0, |left| {
        right.space
            + if left.space == right.space {
                left.width / 2.0
            } else {
                0.0
            }
    });
    [
        SIDE_RULE_CLEARANCE + left,
        SIDE_RULE_CLEARANCE + right.space + right.extent() - right.width / 2.0,
    ]
}

/// Side rules sit outside the box of the paragraph by their clearance and their
/// spacing; top and bottom rules occupy the height that paragraph planning
/// reserved for them.
fn paint_borders(
    page: &mut super::TextPage,
    paragraph: &super::paragraphs::ParagraphText,
    placement: &super::LinePlacement,
    horizontal: f64,
    joined_top: Option<f64>,
    spans: &RowSpans,
) {
    let borders = &paragraph.borders;
    let first = placement.line_index == 0;
    let last = placement.line_index + 1 == paragraph.lines.len();
    let box_frame = paragraph.box_frame();
    let left = horizontal + box_frame.x;
    let right = left + box_frame.width;
    let top = placement.top + spans.skip;
    let bottom = placement.top + placement.height;
    let reach = |side: &Option<crate::layout::BorderSide>| {
        SIDE_RULE_CLEARANCE + side.as_ref().map_or(0.0, crate::layout::BorderSide::outset)
    };
    let left_edge = left - reach(&borders.left);
    let right_edge = right + reach(&borders.right);
    let side_top = joined_top.unwrap_or(top);
    let edges = [
        borders.left.as_ref().filter(|_| spans.reaches(0)),
        borders.top.as_ref().filter(|_| first),
        borders.right.as_ref().filter(|_| spans.reaches(1)),
        borders.bottom.as_ref().filter(|_| last),
    ];
    // The lines of a border of several meet those of the next side one by one,
    // from the outermost to the innermost.
    let inset = |edge: usize, line: usize| {
        let side = edges[edge % 4];
        side.filter(|side| super::border_lines::count(&side.style) > 1)
            .map_or(0.0, |side| 2.0 * side.width * line as f64)
    };
    // The top and the bottom lie over the sides.
    for index in [0, 2, 1, 3] {
        let Some(side) = edges[index] else { continue };
        for line in 0..super::border_lines::count(&side.style) {
            let across = side.width * (2 * line) as f64 + side.width / 2.0;
            let (start, end) = if index % 2 == 0 {
                let x = if index == 0 {
                    left_edge + across
                } else {
                    right_edge - across
                };
                ([x, side_top + inset(1, line)], [x, bottom - inset(3, line)])
            } else {
                let y = if index == 1 {
                    top - borders.space_below_between + across
                } else {
                    bottom - across
                };
                (
                    [left_edge + inset(0, line), y],
                    [right_edge - inset(2, line), y],
                )
            };
            let parts = if index % 2 == 0 {
                vec![(start, end)]
            } else {
                let parts = spans.within([start[0], end[0]]).into_iter();
                parts
                    .map(|[left, right]| ([left, start[1]], [right, end[1]]))
                    .collect()
            };
            for (start, end) in parts {
                super::border_lines::BorderLine {
                    role: crate::layout::RuleRole::Generic,
                    style: &side.style,
                    width: side.width,
                    color: &side.color,
                    start,
                    end,
                }
                .paint(&mut page.operations);
            }
        }
    }
}
