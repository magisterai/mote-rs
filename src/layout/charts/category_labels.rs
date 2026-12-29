//! The labels beneath the plot of a vertical chart, which Office sets level, at a
//! slant or upright, whichever has room, before it leaves some of them out.
use super::{
    Chart, ChartPlanner, LayoutError, PageOperation,
    geometry::{ChartLayout, Rectangle},
    text::{ChartMeasurement, LabelKind},
};
use crate::layout::PlacedTextLine;
use std::f64::consts::{FRAC_1_SQRT_2, SQRT_2};

// The distances were measured in exports of charts with labels of 9 points, and
// grow with the label size unless stated otherwise.

/// The height of a line of Aptos, in which charts are set, at any size.
const LINE_HEIGHT: f64 = 2500.0 / 2048.0;
/// The room that a level label of one line has beyond what a turned one of no
/// length would take.
const SLANTED_ROOM: f64 = 3.5;
const UPRIGHT_ROOM: f64 = 12.0;
/// The end of a turned label from the middle of its category, and from the axis.
const SLANTED_END: [f64; 2] = [1.9, 12.6];
const UPRIGHT_END: [f64; 2] = [3.2, 6.7];
/// The height of the line of a slanted label above its slope.
const SLANTED_LINE: f64 = 7.76;
/// What the labels may take beyond half of the plot.
const SPARE_HEIGHT: f64 = 0.1;
/// The space between the edge of the chart and the first slanted label at any
/// size, and the part of its category that the label may use.
const EDGE_SPACE: f64 = 11.0;
const CATEGORY_SHARE: f64 = 1.05;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Direction {
    #[default]
    Level,
    Slanted,
    Upright,
}

#[derive(Default)]
pub(super) struct CategoryLabels {
    direction: Direction,
    /// Every how many categories one has its label.
    interval: usize,
    line_height: f64,
    /// The labels that are drawn, and the width by which a turned one is placed.
    labels: Vec<(String, f64)>,
    /// The height that they take beyond that of one level line.
    pub further_height: f64,
    pub shortened: bool,
}

impl ChartMeasurement<'_, '_> {
    /// Chooses the direction of the labels and gives them their room of the plot.
    pub(super) fn arrange_categories(
        &mut self,
        chart: &Chart,
        layout: &mut ChartLayout,
    ) -> Result<(), LayoutError> {
        let count = chart.categories.len();
        if count == 0
            || !chart.category_visible
            || super::horizontal(chart)
            || super::circular(chart)
            || super::radar(chart)
        {
            return Ok(());
        }
        let (size, scale) = (chart.label_size, chart.label_scale());
        let line_height = size * LINE_HEIGHT;
        let category = layout.plot.width / count as f64;
        let interval = (line_height / category).ceil().max(1.0) as usize;
        let slot = category * interval as f64;
        let limit = (layout.plot.height + SPARE_HEIGHT * scale) / 2.0;
        let mut arranged = CategoryLabels {
            interval,
            line_height,
            shortened: interval > 1,
            ..Default::default()
        };
        let shown: Vec<_> = chart.categories.iter().step_by(interval).collect();
        let mut lines = 1;
        let mut longest_word: f64 = 0.0;
        for word in shown.iter().flat_map(|label| label.split_whitespace()) {
            longest_word = longest_word.max(self.text_width(word, size)?);
        }
        if longest_word <= slot {
            for label in &shown {
                let plan = self.text_plan(label, size, "center", slot)?;
                lines = lines.max(plan.lines.len());
            }
        }
        if longest_word <= slot && lines as f64 * line_height <= limit {
            arranged.labels = shown
                .into_iter()
                .map(|label| (label.clone(), 0.0))
                .collect();
            arranged.further_height = (lines - 1) as f64 * line_height;
        } else {
            arranged.direction = if slot >= line_height * SQRT_2 {
                Direction::Slanted
            } else {
                Direction::Upright
            };
            let slanted = arranged.direction == Direction::Slanted;
            let room = if slanted {
                (limit - SLANTED_LINE * scale) * SQRT_2
            } else {
                limit
            };
            for label in shown {
                let (label, width, shortened) = self.shorten(label, size, room)?;
                arranged.shortened |= shortened;
                arranged.labels.push((label, width));
            }
            let widths = arranged.labels.iter().map(|(_, width)| *width);
            let widest = widths.fold(0.0, f64::max);
            let taken = if slanted {
                widest * FRAC_1_SQRT_2 - SLANTED_ROOM * scale
            } else {
                widest - UPRIGHT_ROOM * scale
            };
            arranged.further_height = taken.max(0.0);
            if slanted {
                // The first label may reach beyond the labels of the value axis.
                let left = layout.chart.left + EDGE_SPACE + arranged.labels[0].1 * FRAC_1_SQRT_2
                    - CATEGORY_SHARE * category / 2.0;
                let right = layout.plot.left + layout.plot.width;
                layout.plot.left = layout.plot.left.max(left).min(right - 1.0);
                layout.plot.width = right - layout.plot.left;
            }
        }
        layout.plot.height = (layout.plot.height - arranged.further_height).max(1.0);
        layout.category_labels = arranged;
        Ok(())
    }

    /// Cuts a label that exceeds its room behind a word, or within its first word.
    /// The room is that beside the sign of the omission, and so is the width.
    fn shorten(
        &mut self,
        label: &str,
        size: f64,
        room: f64,
    ) -> Result<(String, f64, bool), LayoutError> {
        let whole = self.text_width(label, size)?;
        if whole <= room + self.text_width("…", size)? {
            return Ok((label.to_owned(), whole, false));
        }
        let mut best = ("", 0.0);
        let mut within_word = true;
        for (end, letter) in label.char_indices().skip(1) {
            let part = label[..end].trim_end();
            let width = self.text_width(part, size)?;
            if width > room {
                break;
            }
            if letter.is_whitespace() || within_word {
                best = (part, width);
            }
            within_word &= !letter.is_whitespace();
        }
        Ok((format!("{}…", best.0), best.1, true))
    }
}

impl ChartPlanner<'_, '_> {
    /// Draws the labels, whose place begins at the stated height.
    pub(super) fn category_labels(
        &mut self,
        chart: &Chart,
        layout: &ChartLayout,
        top: f64,
    ) -> Result<(), LayoutError> {
        let arranged = &layout.category_labels;
        let scale = chart.label_scale();
        let count = chart.categories.len();
        let slot = layout.plot.width / count.max(1) as f64 * arranged.interval as f64;
        let color = self.axis_label_color.clone();
        for (index, (label, width)) in arranged.labels.iter().enumerate() {
            let middle = layout
                .plot
                .category_center(count, index * arranged.interval);
            let ([right, down], degrees) = match arranged.direction {
                Direction::Level => {
                    let lines = self
                        .measurement
                        .text_plan(label, chart.label_size, "center", slot)?
                        .lines
                        .len();
                    let further = lines.saturating_sub(1) as f64 * arranged.line_height;
                    let bounds = Rectangle::new(
                        middle - slot / 2.0,
                        top + 5.0 * scale,
                        slot,
                        16.0 * scale + further,
                    );
                    self.axis_label(
                        LabelKind::Category,
                        bounds,
                        label,
                        chart.label_size,
                        "center",
                    )?;
                    continue;
                }
                Direction::Slanted => (SLANTED_END, -45.0),
                Direction::Upright => (UPRIGHT_END, -90.0),
            };
            let end = [middle + right * scale, top + down * scale];
            let previous = std::mem::replace(&mut self.measurement.color, color.clone());
            let plan = self
                .measurement
                .text_plan(label, chart.label_size, "left", f64::MAX);
            self.measurement.color = previous;
            let Some(mut line) = plan?.lines.into_iter().next() else {
                continue;
            };
            line.translate(end[0] - width - line.x, end[1] - line.baseline);
            self.page.operations.push(PageOperation::PushRotation {
                degrees,
                center: end,
            });
            let top = end[1] - arranged.line_height;
            self.page.push_line(PlacedTextLine { top, line });
            self.page.operations.push(PageOperation::PopRotation);
        }
        self.shortened_categories |= arranged.shortened;
        Ok(())
    }
}
