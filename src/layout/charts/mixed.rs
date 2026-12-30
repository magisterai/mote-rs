//! Charts that draw some series as lines or measure them by a second value axis,
//! which stands to the right of the plot.
use super::{
    Chart, ChartPlanner, LayoutError,
    geometry::{ChartLayout, Rectangle},
    scale::{Scale, axis_label},
    text::LabelKind,
};

impl ChartPlanner<'_, '_> {
    pub(super) fn mixed_chart(
        &mut self,
        chart: &Chart,
        layout: &ChartLayout,
    ) -> Result<(), LayoutError> {
        let plot = layout.plot;
        let mut foreground = Vec::new();
        for is_secondary in [false, true] {
            let measured = chart.of_axis(is_secondary);
            if measured.series.is_empty() {
                continue;
            }
            let scale = Scale::for_chart(&measured, plot.width, plot.height, false).validate()?;
            if is_secondary {
                if chart.secondary_visible {
                    self.secondary_labels(&measured, plot, scale)?;
                    self.side_title(chart, layout, true)?;
                }
            } else {
                foreground = self.axes(&measured, layout, scale, false)?;
            }
            for part in measured.kinds() {
                if part.is_line() {
                    self.line_marks(&part, plot, scale)?;
                } else if part.kind.contains("area") {
                    self.area_marks(&part, plot, scale);
                } else if !part.categories.is_empty() {
                    self.bar_marks(&part, plot, scale, false)?;
                }
            }
        }
        self.page.operations.extend(foreground);
        Ok(())
    }

    fn secondary_labels(
        &mut self,
        chart: &Chart,
        plot: Rectangle,
        scale: Scale,
    ) -> Result<(), LayoutError> {
        let label_scale = chart.label_scale();
        let percent = chart.kind.contains("percent_stacked");
        for value in super::axes::ticks(scale) {
            let label = axis_label(value, scale.label_unit(), percent);
            let bounds = Rectangle::new(
                plot.left + plot.width + 9.0 * label_scale + chart.small_label_shift(1.9),
                plot.top + plot.height * (1.0 - scale.ratio(value)) - 8.0 * label_scale,
                self.measurement.text_width(&label, chart.label_size)? + 1.0,
                16.0 * label_scale,
            );
            self.axis_label(
                LabelKind::ValueAxis,
                bounds,
                &label,
                chart.label_size,
                "left",
            )?;
        }
        Ok(())
    }
}
