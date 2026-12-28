//! Underlines and strikes, as Word and PowerPoint draw them. Both take the place
//! and the thickness of a line from the font, and round them to a grid.
use super::{DecorationKind, TextDecoration, Wave};
use crate::{
    layout::{TextFragment, style_values},
    measurement::FontRules,
};

/// The lines that the font of a fragment asks for.
pub(in crate::layout) struct Ruled<'line> {
    pub fragment: &'line TextFragment,
    pub rules: FontRules,
    pub descent: f64,
    /// The baseline that an underline follows, which is that of the line for a
    /// superscript.
    pub baseline: f64,
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::layout) enum Office {
    Word,
    PowerPoint,
}
impl Office {
    /// The step of the grid, in points: Word sets a line at 300 steps to the
    /// inch, and PowerPoint at whole points.
    fn unit(self) -> f64 {
        match self {
            Self::Word => 0.24,
            Self::PowerPoint => 1.0,
        }
    }
}

/// An underline that runs on through fragments of any font and size.
struct Stretch<'line> {
    first: &'line Ruled<'line>,
    end: f64,
    /// The depth, the thickness and the descent of each part, in steps of the
    /// grid, and the width of the part.
    parts: Vec<([f64; 3], f64)>,
}
impl Stretch<'_> {
    /// The average of the parts, weighted by their widths.
    fn measures(&self) -> [f64; 3] {
        let width: f64 = self.parts.iter().map(|(_, width)| width).sum();
        [0, 1, 2].map(|field| {
            let sum: f64 = self
                .parts
                .iter()
                .map(|(measures, width)| measures[field] * width)
                .sum();
            if width > 0.0 {
                (sum / width).round()
            } else {
                self.parts[0].0[field]
            }
        })
    }
}

/// Returns the underlines of a line, those that are double after the others.
pub(super) fn underlines(line: &[Ruled<'_>], office: Office) -> Vec<TextDecoration> {
    let unit = office.unit();
    let mut stretches: Vec<Stretch<'_>> = Vec::new();
    for ruled in line {
        let (style, fragment) = (&ruled.fragment.style, ruled.fragment);
        if !style.underline || style.underline_style == "none" {
            continue;
        }
        let rule = ruled.rules.underline;
        let part = (
            [
                (rule.top / unit).round(),
                (rule.thickness / unit).round().max(1.0),
                (ruled.descent / unit).round(),
            ],
            fragment.advance,
        );
        let end = fragment.x + fragment.advance;
        match stretches.last_mut() {
            Some(stretch)
                if (stretch.end - fragment.x).abs() < 0.001
                    && (stretch.first.baseline - ruled.baseline).abs() < 0.001
                    && color(stretch.first.fragment) == color(fragment)
                    && stretch.first.fragment.style.alpha == fragment.style.alpha
                    && stretch.first.fragment.style.underline_style == style.underline_style =>
            {
                stretch.end = end;
                stretch.parts.push(part);
            }
            _ => stretches.push(Stretch {
                first: ruled,
                end,
                parts: vec![part],
            }),
        }
    }
    let (mut single, mut second) = (Vec::new(), Vec::new());
    for stretch in &stretches {
        let mut lines = match office {
            Office::Word => word(stretch),
            Office::PowerPoint => powerpoint(stretch),
        }
        .into_iter()
        .map(|line| line.placed(stretch, unit));
        single.extend(lines.next());
        second.extend(lines);
    }
    single.extend(second);
    single
}

/// A line of an underline, in steps of the grid from the baseline.
struct Step {
    top: f64,
    thickness: f64,
    dash: Vec<f64>,
    wave: Option<Wave>,
}
impl Step {
    fn solid(top: f64, thickness: f64) -> Self {
        Self {
            top,
            thickness,
            dash: Vec::new(),
            wave: None,
        }
    }
    fn dashed(top: f64, thickness: f64, dash: [f64; 2]) -> Self {
        Self {
            dash: dash.into(),
            ..Self::solid(top, thickness)
        }
    }
    fn placed(self, stretch: &Stretch<'_>, unit: f64) -> TextDecoration {
        TextDecoration {
            kind: DecorationKind::Underline,
            start: stretch.first.fragment.x,
            end: stretch.end,
            y: stretch.first.baseline + (self.top + self.thickness / 2.0) * unit,
            width: self.thickness * unit,
            color: color(stretch.first.fragment),
            alpha: stretch.first.fragment.style.alpha,
            dash: self.dash.into_iter().map(|length| length * unit).collect(),
            wave: self.wave.map(|wave| Wave {
                half_length: wave.half_length * unit,
                height: wave.height * unit,
            }),
        }
    }
}

fn word(stretch: &Stretch<'_>) -> Vec<Step> {
    let [top, thickness, descent] = stretch.measures();
    // A double line and a wave begin at half the depth of a single line. They
    // rise where they would reach below the letters.
    let half = (thickness / 2.0).ceil();
    let first = (top / 2.0).ceil();
    let second = (top + thickness - half).max(first + half + 4.0);
    let rise = (second + half - descent).max(0.0);
    match stretch.first.fragment.style.underline_style.as_str() {
        "double" => vec![
            Step::solid(first - rise, half),
            Step::solid(second - rise, half),
        ],
        "dotted" => vec![Step::dashed(top, thickness, [6.0, 6.0])],
        "dashed" => vec![Step::dashed(top, thickness, [16.0, 8.0])],
        "wave" => {
            let height = (0.41 * (top / 2.0 + thickness)).round().max(2.0);
            vec![Step {
                wave: Some(Wave {
                    half_length: 5.0,
                    height,
                }),
                ..Step::solid(first - rise + height / 2.0, 1.0)
            }]
        }
        _ => vec![Step::solid(top, thickness)],
    }
}

fn powerpoint(stretch: &Stretch<'_>) -> Vec<Step> {
    let [top, thickness, _] = stretch.measures();
    let half = (thickness / 2.0).ceil();
    match stretch.first.fragment.style.underline_style.as_str() {
        // The two lines fill twice the thickness of a single one about its upper
        // edge, and touch where that is a point.
        "double" => vec![
            Step::solid(top - thickness, half),
            Step::solid(top + thickness - half, half),
        ],
        "dotted" => vec![Step::dashed(top, thickness, [thickness; 2])],
        "dashed" => vec![Step::dashed(
            top,
            thickness,
            [3.0 * thickness, 2.0 * thickness],
        )],
        "wave" => {
            // The line is a point high, and runs at half a right angle.
            let line = std::f64::consts::FRAC_1_SQRT_2;
            let way = 2.0 * thickness - 1.0;
            vec![Step {
                wave: Some(Wave {
                    half_length: way,
                    height: way,
                }),
                ..Step::solid(top - half + (1.0 + way - line) / 2.0, line)
            }]
        }
        _ => vec![Step::solid(top, thickness)],
    }
}

/// Returns the lines that strike out the text of a fragment.
pub(super) fn strikes(ruled: &Ruled<'_>, office: Office) -> Vec<TextDecoration> {
    let (unit, fragment) = (office.unit(), ruled.fragment);
    if !fragment.style.strike {
        return Vec::new();
    }
    let rule = ruled.rules.strike;
    let top = (rule.top / unit).round();
    let thickness = (rule.thickness / unit).round().max(1.0);
    let tops = if fragment.style.double_strike {
        vec![top - thickness, top + thickness]
    } else {
        vec![top]
    };
    tops.into_iter()
        .map(|top| TextDecoration {
            kind: DecorationKind::Strike,
            start: fragment.x,
            end: fragment.x + fragment.advance,
            y: fragment.baseline + (top + thickness / 2.0) * unit,
            width: thickness * unit,
            color: text_color(fragment),
            alpha: fragment.style.alpha,
            dash: Vec::new(),
            wave: None,
        })
        .collect()
}

fn text_color(fragment: &TextFragment) -> String {
    style_values::parse_color(&fragment.style.color).unwrap_or_else(|| "111827".into())
}
fn color(fragment: &TextFragment) -> String {
    style_values::parse_color(&fragment.style.underline_color)
        .unwrap_or_else(|| text_color(fragment))
}
