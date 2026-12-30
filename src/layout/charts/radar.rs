//! Radar charts: the categories stand about a centre, from which the values are
//! measured. The distances were taken from exports of PowerPoint.
use super::{
    Chart, ChartPlanner, LayoutError,
    geometry::{ChartLayout, Rectangle},
    scale::{Scale, axis_label},
    text::{LabelKind, text_height},
};

/// The part of the width that the label of a category may have.
const LABEL_SHARE: f64 = 0.25;
/// The space between a corner and its label: beside it, above the first corner and
/// beneath the lowest one.
const SIDE_GAP: f64 = 4.2;
const TOP_GAP: f64 = 5.0;
const BOTTOM_GAP: f64 = 4.2;
/// The distance of a data label from its point, as a share of the radius.
const DATA_LABEL_SHARE: f64 = 0.2;

struct CategoryLabel {
    text: String,
    size: [f64; 2],
}

impl ChartPlanner<'_, '_> {
    pub(super) fn radar_chart(
        &mut self,
        chart: &Chart,
        layout: &ChartLayout,
    ) -> Result<(), LayoutError> {
        let plot = layout.plot;
        let count = chart.categories.len();
        let labels = self.corner_labels(chart, plot)?;
        let direction = |index: usize| {
            let (across, up) =
                (std::f64::consts::TAU * index as f64 / count.max(1) as f64).sin_cos();
            [across, -up]
        };
        let height = |line_height: f64, lines: f64| {
            if labels.is_empty() {
                0.0
            } else {
                line_height * lines - 2.1 + 0.28 * (chart.label_size - 9.0)
            }
        };
        let line_height = self.measurement.line_height(chart.label_size)?;
        let tallest = labels
            .iter()
            .map(|label| label.size[1] / line_height)
            .fold(1.0, f64::max);
        // The step follows from the radius that labels of one line leave.
        let room = plot.height / 2.0;
        let scale =
            Scale::for_chart(chart, 0.0, room - height(line_height, 1.0), false).validate()?;
        let mut radius = room - height(line_height, tallest);
        for (index, label) in labels.iter().enumerate() {
            let across = direction(index)[0].abs();
            if across > 1e-6 {
                let free = plot.width / 2.0 - label.size[0] - SIDE_GAP * across;
                radius = radius.min(free / across);
            }
        }
        let radius = radius.max(1.0);
        let center = plot.center();
        let at = |index: usize, distance: f64| {
            let [across, down] = direction(index);
            [center[0] + across * distance, center[1] + down * distance]
        };
        let ring = |ratio: f64| (0..count).map(|index| at(index, radius * ratio)).collect();
        let (grid_width, grid_color) = super::axes::grid_line(chart);
        for value in super::axes::minor_ticks(chart, scale) {
            let points: Vec<_> = ring(scale.ratio(value));
            self.path(points, count > 2, None, Some((&grid_color, grid_width)));
        }
        let ticks = super::axes::ticks(scale);
        for &value in ticks.iter().filter(|_| chart.gridlines.major) {
            let ratio = scale.ratio(value);
            if ratio > 0.0 {
                let points: Vec<_> = ring(ratio);
                self.path(points, count > 2, None, Some((&grid_color, grid_width)));
            }
        }
        for (index, label) in labels.iter().enumerate() {
            let [across, down] = direction(index);
            let corner = at(index, radius);
            let [width, height] = label.size;
            let left = if across.abs() < 1e-6 {
                corner[0] - width / 2.0
            } else if across > 0.0 {
                corner[0] + SIDE_GAP * across
            } else {
                corner[0] + SIDE_GAP * across - width
            };
            let top = if across.abs() >= 1e-6 {
                corner[1] + 4.6 * down - height / 2.0
            } else if down < 0.0 {
                corner[1] - TOP_GAP - height
            } else {
                corner[1] + BOTTOM_GAP
            };
            let bounds = Rectangle::new(left - 1.0, top, width + 2.0, height + 0.01);
            self.axis_label(
                LabelKind::Category,
                bounds,
                &label.text,
                chart.label_size,
                "center",
            )?;
        }
        if chart.value_visible && count > 0 {
            for &value in &ticks {
                let label = axis_label(value, scale.label_unit(), false);
                let right = center[0] - 9.5 - 1.14 * (chart.label_size - 9.0);
                let middle = at(0, radius * scale.ratio(value))[1] + 0.5;
                let bounds = Rectangle::new(
                    plot.left,
                    middle - line_height / 2.0,
                    right - plot.left,
                    line_height + 0.01,
                );
                self.axis_label(
                    LabelKind::ValueAxis,
                    bounds,
                    &label,
                    chart.label_size,
                    "right",
                )?;
            }
        }
        let mut data_labels = Vec::new();
        for (series_index, series) in chart.series.iter().enumerate() {
            let color = chart.color(series_index).to_owned();
            let shown = count.min(series.values.len());
            let distance = |index: usize| {
                radius
                    * scale
                        .ratio(super::series_value(series, index))
                        .clamp(0.0, 1.0)
            };
            let points: Vec<_> = (0..shown).map(|index| at(index, distance(index))).collect();
            let closed = shown == count && count > 2;
            let is_filled = chart.kind == "filled_radar";
            if is_filled {
                self.path(points.clone(), true, Some(&color), None);
            } else {
                self.path(points.clone(), closed, None, Some((&color, 2.0)));
            }
            for (index, point) in points.into_iter().enumerate() {
                if !is_filled && series.has_markers() {
                    self.ellipse(point, [5.0, 5.0], 24, &color);
                }
                if chart.data_labels.enabled {
                    data_labels.push((
                        at(index, distance(index) + DATA_LABEL_SHARE * radius),
                        super::bars::label(chart, series_index, index),
                    ));
                }
            }
        }
        for (middle, text) in data_labels {
            let width = self.measurement.text_width(&text, chart.label_size)? + 2.0;
            let bounds = Rectangle::new(
                middle[0] - width / 2.0,
                middle[1] - line_height / 2.0,
                width,
                line_height + 0.01,
            );
            self.label(LabelKind::Data, bounds, &text, chart.label_size, "center")?;
        }
        Ok(())
    }

    /// Breaks the labels of the categories into lines of the room that each has.
    fn corner_labels(
        &mut self,
        chart: &Chart,
        plot: Rectangle,
    ) -> Result<Vec<CategoryLabel>, LayoutError> {
        if !chart.category_visible {
            return Ok(Vec::new());
        }
        let categories = chart.categories.iter();
        categories
            .map(|category| {
                let plan = self.measurement.text_plan(
                    category,
                    chart.label_size,
                    "center",
                    plot.width * LABEL_SHARE,
                )?;
                let width = plan.lines.iter().map(|line| line.width).fold(0.0, f64::max);
                Ok(CategoryLabel {
                    text: category.clone(),
                    size: [width, text_height(&plan)],
                })
            })
            .collect()
    }
}
