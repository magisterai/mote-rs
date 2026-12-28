use super::{RenderError, color};
use crate::layout::{GradientArea, LineCap, PaintedPath, PathPaint, PathStroke};
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Mask, Paint, PathBuilder, Pixmap, Point,
    RadialGradient, Shader, SpreadMode, Transform,
};

fn paint(value: &PathPaint, scale: f64) -> Result<Paint<'static>, RenderError> {
    let mut paint = Paint {
        anti_alias: true,
        ..Default::default()
    };
    if let Some(shader) = shader(value, scale)? {
        paint.shader = shader;
    } else {
        let [red, green, blue] = color(&value.color)?;
        paint.set_color_rgba8(red, green, blue, value.alpha);
    }
    Ok(paint)
}

fn shader(value: &PathPaint, scale: f64) -> Result<Option<Shader<'static>>, RenderError> {
    let Some(gradient) = &value.gradient else {
        return Ok(None);
    };
    let mut stops = Vec::new();
    for (place, stop) in &gradient.stops {
        let [red, green, blue] = color(stop)?;
        let color = Color::from_rgba8(red, green, blue, value.alpha);
        stops.push(GradientStop::new(*place as f32, color));
    }
    let point = |[x, y]: [f64; 2]| Point::from_xy((x * scale) as f32, (y * scale) as f32);
    let (mode, transform) = (SpreadMode::Pad, Transform::identity());
    Ok(match gradient.area {
        GradientArea::Axis([start, end]) => {
            LinearGradient::new(point(start), point(end), stops, mode, transform)
        }
        GradientArea::Circle { center, radius } => RadialGradient::new(
            point(center),
            0.0,
            point(center),
            (radius * scale) as f32,
            stops,
            mode,
            transform,
        ),
    })
}
pub(super) fn draw(
    pixels: &mut Pixmap,
    path: &PaintedPath,
    scale: f64,
    clip: Option<&Mask>,
) -> Result<(), RenderError> {
    let mut builder = PathBuilder::new();
    for contour in std::iter::once(&path.points).chain(&path.further) {
        for (index, point) in contour.iter().enumerate() {
            let horizontal = (point[0] * scale) as f32;
            let vertical = (point[1] * scale) as f32;
            if index == 0 {
                builder.move_to(horizontal, vertical)
            } else {
                builder.line_to(horizontal, vertical)
            }
        }
        if path.closed {
            builder.close();
        }
    }
    let Some(geometry) = builder.finish() else {
        return Ok(());
    };
    if path.closed
        && let Some(fill) = &path.fill
    {
        pixels.fill_path(
            &geometry,
            &paint(fill, scale)?,
            FillRule::EvenOdd,
            Transform::identity(),
            clip,
        );
    }
    if let Some(stroke) = &path.stroke {
        if !path.closed
            && path.points.len() == 2
            && stroke.dash.is_empty()
            && (path.points[0][0] == path.points[1][0] || path.points[0][1] == path.points[1][1])
        {
            return crisp(pixels, path.points[0], path.points[1], stroke, scale, clip);
        }
        let segments = path.points.windows(2).map(|pair| [pair[0], pair[1]]).chain(
            path.closed
                .then(|| [*path.points.last().unwrap(), path.points[0]]),
        );
        if stroke.dash.is_empty() {
            // The segments meet in round joins; the free ends of an open path
            // take the cap of the stroke.
            let count = path.points.len() - 1 + usize::from(path.closed);
            let mut builder = PathBuilder::new();
            for (index, ends) in segments.enumerate() {
                let cap = |free: bool| {
                    if free && !path.closed {
                        stroke.cap
                    } else {
                        LineCap::Round
                    }
                };
                segment(
                    &mut builder,
                    ends,
                    stroke.width,
                    scale,
                    [cap(index == 0), cap(index + 1 == count)],
                );
            }
            fill_stroke(pixels, builder, &stroke.paint, clip)?;
        } else {
            dashed(pixels, &path.points, path.closed, stroke, scale, clip)?;
        }
    }
    Ok(())
}

fn fill_stroke(
    pixels: &mut Pixmap,
    builder: PathBuilder,
    value: &PathPaint,
    clip: Option<&Mask>,
) -> Result<(), RenderError> {
    if let Some(path) = builder.finish() {
        pixels.fill_path(
            &path,
            &paint(value, 1.0)?,
            FillRule::Winding,
            Transform::identity(),
            clip,
        );
    }
    Ok(())
}
/// Adds the outline of a stroke of `width` from `start` to `end`. An end with
/// a round cap is closed by a half circle, an end with a square cap reaches half
/// the width beyond its point, and an end with a flat cap stops at its point.
fn segment(
    builder: &mut PathBuilder,
    [start, end]: [[f64; 2]; 2],
    width: f64,
    scale: f64,
    [start_cap, end_cap]: [LineCap; 2],
) {
    let start = start.map(|value| value * scale);
    let end = end.map(|value| value * scale);
    let length = (end[0] - start[0]).hypot(end[1] - start[1]);
    if length == 0.0 {
        return;
    }
    let direction = [(end[0] - start[0]) / length, (end[1] - start[1]) / length];
    let radius = (width * scale / 2.0).max(0.5);
    let control = radius * 0.5522847498307936;
    let point = |along: f64, across: f64| {
        [
            (start[0] + direction[0] * along - direction[1] * across) as f32,
            (start[1] + direction[1] * along + direction[0] * across) as f32,
        ]
    };
    let reach = |cap: LineCap| if cap == LineCap::Square { radius } else { 0.0 };
    let (back, ahead) = (-reach(start_cap), length + reach(end_cap));
    let first = point(back, radius);
    builder.move_to(first[0], first[1]);
    let last = point(ahead, radius);
    builder.line_to(last[0], last[1]);
    if end_cap == LineCap::Round {
        for controls in [
            [
                [length + control, radius],
                [length + radius, control],
                [length + radius, 0.0],
            ],
            [
                [length + radius, -control],
                [length + control, -radius],
                [length, -radius],
            ],
        ] {
            let [first, second, last] = controls.map(|value| point(value[0], value[1]));
            builder.cubic_to(first[0], first[1], second[0], second[1], last[0], last[1]);
        }
    } else {
        let corner = point(ahead, -radius);
        builder.line_to(corner[0], corner[1]);
    }
    let corner = point(back, -radius);
    builder.line_to(corner[0], corner[1]);
    if start_cap == LineCap::Round {
        for controls in [
            [[-control, -radius], [-radius, -control], [-radius, 0.0]],
            [[-radius, control], [-control, radius], [0.0, radius]],
        ] {
            let [first, second, last] = controls.map(|value| point(value[0], value[1]));
            builder.cubic_to(first[0], first[1], second[0], second[1], last[0], last[1]);
        }
    }
    builder.close();
}
/// Draws a solid border, whose middle lies upon the edges of the rectangle and
/// whose edges lie between pixels. The corners are rounded, as those of a path.
fn frame(
    pixels: &mut Pixmap,
    [left, top, width, height]: [f64; 4],
    stroke: &PathStroke,
    scale: f64,
    clip: Option<&Mask>,
) -> Result<(), RenderError> {
    let line = (stroke.width * scale).round().max(1.0);
    let edge = |value: f64| (value * scale - line / 2.0).round();
    let outer = [left, top, left + width, top + height].map(edge);
    let outer = [outer[0], outer[1], outer[2] + line, outer[3] + line];
    let mut builder = PathBuilder::new();
    // The control points of a quarter of a circle.
    let (radius, control) = (line / 2.0, line / 2.0 * (1.0 - 0.5522847498307936));
    let corners = [
        ([outer[0], outer[1]], [1.0, 0.0], [0.0, 1.0]),
        ([outer[2], outer[1]], [0.0, 1.0], [-1.0, 0.0]),
        ([outer[2], outer[3]], [-1.0, 0.0], [0.0, -1.0]),
        ([outer[0], outer[3]], [0.0, -1.0], [1.0, 0.0]),
    ];
    for (index, (corner, ahead, back)) in corners.into_iter().enumerate() {
        let at = |direction: [f64; 2], distance: f64| {
            [0, 1].map(|axis| (corner[axis] + direction[axis] * distance) as f32)
        };
        let [start, first, second, end] = [
            at(back, radius),
            at(back, control),
            at(ahead, control),
            at(ahead, radius),
        ];
        if index == 0 {
            builder.move_to(start[0], start[1]);
        } else {
            builder.line_to(start[0], start[1]);
        }
        builder.cubic_to(first[0], first[1], second[0], second[1], end[0], end[1]);
    }
    builder.close();
    let inner = [
        outer[0] + line,
        outer[1] + line,
        outer[2] - line,
        outer[3] - line,
    ]
    .map(|value| value as f32);
    if let Some(inner) = tiny_skia::Rect::from_ltrb(inner[0], inner[1], inner[2], inner[3]) {
        builder.push_rect(inner);
    }
    if let Some(path) = builder.finish() {
        pixels.fill_path(
            &path,
            &paint(&stroke.paint, 1.0)?,
            FillRule::EvenOdd,
            Transform::identity(),
            clip,
        );
    }
    Ok(())
}
/// Draws the dashes of a stroke, of which the pattern runs on from one segment
/// to the next, so that a dash may turn a corner and follow a curve.
fn dashed(
    pixels: &mut Pixmap,
    points: &[[f64; 2]],
    closed: bool,
    stroke: &PathStroke,
    scale: f64,
    clip: Option<&Mask>,
) -> Result<(), RenderError> {
    let returning = closed.then(|| [points[points.len() - 1], points[0]]);
    let mut remaining = points
        .windows(2)
        .map(|pair| [pair[0], pair[1]])
        .chain(returning)
        .map(|[start, end]| (start, end, (end[0] - start[0]).hypot(end[1] - start[1])))
        .filter(|(.., length)| *length > 0.0)
        .collect::<Vec<_>>()
        .into_iter()
        .peekable();
    let length = remaining.clone().map(|(.., length)| length).sum();
    // The way along the path at which the present segment begins.
    let mut begun = 0.0;
    for (first, last) in super::dashes::segments(length, &stroke.dash)? {
        let mut parts: Vec<[[f64; 2]; 2]> = Vec::new();
        while let Some(&(start, end, length)) = remaining.peek() {
            let place = |along: f64| -> [f64; 2] {
                let share = ((along - begun) / length).clamp(0.0, 1.0);
                std::array::from_fn(|axis| start[axis] + (end[axis] - start[axis]) * share)
            };
            if first < begun + length {
                parts.push([place(first), place(last)]);
            }
            if last < begun + length {
                break;
            }
            begun += length;
            remaining.next();
        }
        if let [[start, end]] = parts[..]
            && (start[0] == end[0] || start[1] == end[1])
        {
            crisp(pixels, start, end, stroke, scale, clip)?;
            continue;
        }
        let mut builder = PathBuilder::new();
        for (index, ends) in parts.iter().enumerate() {
            let cap = |free: bool| if free { stroke.cap } else { LineCap::Round };
            let caps = [cap(index == 0), cap(index + 1 == parts.len())];
            segment(&mut builder, *ends, stroke.width, scale, caps);
        }
        fill_stroke(pixels, builder, &stroke.paint, clip)?;
    }
    Ok(())
}
fn crisp(
    pixels: &mut Pixmap,
    start: [f64; 2],
    end: [f64; 2],
    stroke: &PathStroke,
    scale: f64,
    clip: Option<&Mask>,
) -> Result<(), RenderError> {
    let source = color(&stroke.paint.color)?;
    if start == end {
        return Ok(());
    }
    let radius = (stroke.width * scale / 2.0).max(0.5);
    if stroke.cap != LineCap::Round {
        // A flat or square end is the side of a rectangle.
        let reach = if stroke.cap == LineCap::Square {
            radius
        } else {
            0.0
        };
        let (first, last) = (
            start.map(|value| value * scale),
            end.map(|value| value * scale),
        );
        let horizontal = first[1] == last[1];
        let along = (
            first[0].min(last[0]),
            first[0].max(last[0]),
            first[1].min(last[1]),
            first[1].max(last[1]),
        );
        let [left, right, top, bottom] = if horizontal {
            [
                along.0 - reach,
                along.1 + reach,
                first[1] - radius,
                first[1] + radius,
            ]
        } else {
            [
                first[0] - radius,
                first[0] + radius,
                along.2 - reach,
                along.3 + reach,
            ]
        };
        for row in
            (top.round() as i64).max(0)..(bottom.round() as i64).min(i64::from(pixels.height()))
        {
            for column in
                (left.round() as i64).max(0)..(right.round() as i64).min(i64::from(pixels.width()))
            {
                blend(
                    pixels,
                    row as usize * pixels.width() as usize + column as usize,
                    source,
                    stroke.paint.alpha,
                    clip,
                );
            }
        }
        return Ok(());
    }
    // Each pixel is painted once, so that a translucent line stays translucent.
    let [first, last] = [start, end].map(|point| point.map(|value| value * scale));
    let least = [0, 1].map(|axis| first[axis].min(last[axis]));
    let most = [0, 1].map(|axis| first[axis].max(last[axis]));
    let limits = [pixels.width(), pixels.height()].map(i64::from);
    let from = [0, 1].map(|axis| ((least[axis] - radius).floor() as i64).max(0));
    let until = [0, 1].map(|axis| ((most[axis] + radius).ceil() as i64).min(limits[axis]));
    for row in from[1]..until[1] {
        for column in from[0]..until[0] {
            let middle = [column as f64 + 0.5, row as f64 + 0.5];
            let away =
                [0, 1].map(|axis| middle[axis] - middle[axis].clamp(least[axis], most[axis]));
            if away[0].hypot(away[1]) <= radius {
                let offset = row as usize * pixels.width() as usize + column as usize;
                blend(pixels, offset, source, stroke.paint.alpha, clip);
            }
        }
    }
    Ok(())
}
/// Lays a colour of the given alpha over one pixel, unless the clip hides it.
fn blend(pixels: &mut Pixmap, offset: usize, source: [u8; 3], alpha: u8, clip: Option<&Mask>) {
    if clip.is_some_and(|mask| mask.data()[offset] == 0) {
        return;
    }
    let alpha = u32::from(alpha);
    let inverse = 255 - alpha;
    let target = &mut pixels.data_mut()[offset * 4..offset * 4 + 4];
    for channel in 0..3 {
        target[channel] =
            ((u32::from(source[channel]) * alpha + u32::from(target[channel]) * inverse + 127)
                / 255) as u8;
    }
    target[3] = 255;
}

pub(super) fn draw_rectangle(
    pixels: &mut Pixmap,
    bounds: [f64; 4],
    fill: Option<&PathPaint>,
    stroke: Option<&PathStroke>,
    scale: f64,
    clip: Option<&Mask>,
) -> Result<(), RenderError> {
    let fill_rectangle =
        |pixels: &mut Pixmap, bounds: [f64; 4], value: &PathPaint| -> Result<(), RenderError> {
            let [left, top, width, height] = bounds;
            let [left, top, right, bottom] =
                [left, top, left + width, top + height].map(|value| (value * scale).round() as f32);
            if right <= left || bottom <= top {
                return Ok(());
            }
            if let Some(rectangle) = tiny_skia::Rect::from_ltrb(left, top, right, bottom) {
                pixels.fill_rect(
                    rectangle,
                    &paint(value, scale)?,
                    Transform::identity(),
                    clip,
                );
            }
            Ok(())
        };
    if let Some(fill) = fill {
        fill_rectangle(pixels, bounds, fill)?;
    }
    if let Some(stroke) = stroke {
        let [left, top, width, height] = bounds;
        if stroke.dash.is_empty() {
            frame(pixels, bounds, stroke, scale, clip)?;
        } else {
            let corners = [
                [left, top],
                [left + width, top],
                [left + width, top + height],
                [left, top + height],
            ];
            dashed(pixels, &corners, true, stroke, scale, clip)?;
        }
    }
    Ok(())
}
