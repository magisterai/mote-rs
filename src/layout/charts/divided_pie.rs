//! Pies whose last parts stand in a second plot beside them, which is a smaller pie or a bar.
//! The distances were taken from exports of PowerPoint.
use super::{
    Chart, ChartPlanner, LayoutError,
    geometry::{ChartLayout, HIDDEN_AXIS, Rectangle},
    pie::{maximum_label_radius, sector_points},
    text::LabelKind,
};
use crate::{
    charts::{RULE_COLOR, RULE_WIDTH},
    layout::RuleRole,
};
use std::f64::consts::TAU;

/// The size of the second plot as a share of that of the first.
const SECOND: f64 = 0.75;
/// The distance of a label from the bar beside it.
const BAR_LABEL_GAP: f64 = 6.0;
/// The name that Office gives the sector which stands for the second plot.
const OTHERS: &str = "Other";

/// A sector or a segment with its label.
struct Part {
    color: String,
    value: f64,
    category: String,
}

impl ChartPlanner<'_, '_> {
    pub(super) fn divided_pie(
        &mut self,
        chart: &Chart,
        layout: &ChartLayout,
    ) -> Result<(), LayoutError> {
        let Some(series) = chart.series.first() else {
            return Ok(());
        };
        let count = series.values.len();
        let mut parts: Vec<Part> = (0..count)
            .map(|index| Part {
                color: chart.color(index).to_owned(),
                value: series.values[index].max(0.0),
                category: chart.categories.get(index).cloned().unwrap_or_default(),
            })
            .collect();
        let total: f64 = parts.iter().map(|part| part.value).sum();
        if total <= 0.0 || !total.is_finite() {
            return Ok(());
        }
        // The last third stands apart unless the chart states a number.
        let split = chart.split.unwrap_or(count.div_ceil(3)).min(count);
        let others = parts.split_off(count - split);
        let apart: f64 = others.iter().map(|part| part.value).sum();
        parts.push(Part {
            color: chart.color(count).to_owned(),
            value: apart,
            category: OTHERS.into(),
        });
        let is_bar = chart.kind == "bar_of_pie";
        let gap = chart.gap_width.unwrap_or(100).max(0) as f64 / 100.0;
        // The widths of both plots and of the space between them, for a radius of one.
        let (between, beside) = if is_bar {
            (gap / 2.0, SECOND)
        } else {
            (gap, 2.0 * SECOND)
        };
        let across = 2.0 + between + beside;
        let plot = layout.plot;
        let share = if chart.data_labels.enabled { 0.87 } else { 1.0 };
        let radius = (plot.height / 2.0 * share)
            .min((plot.width - 2.0 * HIDDEN_AXIS) / across)
            .max(1.0);
        let middle = [plot.center()[0], plot.center()[1] - 0.8];
        let left = middle[0] - radius * across / 2.0;
        let center = [left + radius, middle[1]];
        let second = left + radius * (2.0 + between);
        let start = TAU * apart / total / 2.0;
        let reach = radius * SECOND;
        // The lines lead to the ends of the bar, or to the top and the foot of the pie.
        let end = if is_bar { second } else { second + reach };
        for side in [-1.0, 1.0] {
            self.rule(
                [
                    center[0] + radius * start.cos(),
                    center[1] + side * radius * start.sin(),
                ],
                [end, center[1] + side * reach],
                RULE_WIDTH as f64 / 12700.0,
                RULE_COLOR,
                RuleRole::Generic,
            );
        }
        self.sectors(chart, center, radius, start, &parts, total)?;
        if !is_bar {
            let center = [second + reach, center[1]];
            return self.sectors(chart, center, reach, start, &others, total);
        }
        let mut top = center[1] - reach;
        for part in &others {
            let height = if apart > 0.0 {
                2.0 * reach * part.value / apart
            } else {
                0.0
            };
            self.fill(Rectangle::new(second, top, reach, height), &part.color);
            if chart.data_labels.enabled {
                let text = label(chart, part, total);
                let width = self.measurement.text_width(&text, chart.label_size)? + 2.0;
                let line = self.measurement.line_height(chart.label_size)?;
                let bounds = Rectangle::new(
                    second + reach + BAR_LABEL_GAP,
                    top + (height - line) / 2.0,
                    width,
                    line + 0.01,
                );
                self.label(LabelKind::Data, bounds, &text, chart.label_size, "left")?;
            }
            top += height;
        }
        Ok(())
    }

    /// Draws the sectors of one pie clockwise from an angle, with the labels upon them.
    fn sectors(
        &mut self,
        chart: &Chart,
        center: [f64; 2],
        radius: f64,
        start: f64,
        parts: &[Part],
        total: f64,
    ) -> Result<(), LayoutError> {
        let whole: f64 = parts.iter().map(|part| part.value).sum();
        if whole <= 0.0 {
            return Ok(());
        }
        let mut angle = start;
        let mut labels = Vec::new();
        for part in parts {
            let next = angle + TAU * part.value / whole;
            if part.value > 0.0 {
                self.path(
                    sector_points(center, radius, angle, next),
                    true,
                    Some(&part.color),
                    None,
                );
                labels.push(((angle + next) / 2.0, label(chart, part, total)));
            }
            angle = next;
        }
        if !chart.data_labels.enabled {
            return Ok(());
        }
        let line = self.measurement.line_height(chart.label_size)?;
        for (middle, text) in labels {
            let width = self.measurement.text_width(&text, chart.label_size)? + 4.0;
            let inside = maximum_label_radius(radius, middle, width, line);
            let distance = if inside > 0.0 { inside } else { radius * 0.78 };
            let bounds = Rectangle::new(
                center[0] + middle.cos() * distance - width / 2.0,
                center[1] + middle.sin() * distance - line / 2.0,
                width,
                line + 0.01,
            );
            self.label(LabelKind::Data, bounds, &text, chart.label_size, "center")?;
        }
        Ok(())
    }
}

fn label(chart: &Chart, part: &Part, total: f64) -> String {
    let mut words = Vec::new();
    if chart.data_labels.category {
        words.push(part.category.clone());
    }
    if chart.data_labels.series
        && let Some(series) = chart.series.first()
    {
        words.push(series.name.clone());
    }
    if chart.data_labels.value {
        words.push(part.value.to_string());
    }
    if chart.data_labels.percentage {
        words.push(format!("{:.0}%", (part.value / total * 100.0).round()));
    }
    words.join(" ")
}
