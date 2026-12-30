use crate::charts::{Chart, Range};

#[derive(Clone, Copy)]
pub(super) struct Scale {
    pub minimum: f64,
    pub maximum: f64,
    pub step: f64,
    /// A scale with a stated bound may exclude data, and its marks are then
    /// confined to the plot. An automatic scale contains all of its data.
    pub clips: bool,
}
impl Scale {
    fn automatic(minimum: f64, maximum: f64, step: f64) -> Self {
        Self {
            minimum,
            maximum,
            step,
            clips: false,
        }
    }
    pub fn ratio(self, value: f64) -> f64 {
        let span = self.maximum - self.minimum;
        if span <= 0.0 {
            0.0
        } else {
            (value - self.minimum) / span
        }
    }
    pub fn visible_ratio(self, value: f64) -> f64 {
        let ratio = self.ratio(value);
        if self.clips {
            ratio.clamp(0.0, 1.0)
        } else {
            ratio
        }
    }
    pub fn shows(self, lower: f64, upper: f64) -> bool {
        !self.clips || (upper >= self.minimum && lower <= self.maximum)
    }
    /// Office places the category axis at zero, or at the bound nearest zero
    /// when the range excludes zero.
    pub fn crossing(self) -> f64 {
        0.0_f64.clamp(self.minimum, self.maximum)
    }
    /// A bar or an area stands on the category axis, so that its base lies
    /// within the plot even where the range excludes zero.
    pub fn base_ratio(self, base: f64) -> f64 {
        self.ratio(base).clamp(0.0, 1.0)
    }
    /// The ticks of a stated range start at its minimum, which need not be a
    /// multiple of the step, and a stated step need not be a single digit. A
    /// label then needs the digits of both.
    pub fn label_unit(self) -> f64 {
        let whole = |quotient: f64| (quotient - quotient.round()).abs() < 1e-6;
        let mut unit = 10.0_f64.powf(self.step.log10().floor());
        if !unit.is_finite() || unit <= 0.0 || whole(self.step / unit) {
            unit = self.step;
        }
        for _ in 0..6 {
            if whole(self.minimum / unit) && whole(self.step / unit) {
                break;
            }
            unit /= 10.0;
        }
        unit
    }
    /// The width and height are those of the plot, and are zero where the plot
    /// is not yet known.
    pub fn for_chart(chart: &Chart, width: f64, height: f64, horizontal: bool) -> Self {
        let length = if horizontal { width } else { height };
        let automatic = Self::automatic_for_chart(chart, length, horizontal);
        automatic.with_stated_range(chart.value_range, parts(chart, length, horizontal))
    }
    /// The scale of the horizontal axis of a scatter chart, whose steps are no finer
    /// than the least one.
    pub fn of_places(chart: &Chart, width: f64, least_step: f64) -> Self {
        let places = chart.series.iter().flat_map(|series| &series.places);
        let (bottom, top) = scattered_ends(range_of(places));
        // The exports admit 33 to 35 points for a label of 9 points, and 58 to 65 for one
        // of 14, before the ends are moved outward.
        let room = (34.6 + 5.4 * (chart.label_size - 9.0)).max(3.8 * chart.label_size);
        let parts = (width / room).clamp(1.0, 10.0);
        let coarse = |span: f64| parts.min(span / least_step);
        let automatic = padded_scale(bottom, top, coarse(top - bottom));
        let range = chart.place_range;
        let span =
            range.maximum.unwrap_or(automatic.maximum) - range.minimum.unwrap_or(automatic.minimum);
        automatic.with_stated_range(range, coarse(span))
    }
    /// A stated bound replaces the automatic one, and the step follows from the
    /// resulting range by the automatic rule. An unstated bound keeps its
    /// automatic value, moved outward to a whole number of steps; if the stated
    /// bound lies beyond that value, the automatic span is kept instead.
    fn with_stated_range(self, range: Range, parts: f64) -> Self {
        if !range.is_stated() || self.validate().is_err() {
            return self;
        }
        let (stated_minimum, stated_maximum) = (range.minimum, range.maximum);
        let span = self.maximum - self.minimum;
        let minimum = stated_minimum.unwrap_or_else(|| {
            let maximum = stated_maximum.unwrap_or(self.maximum);
            if self.minimum < maximum {
                self.minimum
            } else {
                maximum - span
            }
        });
        let maximum = stated_maximum.unwrap_or(if self.maximum > minimum {
            self.maximum
        } else {
            minimum + span
        });
        let step = range
            .step
            .unwrap_or_else(|| step_at_least((maximum - minimum) / parts));
        Self {
            minimum: if stated_minimum.is_some() {
                minimum
            } else {
                (minimum / step + 1e-9).floor() * step
            },
            maximum: if stated_maximum.is_some() {
                maximum
            } else {
                minimum + ((maximum - minimum) / step - 1e-9).ceil() * step
            },
            step,
            clips: stated_minimum.is_some() || stated_maximum.is_some(),
        }
    }
    fn automatic_for_chart(chart: &Chart, length: f64, horizontal: bool) -> Self {
        let stacked = chart.kind.contains("stacked");
        let percent = chart.kind.contains("percent_stacked");
        let (lowest, highest) = plotted_range(chart, stacked);
        let (minimum, maximum) = (lowest.min(0.0), highest.max(0.0));
        if !minimum.is_finite() || !maximum.is_finite() {
            return Self::automatic(minimum, maximum, 0.0);
        }
        if percent && chart.is_line() {
            // Lines take the range of their shares, in steps that follow the height.
            let step = step_at_least((maximum - minimum) / parts(chart, length, horizontal));
            let outward = |bound: f64| (bound.abs() / step - 1e-9).ceil() * step * bound.signum();
            return Self::automatic(outward(minimum), outward(maximum).max(step), step);
        }
        if percent {
            let minimum = if minimum < 0.0 { -100.0 } else { 0.0 };
            let maximum = if maximum > 0.0 || minimum == 0.0 {
                100.0
            } else {
                0.0
            };
            // Shares are not padded, and a little narrower steps are taken for them.
            let step = if horizontal {
                step_at_least((maximum - minimum) / 1.05 / parts(chart, length, true)).min(50.0)
            } else {
                vertical_share_step(chart, maximum - minimum, measured_length(chart, length))
            };
            return Self::automatic(minimum, maximum, step);
        }
        let (bottom, top) = if super::radar(chart) {
            // The data reach the outermost ring, since nothing is padded.
            let (bottom, top) = padded_ends(lowest, highest);
            (
                if lowest < 0.0 { lowest } else { bottom },
                if highest > 0.0 { highest } else { top },
            )
        } else if chart.is_scatter() {
            scattered_ends((lowest, highest))
        } else {
            padded_ends(lowest, highest)
        };
        padded_scale(bottom, top, parts(chart, length, horizontal))
    }
    pub fn validate(self) -> Result<Self, super::LayoutError> {
        if !self.minimum.is_finite()
            || !self.maximum.is_finite()
            || !self.step.is_finite()
            || self.step <= 0.0
            || self.maximum <= self.minimum
            || !(self.maximum - self.minimum).is_finite()
        {
            return Err(super::LayoutError::InvalidGeometry(
                "chart scale must be finite and increasing",
            ));
        }
        if (self.maximum - self.minimum) / self.step > crate::charts::MAXIMUM_VALUE_INTERVALS + 1e-9
        {
            return Err(super::LayoutError::InvalidGeometry(
                "the step of a chart axis divides its range into more than 100 intervals",
            ));
        }
        Ok(self)
    }
}
/// The length of an axis as the step rules see it, which were measured for
/// labels of 10 points. A larger label sees a proportionally shorter axis. A
/// smaller label sees an axis longer by 10.4 points for each point of size, as
/// the steps of Word and PowerPoint charts with labels of 9 points show.
fn measured_length(chart: &Chart, length: f64) -> f64 {
    if length <= 0.0 {
        return length;
    }
    let scale = chart.label_scale();
    if scale < 1.0 {
        length + 10.4 * (crate::charts::MEASURED_LABEL_SIZE - chart.label_size)
    } else {
        length / scale
    }
}
/// The least and greatest of the values that an automatic axis must show: every
/// value of a plain chart, and every running total of a stacked one, as Word's
/// chart-axis-floor probe shows for series stacked on a first series far from
/// zero.
fn plotted_range(chart: &Chart, stacked: bool) -> (f64, f64) {
    if chart.is_mixed() {
        let ranges = chart.kinds().into_iter();
        return ranges
            .map(|part| plotted_range(&part, part.kind.contains("stacked")))
            .reduce(|first, second| (first.0.min(second.0), first.1.max(second.1)))
            .unwrap_or_default();
    }
    let mut lowest = f64::INFINITY;
    let mut highest = f64::NEG_INFINITY;
    let mut include = |value: f64| {
        lowest = lowest.min(value);
        highest = highest.max(value);
    };
    if stacked && chart.is_line() {
        for (index, series) in chart.series.iter().enumerate() {
            for category in 0..series.values.len() {
                include(super::line_level(chart, index, category));
            }
        }
    } else if stacked {
        for index in 0..chart.categories.len() {
            let mut negative = 0.0;
            let mut positive = 0.0;
            for series in &chart.series {
                let value = super::series_value(series, index);
                if value < 0.0 {
                    negative += value;
                    include(negative);
                } else {
                    positive += value;
                    include(positive);
                }
            }
        }
    } else {
        for value in chart.series.iter().flat_map(|series| &series.values) {
            include(*value);
        }
    }
    if lowest > highest {
        (0.0, 0.0)
    } else {
        (lowest, highest)
    }
}
fn range_of<'value>(values: impl Iterator<Item = &'value f64>) -> (f64, f64) {
    let (lowest, highest) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |range, value| {
        (range.0.min(*value), range.1.max(*value))
    });
    if lowest > highest {
        (0.0, 0.0)
    } else {
        (lowest, highest)
    }
}
/// The ends of an axis of a scatter chart, which has a twentieth of the range on both
/// sides where it leaves out zero, since nothing stands on the axis.
fn scattered_ends((lowest, highest): (f64, f64)) -> (f64, f64) {
    let (bottom, top) = padded_ends(lowest, highest);
    let margin = (highest - lowest) / 20.0;
    if lowest > 0.0 && bottom > 0.0 {
        (lowest - margin, top)
    } else if highest < 0.0 && top < 0.0 {
        (bottom, highest + margin)
    } else {
        (bottom, top)
    }
}
/// The ends of the axis before they are moved outward to the step. Office
/// includes zero and pads each nonzero end of the data by a twentieth of the
/// range so extended. If the values have one sign, differ, and span no more than
/// a sixth of the magnitude of the one farthest from zero, Office instead pads
/// the end nearer zero by half their span and the other end by a twentieth of
/// it, as Word's chart-axis-floor probe shows.
fn padded_ends(lowest: f64, highest: f64) -> (f64, f64) {
    let span = highest - lowest;
    let farthest = highest.abs().max(lowest.abs());
    let close_together =
        span > 0.0 && lowest * highest > 0.0 && span * 6.0 <= farthest * (1.0 + 1e-9);
    if close_together && lowest > 0.0 {
        return (lowest - span / 2.0, highest + span / 20.0);
    }
    if close_together {
        return (lowest - span / 20.0, highest + span / 2.0);
    }
    let margin = (highest.max(0.0) - lowest.min(0.0)) / 20.0;
    (
        if lowest < 0.0 { lowest - margin } else { 0.0 },
        if highest > 0.0 { highest + margin } else { 0.0 },
    )
}
/// Office takes the finest step of one, two or five times a power of ten that
/// divides the padded span into no more parts than the length of the axis
/// allows, and moves each end outward to a whole number of steps.
fn padded_scale(bottom: f64, top: f64, parts: f64) -> Scale {
    if top - bottom <= 0.0 {
        return Scale::automatic(0.0, 1.0, 0.2);
    }
    let step = step_at_least((top - bottom) / parts);
    Scale::automatic(
        (bottom / step + 1e-9).floor() * step,
        (top / step - 1e-9).ceil() * step,
        step,
    )
}
/// The number of parts into which an axis of a length is divided at most. That of a
/// vertical axis lies midway in the range that Word's chart-value-axis probe admits.
/// A horizontal axis has a part for each 4 em of its labels, as Word's
/// chart-axis-floor and chart-horizontal-axis probes show.
fn parts(chart: &Chart, length: f64, horizontal: bool) -> f64 {
    let parts = if length <= 0.0 {
        10.0
    } else if super::radar(chart) {
        // As many as lines of labels with two points between them fit the radius.
        length / (chart.label_size + 2.0)
    } else if horizontal {
        length / (4.0 * chart.label_size)
    } else {
        (measured_length(chart, length) - 16.0) * 0.085
    };
    parts.clamp(1.0, 10.0)
}
/// A default chart keeps its percentage step at every height; larger labels take the
/// finest step that separates them.
fn vertical_share_step(chart: &Chart, span: f64, length: f64) -> f64 {
    let step = if span > 100.0 { 20.0 } else { 10.0 };
    let enlarged = chart.label_size > crate::charts::MEASURED_LABEL_SIZE && length > 0.0;
    [step, 20.0, 50.0]
        .into_iter()
        .find(|candidate| *candidate >= step && (!enlarged || length * candidate / span >= 12.5))
        .unwrap_or(100.0)
}
fn step_at_least(rough: f64) -> f64 {
    let power = 10.0_f64.powf(rough.log10().floor());
    let normalized = rough / power;
    let selected = [1.0, 2.0, 5.0]
        .into_iter()
        .find(|candidate| normalized <= candidate * (1.0 + 1e-9))
        .unwrap_or(10.0);
    selected * power
}
pub(super) fn axis_label(value: f64, step: f64, percent: bool) -> String {
    let magnitude = value.abs();
    let step_exponent = step.log10().floor();
    let scientific = magnitude >= 1_000_000.0 || (magnitude > 0.0 && magnitude < 0.0001);
    let precision = if scientific {
        (magnitude.log10().floor() - step_exponent).clamp(0.0, 15.0) as usize
    } else {
        (-step_exponent).clamp(0.0, 15.0) as usize
    };
    let formatted = if scientific {
        format!("{value:.precision$e}")
    } else {
        format!("{value:.precision$}")
    };
    let (mantissa, exponent) = formatted.split_once('e').unwrap_or((&formatted, ""));
    let mut label = if mantissa.contains('.') {
        mantissa
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    } else {
        mantissa.to_owned()
    };
    if label == "-0" {
        label = "0".into();
    }
    if !exponent.is_empty() {
        label.push('e');
        label.push_str(&exponent.parse::<i32>().unwrap().to_string());
    }
    if percent {
        label.push('%');
    }
    label
}

#[cfg(test)]
mod tests {
    use super::axis_label;

    #[test]
    fn axis_precision_removes_arithmetic_noise_without_rounding_away_ticks() {
        for (value, step, expected) in [
            (0.6000000000000001, 0.2, "0.6"),
            (-0.6000000000000001, 0.2, "-0.6"),
            (-0.0, 0.2, "0"),
            (0.00012, 0.00002, "0.00012"),
            (0.00000012, 0.00000002, "1.2e-7"),
            (1_200_000.0, 200_000.0, "1.2e6"),
            (1.2e100, 2.0e99, "1.2e100"),
            (1.2e-100, 2.0e-101, "1.2e-100"),
        ] {
            assert_eq!(axis_label(value, step, false), expected);
        }
        assert_eq!(axis_label(-40.00000000000001, 20.0, true), "-40%");
    }
}
