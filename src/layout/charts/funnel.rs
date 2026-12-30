//! Funnels, whose bars stand about one middle, each as wide as its value asks.
use super::{
    Chart, ChartPlanner, LayoutError,
    geometry::Rectangle,
    modern::{Arrangement, LABEL_GAP, MARGIN, PLOT_MARGIN},
    text::LabelKind,
};
use crate::charts::{RULE_COLOR, chartex, modern::Modern};

impl ChartPlanner<'_, '_> {
    pub(super) fn funnel(
        &mut self,
        chart: &Chart,
        arrangement: &mut Arrangement,
    ) -> Result<(), LayoutError> {
        let (size, line) = (chart.label_size, arrangement.line);
        let mut plot = arrangement.plot;
        let top = if chart.title.trim().is_empty() {
            PLOT_MARGIN
        } else {
            4.5
        };
        plot.top += top;
        plot.height = (plot.height - top - PLOT_MARGIN).max(1.0);
        let mut widest: f64 = 0.0;
        for name in &chart.categories {
            widest = widest.max(self.measurement.text_width(name, size)?);
        }
        let widest = widest.min(plot.width / 2.0);
        let left = if chart.category_visible {
            MARGIN + widest + LABEL_GAP
        } else {
            PLOT_MARGIN
        };
        plot.left += left;
        plot.width = (plot.width - left - PLOT_MARGIN).max(1.0);
        if let Some(area) = &chart.plot_area {
            self.area(plot, &area.fill, &area.border);
        }
        let Some(series) = chart.series.first() else {
            return Ok(());
        };
        let greatest = series.values.iter().copied().fold(0.0, f64::max);
        let slot = plot.height / series.values.len().max(1) as f64;
        let gap = chart.gap_width.map(|gap| gap.clamp(0, 500) as f64 / 100.0);
        let height = slot / (1.0 + gap.unwrap_or(chartex::gap_width(Modern::Funnel)));
        let center = plot.left + plot.width / 2.0;
        for (index, &value) in series.values.iter().enumerate() {
            let middle = plot.top + slot * (index as f64 + 0.5);
            let width = if greatest > 0.0 {
                plot.width * value.max(0.0) / greatest
            } else {
                0.0
            };
            let bounds = Rectangle::new(center - width / 2.0, middle - height / 2.0, width, height);
            self.fill(bounds, chart.color(0));
            let text = Rectangle::new(plot.left, middle - line / 2.0, plot.width, line + 0.01);
            if chart.data_labels.enabled {
                let words = self.words(chart, index, value);
                self.label_on_fill(text, &words, size, "center", 0.0)?;
            }
            if chart.category_visible
                && let Some(name) = chart.categories.get(index)
            {
                let bounds = Rectangle::new(
                    plot.left - LABEL_GAP - widest - 2.0,
                    text.top,
                    widest + 2.0,
                    text.height,
                );
                self.axis_label(LabelKind::Category, bounds, name, size, "right")?;
            }
        }
        if chart.category_visible {
            let foot = plot.top + plot.height;
            self.hairline([plot.left, plot.top], [plot.left, foot], RULE_COLOR);
        }
        arrangement.plot = plot;
        Ok(())
    }
}
