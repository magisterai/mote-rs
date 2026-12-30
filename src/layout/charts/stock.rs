//! Stock charts: a line from the highest to the lowest price of each day, with a mark at the
//! closing price, or a bar from the opening price to it.
use super::{
    Chart, ChartPlanner, LayoutError,
    geometry::{ChartLayout, Rectangle},
    scale::Scale,
};
use crate::{
    charts::{RULE_WIDTH, STOCK_FALL, STOCK_LINE, STOCK_RISE},
    layout::RuleRole,
};

impl ChartPlanner<'_, '_> {
    pub(super) fn stock_chart(
        &mut self,
        chart: &Chart,
        layout: &ChartLayout,
    ) -> Result<(), LayoutError> {
        let plot = layout.plot;
        let scale = Scale::for_chart(chart, plot.width, plot.height, false).validate()?;
        let foreground = self.axes(chart, layout, scale, false)?;
        let count = chart.categories.len();
        let up = |value: f64| plot.top + plot.height * (1.0 - scale.visible_ratio(value));
        let width = RULE_WIDTH as f64 / 12700.0;
        let gap = chart.gap_width.unwrap_or(150).max(0) as f64 / 100.0;
        let thickness = plot.width / count.max(1) as f64 / (1.0 + gap);
        let mut labels = Vec::new();
        for index in 0..count {
            let across = plot.category_center(count, index);
            let prices: Vec<f64> = chart
                .series
                .iter()
                .filter_map(|series| series.values.get(index).copied())
                .collect();
            let lowest = prices.iter().copied().fold(f64::INFINITY, f64::min);
            let highest = prices.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            if prices.is_empty() || !scale.shows(lowest, highest) {
                continue;
            }
            self.rule(
                [across, up(highest)],
                [across, up(lowest)],
                width,
                STOCK_LINE,
                RuleRole::Generic,
            );
            if let [open, _, _, close] = prices[..] {
                let (top, bottom) = (up(open.max(close)), up(open.min(close)));
                let left = across - thickness / 2.0;
                let corners = Rectangle::new(left, top, thickness, bottom - top);
                let fill = if close < open { STOCK_FALL } else { STOCK_RISE };
                let points = vec![
                    [corners.left, top],
                    [corners.left + thickness, top],
                    [corners.left + thickness, bottom],
                    [corners.left, bottom],
                ];
                self.path(points, true, Some(fill), Some((STOCK_LINE, width)));
            } else if let [_, _, close] = prices[..]
                && scale.shows(close, close)
            {
                let color = chart.color(2).to_owned();
                self.ellipse([across, up(close)], [5.0, 5.0], 24, &color);
            }
            if chart.data_labels.enabled {
                for (series, price) in prices.iter().enumerate() {
                    if scale.shows(*price, *price) {
                        let text = super::bars::label(chart, series, index);
                        labels.push(([across, up(*price)], text));
                    }
                }
            }
        }
        for (point, text) in labels {
            self.point_label(chart, point, 0.0, &text)?;
        }
        self.page.operations.extend(foreground);
        Ok(())
    }
}
