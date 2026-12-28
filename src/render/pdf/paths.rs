use super::{Objects, RenderError, color, rounded};
use crate::layout::{Gradient, GradientArea, LineCap, PaintedPath};
use pdf_writer::{Content, Name, Pdf, Ref, types::FunctionShadingType};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Paints {
    opacities: BTreeMap<(u8, u8), (String, Ref)>,
    shadings: Vec<(String, Ref)>,
}
impl Paints {
    /// Lists what the content of a page or of a form names.
    pub(super) fn list(&self, resources: &mut pdf_writer::writers::Resources<'_>) {
        if !self.opacities.is_empty() {
            let mut states = resources.ext_g_states();
            for (name, reference) in self.opacities.values() {
                states.pair(Name(name.as_bytes()), *reference);
            }
        }
        if !self.shadings.is_empty() {
            let mut shadings = resources.shadings();
            for (name, reference) in &self.shadings {
                shadings.pair(Name(name.as_bytes()), *reference);
            }
        }
    }
    /// Fills the path that was built with a gradient.
    fn shade(
        &mut self,
        gradient: &Gradient,
        content: &mut Content,
        height: f64,
        document: &mut Pdf,
        objects: &mut Objects,
    ) -> Result<(), RenderError> {
        let mut steps = Vec::new();
        for pair in gradient.stops.windows(2) {
            let step = objects.allocate();
            let [first, last] = [&pair[0].1, &pair[1].1].map(|stop| color(stop));
            document
                .exponential_function(step)
                .domain([0.0, 1.0])
                .c0(first?.map(channel))
                .c1(last?.map(channel))
                .n(1.0);
            steps.push(step);
        }
        let places: Vec<f32> = gradient
            .stops
            .iter()
            .map(|(place, _)| *place as f32)
            .collect();
        let [first, inner @ .., last] = &places[..] else {
            return Ok(());
        };
        let function = objects.allocate();
        document
            .stitching_function(function)
            .domain([*first, *last])
            .functions(steps.iter().copied())
            .bounds(inner.iter().copied())
            .encode(steps.iter().flat_map(|_| [0.0, 1.0]));
        let reference = objects.allocate();
        let mut shading = document.function_shading(reference);
        shading.color_space().device_rgb();
        shading.function(function).extend([true, true]);
        match gradient.area {
            GradientArea::Axis([[left, top], [right, bottom]]) => {
                shading.shading_type(FunctionShadingType::Axial).coords([
                    rounded(left),
                    rounded(height - top),
                    rounded(right),
                    rounded(height - bottom),
                ]);
            }
            GradientArea::Circle {
                center: [x, y],
                radius,
            } => {
                let [x, y] = [rounded(x), rounded(height - y)];
                shading.shading_type(FunctionShadingType::Radial).coords([
                    x,
                    y,
                    0.0,
                    x,
                    y,
                    rounded(radius),
                ]);
            }
        }
        drop(shading);
        let name = format!("Shading{}", self.shadings.len() + 1);
        content.shading(Name(name.as_bytes()));
        self.shadings.push((name, reference));
        Ok(())
    }
    pub(super) fn name(
        &mut self,
        fill: u8,
        stroke: u8,
        document: &mut Pdf,
        objects: &mut Objects,
    ) -> String {
        self.opacities
            .entry((fill, stroke))
            .or_insert_with(|| {
                let reference = objects.allocate();
                document
                    .ext_graphics(reference)
                    .non_stroking_alpha((f64::from(fill) / 255.0 * 1000.0).round() as f32 / 1000.0)
                    .stroking_alpha((f64::from(stroke) / 255.0 * 1000.0).round() as f32 / 1000.0);
                (format!("Opacity{fill}_{stroke}"), reference)
            })
            .0
            .clone()
    }
}
/// A channel of a color from 0 to 1, to three places.
fn channel(value: u8) -> f32 {
    ((f64::from(value) / 255.0 * 1000.0).round() / 1000.0) as f32
}
pub(super) fn draw(
    content: &mut Content,
    path: &PaintedPath,
    height: f64,
    document: &mut Pdf,
    objects: &mut Objects,
    paints: &mut Paints,
) -> Result<(), RenderError> {
    content.save_state();
    let name = paints.name(
        path.fill.as_ref().map_or(255, |paint| paint.alpha),
        path.stroke
            .as_ref()
            .map_or(255, |stroke| stroke.paint.alpha),
        document,
        objects,
    );
    content.set_parameters(Name(name.as_bytes()));
    let construct = |content: &mut Content, points: &[[f64; 2]], filling: bool| {
        content.move_to(rounded(points[0][0]), rounded(height - points[0][1]));
        for point in points.iter().skip(1) {
            if filling {
                content.line_to(
                    (point[0] * 100000.0).round() as f32 / 100000.0,
                    ((height - point[1]) * 100000.0).round() as f32 / 100000.0,
                );
            } else {
                content.line_to(rounded(point[0]), rounded(height - point[1]));
            }
        }
        if filling {
            content.line_to(
                (points[0][0] * 100000.0).round() as f32 / 100000.0,
                ((height - points[0][1]) * 100000.0).round() as f32 / 100000.0,
            );
        } else if path.closed {
            // A viewer may begin the dashes anew upon a line that only the
            // closing of the path draws, so that a dashed one is stated.
            if path
                .stroke
                .as_ref()
                .is_some_and(|stroke| !stroke.dash.is_empty())
            {
                content.line_to(rounded(points[0][0]), rounded(height - points[0][1]));
            }
            content.close_path();
        }
    };
    if path.closed
        && let Some(fill) = &path.fill
    {
        let [red, green, blue] = color(&fill.color)?.map(channel);
        if fill.gradient.is_some() {
            content.save_state();
        } else {
            content.set_fill_rgb(red, green, blue);
        }
        construct(content, &path.points, true);
        for contour in &path.further {
            construct(content, contour, true);
        }
        if let Some(gradient) = &fill.gradient {
            content.clip_even_odd().end_path();
            paints.shade(gradient, content, height, document, objects)?;
            content.restore_state();
        } else {
            content.fill_even_odd();
        }
    }
    if let Some(stroke) = &path.stroke {
        let [red, green, blue] = color(&stroke.paint.color)?.map(channel);
        content
            .set_stroke_rgb(red, green, blue)
            .set_line_width(rounded(stroke.width))
            .set_dash_pattern(stroke.dash.iter().map(|value| rounded(*value)), 0.0)
            .set_line_cap(match stroke.cap {
                LineCap::Flat => pdf_writer::types::LineCapStyle::ButtCap,
                LineCap::Round => pdf_writer::types::LineCapStyle::RoundCap,
                LineCap::Square => pdf_writer::types::LineCapStyle::ProjectingSquareCap,
            })
            .set_line_join(pdf_writer::types::LineJoinStyle::RoundJoin);
        construct(content, &path.points, false);
        content.stroke();
    }
    content.restore_state();
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_rectangle(
    content: &mut Content,
    bounds: [f64; 4],
    fill: Option<&crate::layout::PathPaint>,
    stroke: Option<&crate::layout::PathStroke>,
    height: f64,
    document: &mut Pdf,
    objects: &mut Objects,
    paints: &mut Paints,
) -> Result<(), RenderError> {
    content.save_state();
    let name = paints.name(
        fill.map_or(255, |paint| paint.alpha),
        stroke.map_or(255, |stroke| stroke.paint.alpha),
        document,
        objects,
    );
    content.set_parameters(Name(name.as_bytes()));
    let rectangle = |content: &mut Content| {
        content.rect(
            rounded(bounds[0]),
            rounded(height - bounds[1]),
            rounded(bounds[2]),
            -rounded(bounds[3]),
        );
    };
    if let Some(fill) = fill {
        if let Some(gradient) = &fill.gradient {
            content.save_state();
            rectangle(content);
            content.clip_nonzero().end_path();
            paints.shade(gradient, content, height, document, objects)?;
            content.restore_state();
        } else {
            let [red, green, blue] = color(&fill.color)?.map(channel);
            content.set_fill_rgb(red, green, blue);
            rectangle(content);
            content.fill_nonzero();
        }
    }
    if let Some(stroke) = stroke {
        let [red, green, blue] = color(&stroke.paint.color)?.map(channel);
        content
            .set_stroke_rgb(red, green, blue)
            .set_line_width(rounded(stroke.width))
            .set_line_join(pdf_writer::types::LineJoinStyle::RoundJoin);
        content.set_dash_pattern(stroke.dash.iter().map(|value| rounded(*value)), 0.0);
        if stroke.dash.is_empty() {
            rectangle(content);
        } else {
            // The corner at which a viewer begins a rectangle is uncertain. The
            // dashes begin at the upper left and run clockwise, as in Office.
            let [left, top, width, depth] = bounds;
            let (right, bottom) = (left + width, top + depth);
            content.move_to(rounded(left), rounded(height - top));
            for [x, y] in [[right, top], [right, bottom], [left, bottom], [left, top]] {
                content.line_to(rounded(x), rounded(height - y));
            }
            content.close_path();
        }
        content.stroke();
    }
    content.restore_state();
    Ok(())
}
