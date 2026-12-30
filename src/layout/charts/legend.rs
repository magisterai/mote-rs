use super::{
    Chart, ChartPlanner, LayoutError,
    geometry::{ChartLayout, Rectangle},
    text::ChartMeasurement,
};
pub(super) struct LegendEntry {
    pub index: usize,
    pub key: [f64; 2],
    pub text: Rectangle,
}
#[derive(Default)]
struct LegendRow {
    indices: Vec<usize>,
    width: f64,
    height: f64,
}
pub(super) fn position(chart: &Chart) -> &'static str {
    match chart.legend.position.as_str() {
        "b" | "bottom" | "" => "bottom",
        "t" | "top" => "top",
        "l" | "left" => "left",
        _ => "right",
    }
}
/// The entries of a chart keep one distance, which a line needs where it has one.
fn has_line_keys(chart: &Chart) -> bool {
    chart.is_line() || chart.series.iter().any(|series| series.is_line())
}
pub(super) fn key_width(chart: &Chart) -> f64 {
    // Office keeps the length of a line key under small labels.
    if has_line_keys(chart) {
        21.2 * chart.label_scale().max(1.0)
    } else {
        5.6 * chart.label_scale()
    }
}
/// The distance from a key's left edge to its label, as Word and PowerPoint draw it.
fn label_offset(chart: &Chart) -> f64 {
    let gap = if has_line_keys(chart) { 1.0 } else { 2.3 };
    key_width(chart) + gap * chart.label_scale()
}
const ENTRY_GAP: f64 = 6.0;
fn color_index(chart: &Chart, index: usize) -> usize {
    // A side legend names stacked lines from the uppermost down.
    let is_reversed = chart.is_line()
        && chart.kind.contains("stacked")
        && matches!(position(chart), "left" | "right");
    if chart.is_mixed() {
        // Office names the series by their forms, in the order in which it draws them.
        let mut order: Vec<usize> = Vec::new();
        for is_secondary in [false, true] {
            for part in chart.of_axis(is_secondary).kinds() {
                order.extend(part.series.iter().map(|series| series.index));
            }
        }
        return order.get(index).copied().unwrap_or(index);
    }
    if chart.kind == "bar" || is_reversed {
        chart.series.len() - 1 - index
    } else {
        index
    }
}
pub(super) fn labels(chart: &Chart) -> Vec<&str> {
    if chart.is_circular() {
        chart.categories.iter().map(String::as_str).collect()
    } else {
        (0..chart.series.len())
            .map(|index| chart.series[color_index(chart, index)].name.as_str())
            .collect()
    }
}
impl ChartMeasurement<'_, '_> {
    pub(super) fn arrange_legend(
        &mut self,
        chart: &Chart,
        layout: &mut ChartLayout,
    ) -> Result<(), LayoutError> {
        let labels = labels(chart);
        let mut bounds = layout.legend;
        if !chart.legend.enabled || labels.is_empty() || bounds.width <= 0.0 || bounds.height <= 0.0
        {
            return Ok(());
        }
        let position = position(chart);
        let side = matches!(position, "left" | "right");
        let offset = label_offset(chart);
        let label_scale = chart.label_scale();
        // Under small labels Office keeps the gap between entries, and takes
        // from a row only the height that its line of text loses.
        let row_height = 18.0 * label_scale + chart.small_label_shift(6.0);
        let entry_gap = ENTRY_GAP * label_scale.max(1.0);
        let mut widths = labels
            .iter()
            .map(|label| {
                self.text_width(label, chart.label_size)
                    .map(|width| width + 3.0)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let total_width = entry_gap * (labels.len() - 1) as f64
            + widths.iter().map(|width| offset + width).sum::<f64>();
        if !side && total_width <= bounds.width {
            // Trailing text padding does not participate in centering.
            let mut left = bounds.left
                + (bounds.width - (total_width - 2.0 * labels.len() as f64)) / 2.0
                + if chart.is_line() || super::circular(chart) {
                    0.0
                } else {
                    chart.small_label_shift(17.5)
                };
            for (index, width) in widths.iter().enumerate() {
                layout.legend_entries.push(LegendEntry {
                    index,
                    key: [left, bounds.top],
                    text: Rectangle::new(left + offset, bounds.top, *width, 16.0 * label_scale),
                });
                left += offset + width + entry_gap;
            }
            return Ok(());
        }
        let mut rows: Vec<LegendRow> = Vec::new();
        for (index, label) in labels.iter().enumerate() {
            widths[index] = if side {
                (bounds.width - offset - 4.0).max(1.0)
            } else {
                widths[index].min((bounds.width - offset).max(1.0))
            };
            let entry_width = offset + widths[index];
            let text_height = super::text::text_height(&self.text_plan(
                label,
                chart.label_size,
                "left",
                widths[index],
            )?);
            if side
                || rows
                    .last()
                    .is_none_or(|row| row.width + entry_gap + entry_width > bounds.width)
            {
                rows.push(LegendRow::default());
            }
            let row = rows.last_mut().expect("legend row was allocated");
            if !row.indices.is_empty() {
                row.width += entry_gap;
            }
            row.indices.push(index);
            row.width += entry_width;
            row.height = row.height.max(row_height.max(text_height + 2.0));
        }
        let total_height: f64 = rows.iter().map(|row| row.height).sum();
        if !side {
            let extra = (total_height - row_height).max(0.0).min(
                (layout.chart.height * 0.4 - row_height)
                    .max(0.0)
                    .min((layout.plot.height - 1.0).max(0.0)),
            );
            layout.legend.height += extra;
            layout.plot.height -= extra;
            if position == "top" {
                layout.plot.top += extra;
            } else {
                layout.legend.top -= extra;
            }
            bounds = layout.legend;
        }
        let row_scale = (bounds.height / total_height).min(1.0);
        let mut top = bounds.top + ((bounds.height - total_height * row_scale) / 2.0).max(0.0);
        for row in rows {
            let key_height = row_height;
            let row_height = row.height * row_scale;
            let mut left = if side {
                bounds.left + 2.0
            } else {
                bounds.left + (bounds.width - row.width) / 2.0
            };
            for index in row.indices {
                layout.legend_entries.push(LegendEntry {
                    index,
                    key: [left, top + (row_height - key_height) / 2.0],
                    text: Rectangle::new(
                        left + offset,
                        top,
                        widths[index],
                        (row_height - 2.0).max(row_height / 2.0),
                    ),
                });
                left += offset + widths[index] + entry_gap;
            }
            top += row_height;
        }
        Ok(())
    }
}

impl ChartPlanner<'_, '_> {
    fn legend_key(&mut self, chart: &Chart, series: usize, left: f64, top: f64, color: &str) {
        let label_scale = chart.label_scale();
        let middle = top + 8.0 * label_scale;
        // A chart of several forms has the key of each form.
        let form = chart.series.get(series).and_then(|series| series.form);
        let is_line = form.map_or(chart.is_line(), |form| form == crate::charts::Form::Line);
        if is_line {
            self.rule(
                [left, middle],
                [left + key_width(chart), middle],
                2.0,
                color,
                crate::layout::RuleRole::Generic,
            );
            if chart
                .series
                .get(series)
                .is_none_or(|series| series.has_markers())
            {
                self.ellipse(
                    [left + key_width(chart) / 2.0, middle],
                    [5.0, 5.0],
                    16,
                    color,
                );
            }
        } else if chart.kind == "stock" && (chart.series.len() != 3 || series != 2) {
            // The prices that lines and bars join have no mark.
        } else if chart.is_scatter() || chart.kind == "stock" {
            let middle = [left + key_width(chart) / 2.0, middle];
            self.ellipse(middle, [5.0, 5.0], 16, color);
        } else {
            self.fill(
                Rectangle::new(
                    left,
                    top + 5.2 * label_scale,
                    key_width(chart),
                    5.6 * label_scale,
                ),
                color,
            );
        }
    }
    pub(super) fn legend(
        &mut self,
        chart: &Chart,
        layout: &ChartLayout,
    ) -> Result<(), LayoutError> {
        let bounds = layout.legend;
        if !chart.legend.enabled || bounds.width <= 0.0 || bounds.height <= 0.0 {
            return Ok(());
        }
        let labels = labels(chart);
        if labels.is_empty() {
            return Ok(());
        }
        for entry in &layout.legend_entries {
            self.legend_key(
                chart,
                color_index(chart, entry.index),
                entry.key[0],
                entry.key[1],
                chart.color(color_index(chart, entry.index)),
            );
            self.label(
                super::text::LabelKind::Legend,
                entry.text,
                labels[entry.index],
                chart.label_size,
                "left",
            )?;
        }
        Ok(())
    }
}
