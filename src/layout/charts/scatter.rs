//! Scatter charts: points that have a place along each of two value axes.
use super::{
    Chart, ChartPlanner, LayoutError,
    geometry::{ChartLayout, Rectangle},
    scale::{Scale, axis_label},
    text::{ChartMeasurement, LabelKind},
};
use crate::layout::RuleRole;

/// The distance from a point to the text of its label, as PowerPoint has it.
const LABEL_GAP: f64 = 8.0;

/// The space that Office keeps between two labels of the horizontal axis, in em. The
/// exports admit values between 1.1 and 2.2.
const CLEARANCE: f64 = 1.5;

impl ChartMeasurement<'_, '_> {
    /// Chooses the scale of the horizontal axis, and gives its last label room beside
    /// the plot.
    pub(super) fn arrange_places(
        &mut self,
        chart: &Chart,
        layout: &mut ChartLayout,
    ) -> Result<(), LayoutError> {
        if !chart.is_scatter() {
            return Ok(());
        }
        let width = layout.plot.width;
        let mut scale = Scale::of_places(chart, width, f64::MIN_POSITIVE).validate()?;
        if chart.category_visible {
            // Each round takes the next step, of which few remain.
            for _ in 0..10 {
                let mut widest: f64 = 0.0;
                for place in super::axes::ticks(scale) {
                    let label = axis_label(place, scale.label_unit(), false);
                    widest = widest.max(self.text_width(&label, chart.label_size)?);
                }
                let distance = width * scale.step / (scale.maximum - scale.minimum);
                if distance >= widest + CLEARANCE * chart.label_size {
                    break;
                }
                scale = Scale::of_places(chart, width, scale.step * 1.01).validate()?;
            }
            let mut half = |value: f64| {
                let label = axis_label(value, scale.label_unit(), false);
                self.text_width(&label, chart.label_size)
                    .map(|width| width / 2.0)
            };
            let (first, last) = (half(scale.minimum)?, half(scale.maximum)?);
            let plot = &mut layout.plot;
            let right = plot.left + plot.width - last;
            plot.left = plot
                .left
                .max(layout.chart.left + super::geometry::HIDDEN_AXIS + first);
            plot.width = (right - plot.left).max(1.0);
        }
        layout.places = Some(scale);
        Ok(())
    }
}

/// The parts of a line that lie within the plot, where a stated range may exclude some.
fn within(line: Vec<[f64; 2]>, plot: Rectangle, clips: [bool; 2]) -> Vec<Vec<[f64; 2]>> {
    let mut parts = vec![line];
    let bounds = [
        [plot.left, plot.left + plot.width],
        [plot.top, plot.top + plot.height],
    ];
    for axis in [0, 1] {
        if !clips[axis] {
            continue;
        }
        let [first, last] = bounds[axis];
        // The levels between which a line is clipped are those of its second coordinate.
        let turned = |part: Vec<[f64; 2]>| -> Vec<[f64; 2]> {
            if axis == 0 {
                part.into_iter().map(|[x, y]| [y, x]).collect()
            } else {
                part
            }
        };
        parts = parts
            .into_iter()
            .flat_map(|part| super::clipping::clip_line(&turned(part), first, last))
            .map(turned)
            .collect();
    }
    parts
}

impl ChartPlanner<'_, '_> {
    pub(super) fn scatter_chart(
        &mut self,
        chart: &Chart,
        layout: &ChartLayout,
    ) -> Result<(), LayoutError> {
        let plot = layout.plot;
        let Some(places) = layout.places else {
            return Ok(());
        };
        let values = Scale::for_chart(chart, plot.width, plot.height, false).validate()?;
        let across = |place: f64| plot.left + plot.width * places.ratio(place);
        let ticks = super::axes::ticks(places);
        let (grid_width, grid_color) = super::axes::grid_line(chart);
        let minor = super::axes::minor_ticks(chart, places);
        for &place in minor
            .iter()
            .chain(ticks.iter().filter(|_| chart.gridlines.major))
        {
            let left = across(place);
            self.rule(
                [left, plot.top],
                [left, plot.top + plot.height],
                grid_width,
                &grid_color,
                RuleRole::ChartGridline,
            );
        }
        let foreground = self.axes(chart, layout, values, false)?;
        let label_scale = chart.label_scale();
        if chart.category_visible {
            for &place in &ticks {
                let label = axis_label(place, places.label_unit(), false);
                let width = self.measurement.text_width(&label, chart.label_size)? + 2.0;
                let bounds = Rectangle::new(
                    across(place) - width / 2.0,
                    plot.top + plot.height + 5.0 * label_scale,
                    width,
                    16.0 * label_scale,
                );
                self.axis_label(
                    LabelKind::Category,
                    bounds,
                    &label,
                    chart.label_size,
                    "center",
                )?;
            }
        }
        let mut labels = Vec::new();
        for (series_index, series) in chart.series.iter().enumerate() {
            let color = chart.color(series_index).to_owned();
            let up = |value: f64| plot.top + plot.height * (1.0 - values.ratio(value));
            let points = series.places.iter().zip(&series.values);
            if series.is_line {
                let points: Vec<_> = points
                    .clone()
                    .map(|(&place, &value)| [across(place), up(value)])
                    .collect();
                for part in within(points, plot, [places.clips, values.clips]) {
                    self.path(part, false, None, Some((&color, 2.0)));
                }
            }
            for (index, (&place, &value)) in points.enumerate() {
                if !values.shows(value, value) || !places.shows(place, place) {
                    continue;
                }
                let point = [across(place), up(value)];
                self.ellipse(point, [5.0, 5.0], 24, &color);
                if chart.data_labels.enabled {
                    labels.push((point, super::bars::label(chart, series_index, index)));
                }
            }
        }
        for (point, text) in labels {
            let width = self.measurement.text_width(&text, chart.label_size)? + 2.0;
            let height = self.measurement.line_height(chart.label_size)?;
            let [left, top] = match chart.data_labels.position.as_str() {
                "ctr" => [-width / 2.0, -height / 2.0],
                "l" => [-LABEL_GAP - width + 1.0, -height / 2.0],
                "t" => [-width / 2.0, -LABEL_GAP / 2.0 - height],
                "b" => [-width / 2.0, LABEL_GAP / 2.0],
                _ => [LABEL_GAP - 1.0, -height / 2.0],
            };
            let bounds = Rectangle::new(point[0] + left, point[1] + top, width, height + 0.01);
            self.label(LabelKind::Data, bounds, &text, chart.label_size, "center")?;
        }
        self.page.operations.extend(foreground);
        Ok(())
    }
}
