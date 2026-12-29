use super::shadow::Shadow;
use crate::drawings::gradient::Gradient;
use crate::layout::{LineCap, PaintedPath, PathPaint, PathStroke, painting::dashes};
use crate::{
    drawings::{outline::Outline, presets},
    model::{Properties, Unit, Value},
    properties::{self, object, text},
};
use std::f64::consts::PI;
use std::sync::Arc;

pub(crate) fn points(value: Option<&Value>, fallback: f64) -> f64 {
    let Some(value) = value else { return fallback };
    let units = match value {
        Value::Length { value, unit } => {
            value
                * match unit {
                    Unit::Point => 12700.0,
                    Unit::Inch => 914400.0,
                    Unit::Centimetre => 914400.0 / 2.54,
                    Unit::Millimetre => 914400.0 / 25.4,
                    Unit::Twip => 635.0,
                }
        }
        _ => match value.to_text().trim().parse::<f64>() {
            Ok(value) => value,
            Err(_) => return fallback,
        },
    };
    if units.is_finite() {
        units.round() / 12700.0
    } else {
        fallback
    }
}
pub(crate) fn rectangle(attributes: &Properties) -> [f64; 4] {
    let empty = Properties::new();
    let position = object(attributes, "position").unwrap_or(&empty);
    [
        points(position.get("x"), 0.0),
        points(position.get("y"), 0.0),
        points(position.get("width"), 288.0),
        points(position.get("height"), 144.0),
    ]
}
fn rotation(attributes: &Properties, name: &str, fallback: f64) -> f64 {
    properties::number(attributes, name)
        .map(|value| (value * 60000.0).round() / 60000.0)
        .unwrap_or(fallback)
}
fn alpha(attributes: &Properties, name: &str, fallback: u8) -> u8 {
    properties::number(attributes, name)
        .map(|value| {
            let percentage = if value <= 1.0 { value * 100.0 } else { value };
            ((percentage.clamp(0.0, 100.0) * 1000.0).round() * 255.0 / 100000.0).round() as u8
        })
        .unwrap_or(fallback)
}
fn paint(attributes: &Properties, name: &str, fallback: Option<&str>) -> Option<PathPaint> {
    let color = super::super::style_values::color(attributes, name)
        .or_else(|| fallback.map(str::to_owned))?;
    Some(PathPaint::solid(color, alpha(attributes, "opacity", 255)))
}
pub(crate) fn stroke(attributes: &Properties) -> Option<PathStroke> {
    if text(attributes, "style") == "none" {
        return None;
    }
    let width = points(attributes.get("width"), 1.0);
    if width <= 0.0 {
        return None;
    }
    let cap = match text(attributes, "cap").as_str() {
        "round" => LineCap::Round,
        "square" => LineCap::Square,
        _ => LineCap::Flat,
    };
    let (dash, cap) = dashes(&text(attributes, "style"), width, cap);
    Some(PathStroke {
        paint: paint(attributes, "color", Some("000000"))?,
        width,
        dash,
        cap,
    })
}
/// Returns the geometry of a shape within its frame: the outline that it
/// states, or else that of its preset.
pub(crate) fn within_frame(attributes: &Properties) -> presets::Geometry {
    let [_, _, width, height] = rectangle(attributes);
    of_size(attributes, [width, height])
}
/// Returns the same within a frame of the stated size.
pub(crate) fn of_size(attributes: &Properties, [width, height]: [f64; 2]) -> presets::Geometry {
    if let Some(outline) = Outline::of(attributes) {
        return outline.geometry(width, height);
    }
    presets::geometry(
        &text(attributes, "kind"),
        width,
        height,
        &presets::adjustments(
            attributes,
            [width, height].map(|length| (length * 12700.0).round() as i64),
        ),
    )
}
pub(crate) fn shape(attributes: &Properties) -> Vec<PaintedPath> {
    let bounds = rectangle(attributes);
    if bounds[2] <= 0.0 || bounds[3] <= 0.0 {
        return Vec::new();
    }
    let place = |points: &[[f64; 2]]| {
        transform(
            points
                .iter()
                .map(|point| [bounds[0] + point[0], bounds[1] + point[1]])
                .collect(),
            bounds,
            attributes,
        )
    };
    let geometry = within_frame(attributes);
    let gradient = Gradient::of(attributes.get("fill"));
    let fill = match &gradient {
        Some(gradient) => Some(PathPaint {
            color: gradient.first_color(),
            alpha: alpha(attributes, "opacity", 255),
            gradient: Some(Arc::new(gradient.painted(bounds, |point| {
                transform(vec![point], bounds, attributes)[0]
            }))),
        }),
        None => paint(attributes, "fill", None),
    };
    let stroke = object(attributes, "border").and_then(stroke);
    let mut paths = match (shadow(attributes), geometry.paths.first()) {
        (Some(shadow), Some(body)) => {
            let contours: Vec<_> = body
                .contours
                .iter()
                .map(|contour| (place(&contour.points), contour.closed))
                .collect();
            shadow.paths(&contours, fill.is_some(), stroke.as_ref())
        }
        _ => Vec::new(),
    };
    for path in &geometry.paths {
        let fill = fill
            .as_ref()
            .zip(path.brightness)
            .map(|(fill, brightness)| brightened(fill, brightness));
        let stroke = stroke.clone().filter(|_| path.stroked);
        if let [contour] = &path.contours[..]
            && (contour.closed || fill.is_none())
        {
            if fill.is_some() || stroke.is_some() {
                paths.push(PaintedPath {
                    points: place(&contour.points),
                    further: Vec::new(),
                    closed: contour.closed,
                    fill,
                    stroke,
                });
            }
            continue;
        }
        if let (Some(fill), [first, further @ ..]) = (fill, &path.contours[..]) {
            paths.push(PaintedPath {
                points: place(&first.points),
                further: further
                    .iter()
                    .filter(|contour| contour.points.len() > 2)
                    .map(|contour| place(&contour.points))
                    .collect(),
                closed: true,
                fill: Some(fill),
                stroke: None,
            });
        }
        if stroke.is_some() {
            paths.extend(path.contours.iter().map(|contour| PaintedPath {
                points: place(&contour.points),
                further: Vec::new(),
                closed: contour.closed,
                fill: None,
                stroke: stroke.clone(),
            }));
        }
    }
    paths
}
/// Returns a paint moved toward white by the share `brightness`, or toward
/// black where the share is negative.
fn brightened(paint: &PathPaint, brightness: f64) -> PathPaint {
    if brightness == 0.0 {
        return paint.clone();
    }
    let brightened = |color: &str| {
        let channel = |index: usize| {
            let value =
                u8::from_str_radix(&color[2 * index..2 * index + 2], 16).map_or(0.0, f64::from);
            let target = if brightness > 0.0 { 255.0 } else { 0.0 };
            (value + (target - value) * brightness.abs()).round() as u8
        };
        format!("{:02X}{:02X}{:02X}", channel(0), channel(1), channel(2))
    };
    let mut output = paint.clone();
    output.color = brightened(&paint.color);
    if let Some(gradient) = &mut output.gradient {
        for (_, color) in &mut Arc::make_mut(gradient).stops {
            *color = brightened(color);
        }
    }
    output
}
pub(crate) fn transform(
    points: Vec<[f64; 2]>,
    bounds: [f64; 4],
    attributes: &Properties,
) -> Vec<[f64; 2]> {
    let center = [bounds[0] + bounds[2] / 2.0, bounds[1] + bounds[3] / 2.0];
    let (sine, cosine) = (rotation(attributes, "rotation", 0.0) * PI / 180.0).sin_cos();
    points
        .into_iter()
        .map(|point| {
            let horizontal = (point[0] - center[0])
                * if properties::boolean(attributes, "flip_horizontal") {
                    -1.0
                } else {
                    1.0
                };
            let vertical = (point[1] - center[1])
                * if properties::boolean(attributes, "flip_vertical") {
                    -1.0
                } else {
                    1.0
                };
            [
                center[0] + horizontal * cosine - vertical * sine,
                center[1] + horizontal * sine + vertical * cosine,
            ]
        })
        .collect()
}
fn shadow(attributes: &Properties) -> Option<Shadow> {
    let shadow = object(attributes, "shadow")?;
    let mut paint = paint(shadow, "color", Some("000000"))?;
    // Office fades the shadow of a shape with its fill.
    let share = f64::from(alpha(attributes, "opacity", 255)) / 255.0;
    paint.alpha = (f64::from(alpha(shadow, "opacity", 89)) * share).round() as u8;
    let distance = points(shadow.get("distance"), 2.0);
    let angle = rotation(shadow, "angle", 270.0) * PI / 180.0;
    (paint.alpha > 0).then(|| Shadow {
        paint,
        offset: [distance * angle.cos(), distance * angle.sin()],
        blur: points(shadow.get("blur"), 4.0).max(0.0),
    })
}

pub(crate) fn casts_shadow(attributes: &Properties) -> bool {
    shadow(attributes).is_some()
}

/// The shadow that a text box with the bounds casts.
pub(crate) fn box_shadow(
    attributes: &Properties,
    [left, top, width, height]: [f64; 4],
    filled: bool,
    border: Option<&PathStroke>,
) -> Vec<PaintedPath> {
    let (right, bottom) = (left + width, top + height);
    let corners = vec![[left, top], [right, top], [right, bottom], [left, bottom]];
    shadow(attributes).map_or_else(Vec::new, |shadow| {
        shadow.paths(&[(corners, true)], filled, border)
    })
}

pub(crate) fn text_rectangle(attributes: &Properties) -> [f64; 4] {
    let bounds = rectangle(attributes);
    if bounds[2] <= 0.0 || bounds[3] <= 0.0 {
        return bounds;
    }
    let [left, top, right, bottom] = within_frame(attributes).text;
    [
        bounds[0] + left,
        bounds[1] + top,
        (right - left).max(1.0),
        (bottom - top).max(1.0),
    ]
}
