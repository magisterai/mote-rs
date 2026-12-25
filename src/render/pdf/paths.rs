use super::{Objects, RenderError, color, rounded};
use crate::layout::{LineCap, PaintedPath};
use pdf_writer::{Content, Name, Pdf, Ref};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Opacities {
    pub entries: BTreeMap<(u8, u8), (String, Ref)>,
}
impl Opacities {
    pub(super) fn name(
        &mut self,
        fill: u8,
        stroke: u8,
        document: &mut Pdf,
        objects: &mut Objects,
    ) -> String {
        self.entries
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
pub(super) fn draw(
    content: &mut Content,
    path: &PaintedPath,
    height: f64,
    document: &mut Pdf,
    objects: &mut Objects,
    opacities: &mut Opacities,
) -> Result<(), RenderError> {
    content.save_state();
    let name = opacities.name(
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
        let [red, green, blue] = color(&fill.color)?
            .map(|channel| ((f64::from(channel) / 255.0 * 1000.0).round() / 1000.0) as f32);
        content.set_fill_rgb(red, green, blue);
        construct(content, &path.points, true);
        for contour in &path.further {
            construct(content, contour, true);
        }
        content.fill_even_odd();
    }
    if let Some(stroke) = &path.stroke {
        let [red, green, blue] = color(&stroke.paint.color)?
            .map(|channel| ((f64::from(channel) / 255.0 * 1000.0).round() / 1000.0) as f32);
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
    opacities: &mut Opacities,
) -> Result<(), RenderError> {
    content.save_state();
    let name = opacities.name(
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
        let [red, green, blue] = color(&fill.color)?
            .map(|value| ((f64::from(value) / 255.0 * 1000.0).round() / 1000.0) as f32);
        content.set_fill_rgb(red, green, blue);
        rectangle(content);
        content.fill_nonzero();
    }
    if let Some(stroke) = stroke {
        let [red, green, blue] = color(&stroke.paint.color)?
            .map(|value| ((f64::from(value) / 255.0 * 1000.0).round() / 1000.0) as f32);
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
