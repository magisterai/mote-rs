//! A fill of several colors, for shapes, text boxes and the backgrounds of pages.
use crate::{
    layout::{Gradient as Painted, GradientArea},
    model::{Properties, Value},
    properties::{hex_color, number, text},
};

/// From the upper to the lower edge.
const DEFAULT_ANGLE: f64 = 90.0;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Gradient {
    /// The colors with their places from 0 to 100, in order.
    stops: Vec<(f64, String)>,
    angle: f64,
    is_radial: bool,
}

impl Gradient {
    /// The gradient of a normalized fill or background.
    pub fn of(value: Option<&Value>) -> Option<Self> {
        let Some(Value::Object(fields)) = value else {
            return None;
        };
        let Some(Value::Array(stops)) = fields.get("gradient") else {
            return None;
        };
        let stops = stops.iter().filter_map(|stop| match stop {
            Value::Object(stop) => {
                Some((number(stop, "position")?, hex_color(&text(stop, "color"))?))
            }
            _ => None,
        });
        Some(Self {
            stops: stops.collect(),
            angle: number(fields, "angle").unwrap_or(DEFAULT_ANGLE),
            is_radial: text(fields, "kind") == "radial",
        })
    }

    /// The color where one alone can be shown.
    pub fn first_color(&self) -> String {
        self.stops[0].1.clone()
    }

    pub fn drawingml(&self, opacity: Option<f64>) -> String {
        let alpha = opacity
            .map(super::drawingml::alpha)
            .filter(|alpha| *alpha < 100000)
            .map(|alpha| format!("<a:alpha val=\"{alpha}\"/>"))
            .unwrap_or_default();
        let stops: String = self
            .written_stops()
            .iter()
            .map(|(position, color)| {
                let position = (position * 1000.0).round();
                format!(
                    "<a:gs pos=\"{position}\"><a:srgbClr val=\"{color}\">{alpha}</a:srgbClr></a:gs>"
                )
            })
            .collect();
        let way = if self.is_radial {
            r#"<a:path path="circle"><a:fillToRect l="50000" t="50000" r="50000" b="50000"/></a:path>"#
                .into()
        } else {
            let angle = (self.angle * 60000.0).round().rem_euclid(21_600_000.0);
            format!("<a:lin ang=\"{angle}\" scaled=\"0\"/>")
        };
        format!("<a:gradFill rotWithShape=\"1\"><a:gsLst>{stops}</a:gsLst>{way}</a:gradFill>")
    }

    /// The gradient over an area. Office draws its axis through the middle, from the
    /// corner behind to the corner ahead, and its circle through the corners. `place`
    /// turns it with its object.
    pub fn painted(
        &self,
        [left, top, width, height]: [f64; 4],
        place: impl Fn([f64; 2]) -> [f64; 2],
    ) -> Painted {
        let middle = [left + width / 2.0, top + height / 2.0];
        let area = if self.is_radial {
            GradientArea::Circle {
                center: place(middle),
                radius: width.hypot(height) / 2.0,
            }
        } else {
            let (sine, cosine) = self.angle.to_radians().sin_cos();
            let half = (width * cosine).abs() / 2.0 + (height * sine).abs() / 2.0;
            let end = |half: f64| place([middle[0] + cosine * half, middle[1] + sine * half]);
            GradientArea::Axis([end(-half), end(half)])
        };
        Painted {
            stops: self
                .stops
                .iter()
                .map(|(position, color)| (position / 100.0, color.clone()))
                .collect(),
            area,
        }
    }

    /// Office for Mac draws two colors at the ends in a color space of its own, where
    /// their mixtures are brighter. It draws three as they are, so that the color in the
    /// middle is written as well.
    fn written_stops(&self) -> Vec<(f64, String)> {
        let mut stops = self.stops.clone();
        if let [(0.0, first), (100.0, last)] = &self.stops[..] {
            stops.insert(1, (50.0, mixed(first, last)));
        }
        stops
    }
}

/// The color half way between two.
fn mixed(first: &str, last: &str) -> String {
    let channel = |index: usize| {
        let of = |color: &str| {
            u16::from_str_radix(&color[2 * index..2 * index + 2], 16).unwrap_or_default()
        };
        (of(first) + of(last)).div_ceil(2)
    };
    format!("{:02X}{:02X}{:02X}", channel(0), channel(1), channel(2))
}

/// A fill in DrawingML: a gradient, or else a color.
pub(crate) fn fill(attributes: &Properties) -> Result<Option<String>, String> {
    let Some(value) = attributes.get("fill") else {
        return Ok(None);
    };
    let opacity = number(attributes, "opacity");
    match Gradient::of(Some(value)) {
        Some(gradient) => Ok(Some(gradient.drawingml(opacity))),
        None => super::drawingml::solid_fill(&value.to_text(), opacity).map(Some),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(stops: &[(f64, &str)], angle: f64) -> Gradient {
        let stops = stops
            .iter()
            .map(|(position, color)| (*position, (*color).into()));
        Gradient {
            stops: stops.collect(),
            angle,
            is_radial: false,
        }
    }

    /// As the PDF export of PowerPoint states them for a shape of 280 by 140 points.
    #[test]
    fn the_axis_reaches_from_corner_to_corner() {
        let colors = [(0.0, "FF0000"), (100.0, "0000FF")];
        for (angle, expected) in [
            (0.0, [[0.0, 70.0], [280.0, 70.0]]),
            (45.0, [[35.0, -35.0], [245.0, 175.0]]),
            (30.0, [[4.689, -8.122], [275.311, 148.122]]),
        ] {
            let painted = gradient(&colors, angle).painted([0.0, 0.0, 280.0, 140.0], |point| point);
            let GradientArea::Axis(ends) = painted.area else {
                panic!("an axis");
            };
            for (end, expected) in ends.iter().flatten().zip(expected.iter().flatten()) {
                assert!((end - expected).abs() < 0.001, "{angle}: {ends:?}");
            }
        }
    }

    #[test]
    fn two_colors_at_the_ends_are_written_with_their_middle() {
        let written = gradient(&[(0.0, "FF0000"), (100.0, "0000FF")], 0.0).drawingml(None);
        assert!(written.contains(r#"<a:gs pos="50000"><a:srgbClr val="800080">"#));
        let inner = gradient(&[(0.0, "FF0000"), (50.0, "0000FF")], 0.0).drawingml(None);
        assert_eq!(inner.matches("<a:gs ").count(), 2);
    }
}
