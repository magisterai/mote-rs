//! The highlights, underlines and strikes of a line of text.
use super::{LineOptions, LineSpacing, style_values};
pub(super) use rules::{Office, Ruled};

mod rules;

#[derive(Debug, Clone, PartialEq)]
pub struct HighlightRectangle {
    pub x: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub color: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecorationKind {
    Underline,
    Strike,
}
#[derive(Debug, Clone, PartialEq)]
pub struct TextDecoration {
    pub kind: DecorationKind,
    pub start: f64,
    pub end: f64,
    pub y: f64,
    pub width: f64,
    pub color: String,
    /// The opacity from 0 to 255.
    pub alpha: u8,
    pub dash: Vec<f64>,
    pub wave: Option<Wave>,
}
/// A line that runs down and up by turns, by straight ways.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wave {
    /// The length of a way down or up, along the line.
    pub half_length: f64,
    pub height: f64,
}

/// The reach of the highlights of a line above its baseline and below it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Band {
    pub above: f64,
    pub below: f64,
}
impl Band {
    /// Word fills a line from its ascender to its descender, both of which a
    /// spacing below single reduces. It leaves the space free that a spacing adds,
    /// but fills the whole of an exact line.
    pub fn of_document(spacing: LineSpacing, [ascent, descent]: [f64; 2]) -> Self {
        let share = match spacing {
            LineSpacing::Exact(height) => {
                return Self {
                    above: 0.8 * height,
                    below: 0.2 * height,
                };
            }
            LineSpacing::Multiple(multiple) => multiple.min(1.0),
            LineSpacing::AtLeast(_) => 1.0,
        };
        Self {
            above: ascent * share,
            below: descent * share,
        }
    }
}

pub(super) fn plan(
    line: &[Ruled<'_>],
    baseline: f64,
    band: Band,
    options: &LineOptions,
) -> (Vec<HighlightRectangle>, Vec<TextDecoration>) {
    let office = if options.whole_point_baseline {
        Office::PowerPoint
    } else {
        Office::Word
    };
    let mut highlights = Vec::new();
    let mut strikes = Vec::new();
    for ruled in line {
        let fragment = ruled.fragment;
        if let Some(color) = fragment
            .style
            .highlight
            .as_deref()
            .and_then(style_values::parse_color)
        {
            append_highlight(
                &mut highlights,
                HighlightRectangle {
                    x: fragment.x,
                    top: baseline - band.above,
                    width: fragment.advance,
                    height: band.above + band.below,
                    color,
                },
            );
        }
        for strike in rules::strikes(ruled, office) {
            append_decoration(&mut strikes, strike);
        }
    }
    let mut decorations = rules::underlines(line, office);
    decorations.extend(strikes);
    (highlights, decorations)
}
fn append_highlight(rectangles: &mut Vec<HighlightRectangle>, rectangle: HighlightRectangle) {
    if let Some(previous) = rectangles.last_mut()
        && previous.color == rectangle.color
        && (previous.x + previous.width - rectangle.x).abs() < 0.001
        && (previous.top - rectangle.top).abs() < 0.001
        && (previous.height - rectangle.height).abs() < 0.001
    {
        previous.width += rectangle.width;
        return;
    }
    rectangles.push(rectangle);
}
fn append_decoration(decorations: &mut Vec<TextDecoration>, decoration: TextDecoration) {
    if let Some(previous) = decorations.last_mut()
        && previous.kind == decoration.kind
        && previous.color == decoration.color
        && previous.alpha == decoration.alpha
        && previous.width == decoration.width
        && previous.dash == decoration.dash
        && previous.wave == decoration.wave
        && (previous.end - decoration.start).abs() < 0.001
        && (previous.y - decoration.y).abs() < 0.001
    {
        previous.end = decoration.end;
        return;
    }
    decorations.push(decoration);
}

impl TextDecoration {
    /// A straight line that lets through what lies behind it.
    pub(crate) fn faint_line(&self) -> super::PaintedPath {
        super::PaintedPath {
            points: vec![[self.start, self.y], [self.end, self.y]],
            further: Vec::new(),
            closed: false,
            fill: None,
            stroke: Some(super::PathStroke {
                paint: super::PathPaint::solid(self.color.clone(), self.alpha),
                width: self.width,
                dash: self.dash.clone(),
                cap: super::LineCap::Flat,
            }),
        }
    }
    /// A single band prevents overlapping short strokes from darkening raster edges.
    pub fn wave_outline(&self, width: f64) -> super::PaintedPath {
        let centerline = self.wave_points();
        let mut upper = Vec::with_capacity(centerline.len());
        let mut lower = Vec::with_capacity(centerline.len());
        for (index, point) in centerline.iter().enumerate() {
            let previous = centerline[index.saturating_sub(1)];
            let next = centerline[(index + 1).min(centerline.len() - 1)];
            let horizontal = next[0] - previous[0];
            let vertical = next[1] - previous[1];
            let length = horizontal.hypot(vertical);
            let normal = [
                -vertical / length * width / 2.0,
                horizontal / length * width / 2.0,
            ];
            upper.push([point[0] + normal[0], point[1] + normal[1]]);
            lower.push([point[0] - normal[0], point[1] - normal[1]]);
        }
        upper.extend(lower.into_iter().rev());
        super::PaintedPath {
            points: upper,
            further: Vec::new(),
            closed: true,
            stroke: None,
            fill: Some(super::PathPaint::solid(self.color.clone(), self.alpha)),
        }
    }

    /// Returns the turns of the wave, or nothing for a straight line.
    pub fn wave_points(&self) -> Vec<[f64; 2]> {
        let length = self.end - self.start;
        let Some(wave) = self.wave.filter(|wave| wave.half_length > 0.0) else {
            return Vec::new();
        };
        if length <= 0.0 || self.width <= 0.0 {
            return Vec::new();
        }
        let ways = (length / wave.half_length).round().max(1.0) as usize;
        (0..=ways)
            .map(|index| {
                let side = if index % 2 == 0 { -0.5 } else { 0.5 };
                [
                    self.start + wave.half_length * index as f64,
                    self.y + wave.height * side,
                ]
            })
            .collect()
    }
}
