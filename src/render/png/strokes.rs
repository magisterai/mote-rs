use super::{RenderError, color};
use crate::layout::Rule;
use tiny_skia::{Mask, Pixmap};
pub(super) fn paint(
    pixels: &mut Pixmap,
    rule: &Rule,
    dash: &[f64],
    round_cap: bool,
    scale: f64,
    clip: Option<&Mask>,
) -> Result<(), RenderError> {
    let length = (rule.end[0] - rule.start[0]).hypot(rule.end[1] - rule.start[1]);
    let segments = if dash.is_empty() {
        None
    } else {
        Some(super::dashes::segments(length, dash)?)
    };
    if rule.start[0] != rule.end[0] && rule.start[1] != rule.end[1] {
        let mut path = tiny_skia::PathBuilder::new();
        path.move_to(
            (rule.start[0] * scale) as f32,
            (rule.start[1] * scale) as f32,
        );
        path.line_to((rule.end[0] * scale) as f32, (rule.end[1] * scale) as f32);
        if let Some(path) = path.finish() {
            pixels.stroke_path(
                &path,
                &super::paint(&rule.color, 255, true)?,
                &tiny_skia::Stroke {
                    width: (rule.width * scale).max(1.0) as f32,
                    line_cap: if round_cap {
                        tiny_skia::LineCap::Round
                    } else {
                        tiny_skia::LineCap::Butt
                    },
                    dash: tiny_skia::StrokeDash::new(
                        dash.iter().map(|value| (value * scale) as f32).collect(),
                        0.0,
                    ),
                    ..Default::default()
                },
                tiny_skia::Transform::identity(),
                clip,
            );
        }
        return Ok(());
    }
    if dash.is_empty() && (rule.start[0] == rule.end[0] || rule.start[1] == rule.end[1]) {
        let horizontal = rule.start[1] == rule.end[1];
        let thickness = (rule.width * scale).round().max(1.0) as i64;
        let first = rule.start.map(|value| (value * scale).round() as i64);
        let last = rule.end.map(|value| (value * scale).round() as i64);
        let bounds = if horizontal {
            [
                first[0].min(last[0]),
                first[1] - thickness / 2,
                first[0].max(last[0]).max(first[0] + 1),
                first[1] - thickness / 2 + thickness,
            ]
        } else {
            [
                first[0] - thickness / 2,
                first[1].min(last[1]),
                first[0] - thickness / 2 + thickness,
                first[1].max(last[1]).max(first[1] + 1),
            ]
        };
        let [red, green, blue] = color(&rule.color)?;
        let width = pixels.width() as usize;
        for row in bounds[1].max(0)..bounds[3].min(pixels.height() as i64) {
            for column in bounds[0].max(0)..bounds[2].min(pixels.width() as i64) {
                let offset = row as usize * width + column as usize;
                if clip.is_none_or(|mask| mask.data()[offset] > 0) {
                    pixels.data_mut()[offset * 4..offset * 4 + 4]
                        .copy_from_slice(&[red, green, blue, 255]);
                }
            }
        }
        return Ok(());
    }
    for (position, next) in segments.into_iter().flatten() {
        let start = std::array::from_fn(|axis| {
            (rule.start[axis] + (rule.end[axis] - rule.start[axis]) * position / length) * scale
        });
        let end = std::array::from_fn(|axis| {
            (rule.start[axis] + (rule.end[axis] - rule.start[axis]) * next / length) * scale
        });
        if round_cap {
            super::crisp_axis_aligned(
                pixels,
                start,
                end,
                rule.width * scale,
                color(&rule.color)?,
                clip,
            );
        } else {
            flat(pixels, [start, end], rule, scale, clip)?;
        }
    }
    Ok(())
}

/// Paints a dash with flat ends upon a horizontal or a vertical rule. The dash
/// has whole pixels across the rule, as a solid one has, and covers a pixel in
/// part where it ends.
fn flat(
    pixels: &mut Pixmap,
    [start, end]: [[f64; 2]; 2],
    rule: &Rule,
    scale: f64,
    clip: Option<&Mask>,
) -> Result<(), RenderError> {
    let thickness = (rule.width * scale).round().max(1.0);
    let across = usize::from(start[1] == end[1]);
    let mut first = [start[0].min(end[0]), start[1].min(end[1])];
    let mut last = [start[0].max(end[0]), start[1].max(end[1])];
    first[across] = first[across].round() - (thickness / 2.0).floor();
    last[across] = first[across] + thickness;
    let [left, top, right, bottom] =
        [first[0], first[1], last[0], last[1]].map(|value| value as f32);
    if let Some(rectangle) = tiny_skia::Rect::from_ltrb(left, top, right, bottom) {
        pixels.fill_path(
            &tiny_skia::PathBuilder::from_rect(rectangle),
            &super::paint(&rule.color, 255, true)?,
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            clip,
        );
    }
    Ok(())
}
