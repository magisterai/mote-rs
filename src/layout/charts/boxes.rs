//! Boxes with whiskers, which sum up the values of each series.
use super::{Chart, ChartPlanner, geometry::Rectangle, scale::Scale};
use crate::charts::{RULE_WIDTH, chartex};

/// The part of its width that a box takes beside others, and the space between two boxes and the width of the end
/// of a whisker, as shares of a box.
const BOX_SHARE: f64 = 0.925;
const BOX_GAP: f64 = 0.1;
const WHISKER: f64 = 0.3;
/// The size of an outlier, and half of that of the cross at the mean.
const OUTLIER: f64 = 3.75;
const MEAN: f64 = 3.0;
impl ChartPlanner<'_, '_> {
    /// The line about a box.
    pub(super) fn frame(&mut self, bounds: Rectangle) {
        self.page
            .operations
            .push(super::PageOperation::OutlineRectangle {
                bounds: bounds.bounds(),
                width: RULE_WIDTH as f64 / 12700.0,
                color: chartex::LINE.into(),
            });
    }

    /// Draws the box of each series with its median, its mean, its whiskers and what lies beyond.
    pub(super) fn boxes(&mut self, chart: &Chart, scale: Scale, whole: Rectangle) {
        let up = |value: f64| whole.top + whole.height * (1.0 - scale.visible_ratio(value));
        let count = chart.series.len() as f64;
        let share = if count > 1.0 { BOX_SHARE } else { 1.0 };
        let width = whole.width / count.max(1.0) * share;
        for (index, series) in chart.series.iter().enumerate() {
            let Some(summary) = crate::charts::modern::summary(&series.values) else {
                continue;
            };
            let left = whole.left + width * (1.0 + BOX_GAP) * index as f64;
            let center = left + width / 2.0;
            let [low, median, high] = summary.quartiles.map(up);
            for (end, start) in summary.whiskers.map(up).into_iter().zip([low, high]) {
                self.hairline([center, start], [center, end], chartex::LINE);
                let reach = width * WHISKER / 2.0;
                self.hairline([center - reach, end], [center + reach, end], chartex::LINE);
            }
            let bounds = Rectangle::new(left, high, width, low - high);
            self.fill(bounds, chart.color(index));
            self.frame(bounds);
            self.hairline([left, median], [left + width, median], chartex::LINE);
            for outlier in summary.outliers {
                if scale.shows(outlier, outlier) {
                    let color = chart.color(index).to_owned();
                    self.ellipse([center, up(outlier)], [OUTLIER, OUTLIER], 24, chartex::LINE);
                    self.ellipse([center, up(outlier)], [OUTLIER - 1.5; 2], 24, &color);
                }
            }
            if scale.shows(summary.mean, summary.mean) {
                let mean = up(summary.mean);
                for side in [-MEAN, MEAN] {
                    let start = [center - MEAN, mean - side];
                    self.hairline(start, [center + MEAN, mean + side], chartex::LINE);
                }
            }
        }
    }
}
