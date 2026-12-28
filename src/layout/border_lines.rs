//! The lines and the dashes of a border of a paragraph or a table, as Word's exports
//! of borders of half a point to three points show them.
use super::{PageOperation, Rule, RuleRole};

/// The dash or the dot of Word is this share of the width that the border states.
const SCALE: f64 = 0.96;

/// The number of lines of a border, each as wide as the gap between two of them.
pub(super) fn count(style: &str) -> usize {
    match style {
        "double" => 2,
        "triple" => 3,
        _ => 1,
    }
}

/// The room that a border takes across its lines, for the stated width of one.
pub(super) fn extent(style: &str, width: f64) -> f64 {
    width * (2 * count(style) - 1) as f64
}

/// Whether a border of the style is drawn as Word draws it.
pub(crate) fn is_drawn(style: &str) -> bool {
    matches!(style, "" | "single" | "thick" | "none" | "nil")
        || count(style) > 1
        || !pattern(style).is_empty()
}

/// The dashes and the gaps of a style in turn, as multiples of the width.
fn pattern(style: &str) -> &'static [f64] {
    match style {
        "dashed" => &[4.0, 4.0],
        "dotted" => &[1.0, 1.0],
        "dashSmallGap" => &[4.0, 1.0],
        "dotDash" => &[7.0, 3.0, 3.0, 3.0],
        "dotDotDash" => &[6.0, 2.0, 2.0, 2.0, 2.0, 2.0],
        _ => &[],
    }
}

/// One line of a border, along the page or down it.
pub(super) struct BorderLine<'border> {
    pub role: RuleRole,
    pub style: &'border str,
    pub width: f64,
    pub color: &'border str,
    pub start: [f64; 2],
    pub end: [f64; 2],
}

impl BorderLine<'_> {
    pub fn paint(&self, operations: &mut Vec<PageOperation>) {
        let axis = usize::from(self.start[0] == self.end[0]);
        let (start, end) = (self.start[axis], self.end[axis]);
        let mut push = |start: f64, end: f64, dash: Vec<f64>| {
            let place = |along: f64| {
                let mut point = self.start;
                point[axis] = along;
                point
            };
            operations.push(PageOperation::Stroke {
                rule: Rule {
                    role: self.role,
                    start: place(start),
                    end: place(end),
                    width: self.width,
                    color: self.color.to_owned(),
                },
                dash,
                round_cap: false,
            });
        };
        let dashes: Vec<f64> = pattern(self.style)
            .iter()
            .map(|share| share * SCALE * self.width)
            .collect();
        if dashes.is_empty() && self.role == RuleRole::Generic {
            operations.push(PageOperation::Rule(Rule {
                role: self.role,
                start: self.start,
                end: self.end,
                width: self.width,
                color: self.color.to_owned(),
            }));
            return;
        }
        if dashes.is_empty() {
            push(start, end, Vec::new());
            return;
        }
        // The dashes of Word begin at whole periods from the edge of the page, so
        // that a border may begin within one.
        let period: f64 = dashes.iter().sum();
        let begun = (start / period).floor() * period;
        let mut dash_start = begun;
        for part in dashes.chunks(2) {
            let dash_end = dash_start + part[0];
            if dash_end > start && dash_start < end {
                push(dash_start.max(start), dash_end.min(end), Vec::new());
            }
            dash_start = dash_end + part[1];
        }
        if begun + period < end {
            push(begun + period, end, dashes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dashes(style: &str, start: f64, end: f64) -> Vec<(f64, f64, usize)> {
        let mut operations = Vec::new();
        BorderLine {
            role: RuleRole::Generic,
            style,
            width: 1.0 / SCALE,
            color: "000000",
            start: [start, 5.0],
            end: [end, 5.0],
        }
        .paint(&mut operations);
        operations
            .into_iter()
            .map(|operation| match operation {
                PageOperation::Rule(rule) => (rule.start[0], rule.end[0], 0),
                PageOperation::Stroke { rule, dash, .. } => {
                    let round = |value: f64| (value * 1000.0).round() / 1000.0;
                    (round(rule.start[0]), round(rule.end[0]), dash.len())
                }
                _ => panic!("a border is a stroke"),
            })
            .collect()
    }

    #[test]
    fn dashes_begin_at_whole_periods_of_the_page() {
        assert_eq!(dashes("single", 10.0, 50.0), [(10.0, 50.0, 0)]);
        assert_eq!(
            dashes("dashed", 10.0, 50.0),
            [(10.0, 12.0, 0), (16.0, 50.0, 2)]
        );
        // A dash of seven, a gap of three, a dot of three and a gap of three.
        assert_eq!(
            dashes("dotDash", 21.0, 50.0),
            [(21.0, 23.0, 0), (26.0, 29.0, 0), (32.0, 50.0, 4),]
        );
    }

    #[test]
    fn a_border_of_several_lines_has_gaps_as_wide_as_they_are() {
        assert_eq!(extent("single", 1.5), 1.5);
        assert_eq!(extent("double", 1.5), 4.5);
        assert_eq!(extent("triple", 1.5), 7.5);
    }
}
