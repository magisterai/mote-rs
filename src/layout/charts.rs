//! Native chart operations share text measurement and both page painters.
mod axes;
mod bars;
mod category_labels;
mod clipping;
mod curves;
mod geometry;
mod legend;
mod line_labels;
mod mixed;
mod paths;
mod pie;
mod radar;
mod radial_labels;
mod scale;
mod scatter;
mod text;
use super::{
    HighlightRectangle, LayoutError, LayoutStyleResolver, PageOperation, Rule, RuleRole, TextPage,
};
use crate::{
    charts::{Chart, Series},
    measurement::TextMeasurer,
    model::Element,
};
use geometry::Rectangle;
use text::ChartMeasurement;

#[derive(Clone)]
pub(super) struct ChartBlock {
    content: PlannedChart,
    name: String,
    pub width: f64,
    pub height: f64,
    pub before: f64,
    pub after: f64,
    pub anchors: Vec<String>,
}
impl ChartBlock {
    pub fn prepare(
        element: &Element,
        column_width: f64,
        styles: &LayoutStyleResolver<'_>,
        measurer: &mut TextMeasurer<'_>,
    ) -> Result<Self, LayoutError> {
        let chart = Chart::from_element(element)
            .map_err(|error| LayoutError::Unsupported(error.to_string()))?;
        let mut width = chart.width as f64 / 12700.0;
        let mut height = chart.height as f64 / 12700.0;
        if width > column_width && width > 0.0 {
            height *= column_width / width;
            width = column_width;
        }
        if width <= 0.0 || height <= 0.0 {
            return Ok(Self {
                content: PlannedChart::default(),
                name: String::new(),
                width: 0.0,
                height: 0.0,
                before: 0.0,
                after: 0.0,
                anchors: Vec::new(),
            });
        }
        let content = plan_chart(
            chart,
            [0.0, 0.0, round_coordinate(width), round_coordinate(height)],
            "Aptos",
            crate::charts::WORD_TEXT_COLOR,
            "FFFFFF",
            false,
            measurer,
        )?;
        let paragraph = styles.plain_paragraph();
        Ok(Self {
            content,
            name: crate::properties::text(&element.attributes, "name"),
            width,
            height,
            before: paragraph.spacing_before,
            after: paragraph.spacing_after,
            anchors: Vec::new(),
        })
    }
    pub fn place(&self, page: &mut TextPage, left: f64, top: f64) {
        page.place_anchors(&self.anchors, [left, top]);
        page.append_content_at(
            self.content.page.clone(),
            [round_coordinate(left), round_coordinate(top)],
        );
    }
    /// The warnings for labels that did not fit, naming the chart by its name,
    /// where it has one, and by the page on which it is placed.
    pub fn label_warnings(&self, page_number: usize) -> Vec<String> {
        let chart = if self.name.is_empty() {
            "a chart".to_owned()
        } else {
            format!("chart {:?}", self.name)
        };
        self.content
            .label_warnings(&format!("{chart} on page {page_number}"))
    }
}
pub(crate) fn plan_slide(
    document: &crate::model::Document,
    container: &Element,
    element: &Element,
    theme: &crate::presentation::Theme,
    measurer: &mut TextMeasurer<'_>,
) -> Result<PlannedChart, LayoutError> {
    let mut chart = Chart::from_element(element)
        .map_err(|error| LayoutError::Unsupported(error.to_string()))?;
    theme.apply_chart_palette(&mut chart);
    let bounds = crate::presentation::box_bounds(&container.attributes)
        .map_err(LayoutError::Unsupported)?
        .map(|value| value as f64 / 12700.0);
    if bounds[2] <= 0.0 || bounds[3] <= 0.0 {
        return Ok(PlannedChart::default());
    }
    let font = presentation_font(document, theme);
    plan_chart(
        chart,
        bounds,
        font,
        &theme.colors[0],
        &theme.colors[1],
        true,
        measurer,
    )
}
pub(crate) fn presentation_font<'theme>(
    document: &crate::model::Document,
    theme: &'theme crate::presentation::Theme,
) -> &'theme str {
    if document.fonts.contains_key("Aptos") {
        "Aptos"
    } else {
        &theme.body
    }
}

fn plan_chart(
    mut chart: Chart,
    bounds: [f64; 4],
    font: &str,
    text_color: &str,
    background: &str,
    slide: bool,
    measurer: &mut TextMeasurer<'_>,
) -> Result<PlannedChart, LayoutError> {
    if !matches!(
        chart.kind.as_str(),
        "column"
            | "bar"
            | "stacked_column"
            | "stacked_bar"
            | "percent_stacked_column"
            | "percent_stacked_bar"
            | "line"
            | "stacked_line"
            | "percent_stacked_line"
            | "area"
            | "stacked_area"
            | "percent_stacked_area"
            | "pie"
            | "doughnut"
            | "radar"
            | "scatter"
    ) {
        return Err(LayoutError::Unsupported(format!(
            "native {} charts are not yet supported",
            chart.kind
        )));
    }
    // Word and PowerPoint show the categories of the longest series alone.
    let longest = chart.series.iter().map(|series| series.values.len()).max();
    chart.categories.truncate(longest.unwrap_or_default());
    let chart = &chart;
    let mut planner = ChartPlanner {
        measurement: ChartMeasurement::new(font, text_color, measurer),
        leader_color: text_color.into(),
        axis_label_color: crate::charts::axis_label_color(text_color),
        background: background.into(),
        slide,
        page: TextPage::default(),
        reduced_labels: Default::default(),
        shortened_categories: false,
    };
    let layout = planner.measurement.measure_layout(
        chart,
        Rectangle::new(bounds[0], bounds[1], bounds[2], bounds[3]),
    )?;
    planner.area(
        layout.chart,
        &chart.chart_area.fill,
        &chart.chart_area.border,
    );
    if let Some(area) = &chart.plot_area {
        planner.area(layout.plot, &area.fill, &area.border);
    }
    match chart.kind.as_str() {
        _ if chart.is_mixed() => planner.mixed_chart(chart, &layout)?,
        "scatter" => planner.scatter_chart(chart, &layout)?,
        "radar" => planner.radar_chart(chart, &layout)?,
        _ if chart.is_line() => planner.line_chart(chart, &layout)?,
        "pie" | "doughnut" => planner.pie_chart(chart, &layout)?,
        "area" | "stacked_area" | "percent_stacked_area" => planner.area_chart(chart, &layout)?,
        _ => planner.bars(chart, &layout)?,
    }
    planner.title(
        layout.title,
        &chart.title,
        &chart.title_style,
        chart.title_size(),
        0.0,
    )?;
    planner.legend(chart, &layout)?;
    let original_lines = std::mem::take(&mut planner.page.lines);
    for operation in &mut planner.page.operations {
        if let PageOperation::Text(index) = operation {
            planner.page.lines.push(original_lines[*index].clone());
            *index = planner.page.lines.len() - 1;
        }
    }
    Ok(PlannedChart {
        page: planner.page,
        reduced_labels: planner.reduced_labels,
        shortened_categories: planner.shortened_categories,
    })
}
#[derive(Default, Clone)]
pub(crate) struct PlannedChart {
    pub page: TextPage,
    reduced_labels: std::collections::BTreeSet<text::LabelKind>,
    /// Whether labels of categories are cut short or left out.
    shortened_categories: bool,
}
impl PlannedChart {
    /// The warnings for labels that did not fit, naming the chart as described.
    pub fn label_warnings(&self, described: &str) -> Vec<String> {
        let shortened = self.shortened_categories.then(|| {
            format!(
                "category labels of {described} are cut short or left out to fit; shorten them, enlarge the chart or reduce text.size"
            )
        });
        text::reduced_labels_warning(&self.reduced_labels, described)
            .into_iter()
            .chain(shortened)
            .collect()
    }
}
struct ChartPlanner<'planner, 'assets> {
    measurement: ChartMeasurement<'planner, 'assets>,
    leader_color: String,
    axis_label_color: String,
    background: String,
    /// PowerPoint sets the text of a chart at other heights than Word does.
    slide: bool,
    page: TextPage,
    reduced_labels: std::collections::BTreeSet<text::LabelKind>,
    /// Whether labels of categories are cut short or left out.
    shortened_categories: bool,
}
impl ChartPlanner<'_, '_> {
    fn fill(&mut self, bounds: Rectangle, color: &str) {
        // Zero-valued bars retain their labels but have no painted area.
        if bounds.width == 0.0 || bounds.height == 0.0 {
            return;
        }
        self.page
            .operations
            .push(PageOperation::Rectangle(HighlightRectangle {
                x: bounds.left,
                top: bounds.top,
                width: bounds.width,
                height: bounds.height,
                color: valid_color(color).unwrap_or("2563EB").into(),
            }));
    }
    fn rule(&mut self, start: [f64; 2], end: [f64; 2], width: f64, color: &str, role: RuleRole) {
        self.page.operations.push(PageOperation::Rule(Rule {
            role,
            start,
            end,
            width,
            color: color.into(),
        }));
    }
    fn area(&mut self, bounds: Rectangle, fill: &str, border: &crate::charts::appearance::Border) {
        if let Some(fill) = valid_color(fill) {
            self.fill(bounds, fill);
        }
        if border.enabled {
            self.page.operations.push(PageOperation::OutlineRectangle {
                bounds: bounds.bounds(),
                width: if border.width > 0 {
                    border.width as f64 / 12700.0
                } else {
                    1.0
                },
                color: valid_color(&border.color).unwrap_or("D1D5DB").into(),
            });
        }
    }
}
fn valid_color(color: &str) -> Option<&str> {
    (color.len() == 6 && color.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(color)
}
fn circular(chart: &Chart) -> bool {
    matches!(chart.kind.as_str(), "pie" | "doughnut")
}
fn radar(chart: &Chart) -> bool {
    chart.kind == "radar"
}
fn horizontal(chart: &Chart) -> bool {
    matches!(
        chart.kind.as_str(),
        "bar" | "stacked_bar" | "percent_stacked_bar"
    )
}
fn series_value(series: &Series, index: usize) -> f64 {
    series.values.get(index).copied().unwrap_or_default()
}
fn category_total(chart: &Chart, index: usize) -> f64 {
    chart
        .series
        .iter()
        .map(|series| series_value(series, index).abs())
        .sum()
}

// Normalize by total magnitude while preserving signs. Scaling handles a finite
// category whose summed magnitudes exceed the floating-point range.
fn percentage(chart: &Chart, index: usize, value: f64) -> f64 {
    let total = category_total(chart, index);
    if total == 0.0 {
        return 0.0;
    }
    if total.is_finite() {
        return value / total * 100.0;
    }
    let largest = chart
        .series
        .iter()
        .map(|series| series_value(series, index).abs())
        .fold(0.0, f64::max);
    let scaled_total: f64 = chart
        .series
        .iter()
        .map(|series| series_value(series, index).abs() / largest)
        .sum();
    (value / largest) / scaled_total * 100.0
}

/// The level of a point of a line, to which the lines beneath it add their values
/// where the lines are stacked, whatever the signs.
fn line_level(chart: &Chart, series: usize, index: usize) -> f64 {
    let value = |series: &Series| {
        let value = series_value(series, index);
        if chart.kind.contains("percent_stacked") {
            percentage(chart, index, value)
        } else {
            value
        }
    };
    let first = if chart.kind.contains("stacked") {
        0
    } else {
        series
    };
    chart.series[first..=series].iter().map(value).sum()
}

fn round_coordinate(points: f64) -> f64 {
    (points * 12700.0).round() / 12700.0
}
