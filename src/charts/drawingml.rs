//! Office chart XML, independent of the containing document or presentation.
mod formatting;
mod series;
use super::{Chart, Error, STOCK_FALL, STOCK_LINE, STOCK_RISE};
use crate::xml::{HEADER, escape};
use formatting::{chart_title, data_labels, label_text, shape_properties};

pub(crate) const CONTENT_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.drawingml.chart+xml";
pub(crate) const GRAPHIC_DATA_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";

pub(crate) struct Options {
    pub part_number: usize,
    pub font: String,
    pub text_color: String,
    pub axis_label_color: String,
}
impl Options {
    fn category_axis(&self) -> usize {
        100000 + self.part_number.max(1) * 10 + 1
    }
    fn value_axis(&self) -> usize {
        self.category_axis() + 1
    }
    fn axes(&self, is_secondary: bool) -> [usize; 2] {
        let first = self.category_axis() + 2 * usize::from(is_secondary);
        [first, first + 1]
    }
}
pub(crate) fn write(chart: &Chart, options: &Options) -> Result<String, Error> {
    let mut output = format!(
        r#"{HEADER}<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:date1904 val="0"/><c:lang val="en-US"/><c:roundedCorners val="0"/><c:chart>{}<c:plotArea><c:layout/>"#,
        chart_title(chart, options)?
    );
    match chart.kind.as_str() {
        "pie" | "doughnut" => output.push_str(&write_pie(chart)?),
        "pie_of_pie" | "bar_of_pie" => output.push_str(&write_divided_pie(chart)?),
        "scatter" => output.push_str(&write_scatter(chart, options)?),
        "bubble" => output.push_str(&write_bubbles(chart, options)?),
        "stock" => output.push_str(&write_stock(chart, options)?),
        "radar" | "filled_radar" => output.push_str(&write_radar(chart, options)?),
        _ => output.push_str(&write_cartesian(chart, options)?),
    }
    if let Some(properties) = &chart.plot_area {
        output.push_str(&shape_properties(properties)?);
    } else {
        // Word would fill it with white, whatever lies behind it.
        output.push_str("<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>");
    }
    output.push_str("</c:plotArea>");
    if chart.legend.enabled {
        output.push_str(&format!(
            r#"<c:legend><c:legendPos val="{}"/><c:layout/><c:overlay val="0"/>{}</c:legend>"#,
            escape(&chart.legend.position)?,
            label_text(chart, "")?
        ));
    }
    output.push_str(r#"<c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/><c:showDLblsOverMax val="0"/></c:chart>"#);
    output.push_str(&shape_properties(&chart.chart_area)?);
    output.push_str(&format!(
        r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{}"><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:latin typeface="{}"/></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#,
        crate::xml::drawing_font_size(super::DEFAULT_LABEL_SIZE),
        escape(&options.text_color)?,
        escape(&options.font)?
    ));
    output.push_str(r#"<c:externalData r:id="rId1"><c:autoUpdate val="0"/></c:externalData><c:printSettings><c:headerFooter/><c:pageMargins b="0.75" l="0.7" r="0.7" t="0.75" header="0.3" footer="0.3"/><c:pageSetup/></c:printSettings></c:chartSpace>"#);
    Ok(output)
}
fn write_cartesian(chart: &Chart, options: &Options) -> Result<String, Error> {
    let mut output = String::new();
    for is_secondary in [false, true] {
        let axes = options.axes(is_secondary);
        for part in chart.of_axis(is_secondary).kinds() {
            output.push_str(&write_marks(&part, axes)?);
        }
        // An empty chart has its marks as well.
        if chart.series.is_empty() && !is_secondary {
            output.push_str(&write_marks(chart, axes)?);
        }
    }
    output.push_str(&formatting::axes(chart, options)?);
    if chart.series.iter().any(|series| series.is_secondary) {
        output.push_str(&formatting::secondary_axes(chart, options)?);
    }
    Ok(output)
}
fn write_marks(chart: &Chart, [category_axis, value_axis]: [usize; 2]) -> Result<String, Error> {
    let (tag, series_kind, grouping) = match chart.kind.as_str() {
        "line" => ("lineChart", series::Kind::Line, "standard"),
        "stacked_line" => ("lineChart", series::Kind::Line, "stacked"),
        "percent_stacked_line" => ("lineChart", series::Kind::Line, "percentStacked"),
        "area" => ("areaChart", series::Kind::Area, "standard"),
        "stacked_area" => ("areaChart", series::Kind::Area, "stacked"),
        "percent_stacked_area" => ("areaChart", series::Kind::Area, "percentStacked"),
        "stacked_bar" | "stacked_column" => ("barChart", series::Kind::Bar, "stacked"),
        "percent_stacked_bar" | "percent_stacked_column" => {
            ("barChart", series::Kind::Bar, "percentStacked")
        }
        _ => ("barChart", series::Kind::Bar, "clustered"),
    };
    let mut output = format!("<c:{tag}>");
    if series_kind == series::Kind::Bar {
        let direction = if matches!(
            chart.kind.as_str(),
            "bar" | "stacked_bar" | "percent_stacked_bar"
        ) {
            "bar"
        } else {
            "col"
        };
        output.push_str(&format!(r#"<c:barDir val="{direction}"/>"#));
    }
    output.push_str(&format!(
        r#"<c:grouping val="{grouping}"/><c:varyColors val="0"/>"#
    ));
    for (index, series) in chart.series.iter().enumerate() {
        output.push_str(&series::write(index, series, chart, series_kind)?);
    }
    output.push_str(&data_labels(chart)?);
    if series_kind == series::Kind::Bar {
        // ST_GapAmount runs from 0 to 500 and ST_Overlap from -100 to 100. Office
        // may discard a chart part that violates its schema.
        if let Some(gap) = chart.gap_width {
            output.push_str(&format!(r#"<c:gapWidth val="{}"/>"#, gap.clamp(0, 500)));
        }
        if let Some(overlap) = chart
            .overlap
            .or_else(|| (grouping != "clustered").then_some(100))
        {
            output.push_str(&format!(
                r#"<c:overlap val="{}"/>"#,
                overlap.clamp(-100, 100)
            ));
        }
    }
    if series_kind == series::Kind::Line {
        output.push_str(r#"<c:smooth val="0"/>"#);
    }
    output.push_str(&format!(
        r#"<c:axId val="{category_axis}"/><c:axId val="{value_axis}"/></c:{tag}>"#
    ));
    Ok(output)
}
fn write_scatter(chart: &Chart, options: &Options) -> Result<String, Error> {
    let mut output = String::from(
        r#"<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>"#,
    );
    for (index, series) in chart.series.iter().enumerate() {
        output.push_str(&series::write(index, series, chart, series::Kind::Scatter)?);
    }
    output.push_str(&data_labels(chart)?);
    output.push_str(&format!(
        r#"<c:axId val="{}"/><c:axId val="{}"/></c:scatterChart>"#,
        options.category_axis(),
        options.value_axis()
    ));
    output.push_str(&formatting::axes(chart, options)?);
    Ok(output)
}
fn write_bubbles(chart: &Chart, options: &Options) -> Result<String, Error> {
    let mut output = String::from(r#"<c:bubbleChart><c:varyColors val="0"/>"#);
    for (index, series) in chart.series.iter().enumerate() {
        output.push_str(&series::write(index, series, chart, series::Kind::Bubble)?);
    }
    output.push_str(&data_labels(chart)?);
    output.push_str(&format!(
        r#"<c:bubbleScale val="100"/><c:showNegBubbles val="0"/><c:axId val="{}"/><c:axId val="{}"/></c:bubbleChart>"#,
        options.category_axis(),
        options.value_axis()
    ));
    output.push_str(&formatting::axes(chart, options)?);
    Ok(output)
}
/// The prices of each day, which a line joins from the highest to the lowest, and a bar from
/// the first to the last where the first is stated.
fn write_stock(chart: &Chart, options: &Options) -> Result<String, Error> {
    let mut output = String::from("<c:stockChart>");
    for (index, series) in chart.series.iter().enumerate() {
        output.push_str(&series::write(index, series, chart, series::Kind::Stock)?);
    }
    output.push_str(&data_labels(chart)?);
    let line = format!(
        r#"<a:ln w="9525"><a:solidFill><a:srgbClr val="{STOCK_LINE}"/></a:solidFill></a:ln>"#
    );
    output.push_str(&format!(
        "<c:hiLowLines><c:spPr>{line}</c:spPr></c:hiLowLines>"
    ));
    if chart.series.len() == 4 {
        let gap = chart.gap_width.unwrap_or(150).clamp(0, 500);
        output.push_str(&format!(r#"<c:upDownBars><c:gapWidth val="{gap}"/>"#));
        for (name, color) in [("upBars", STOCK_RISE), ("downBars", STOCK_FALL)] {
            output.push_str(&format!(
                r#"<c:{name}><c:spPr><a:solidFill><a:srgbClr val="{color}"/></a:solidFill>{line}</c:spPr></c:{name}>"#
            ));
        }
        output.push_str("</c:upDownBars>");
    }
    output.push_str(&format!(
        r#"<c:axId val="{}"/><c:axId val="{}"/></c:stockChart>"#,
        options.category_axis(),
        options.value_axis()
    ));
    output.push_str(&formatting::axes(chart, options)?);
    Ok(output)
}
fn write_radar(chart: &Chart, options: &Options) -> Result<String, Error> {
    let (style, kind) = if chart.kind == "filled_radar" {
        ("filled", series::Kind::FilledRadar)
    } else {
        ("marker", series::Kind::Radar)
    };
    let mut output =
        format!(r#"<c:radarChart><c:radarStyle val="{style}"/><c:varyColors val="0"/>"#);
    for (index, series) in chart.series.iter().enumerate() {
        output.push_str(&series::write(index, series, chart, kind)?);
    }
    output.push_str(&data_labels(chart)?);
    output.push_str(&format!(
        r#"<c:axId val="{}"/><c:axId val="{}"/></c:radarChart>"#,
        options.category_axis(),
        options.value_axis()
    ));
    output.push_str(&formatting::axes(chart, options)?);
    Ok(output)
}
/// A pie whose last parts stand in a second plot beside it.
fn write_divided_pie(chart: &Chart) -> Result<String, Error> {
    let fallback = super::Series {
        name: "Series 1".into(),
        ..Default::default()
    };
    let series = chart.series.first().unwrap_or(&fallback);
    let kind = if chart.kind == "bar_of_pie" {
        "bar"
    } else {
        "pie"
    };
    let gap = chart.gap_width.unwrap_or(100).clamp(0, 500);
    let split = chart
        .split
        .map(|count| format!(r#"<c:splitType val="pos"/><c:splitPos val="{count}"/>"#));
    Ok(format!(
        r#"<c:ofPieChart><c:ofPieType val="{kind}"/><c:varyColors val="1"/>{}{}<c:gapWidth val="{gap}"/>{}<c:secondPieSize val="75"/><c:serLines><c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:ln></c:spPr></c:serLines></c:ofPieChart>"#,
        series::write(0, series, chart, series::Kind::Pie)?,
        data_labels(chart)?,
        split.unwrap_or_default(),
        super::RULE_COLOR
    ))
}
fn write_pie(chart: &Chart) -> Result<String, Error> {
    let tag = if chart.kind == "doughnut" {
        "doughnutChart"
    } else {
        "pieChart"
    };
    let fallback = super::Series {
        name: "Series 1".into(),
        ..Default::default()
    };
    let series = chart.series.first().unwrap_or(&fallback);
    let mut output = format!(
        r#"<c:{tag}><c:varyColors val="1"/>{}{}"#,
        series::write(0, series, chart, series::Kind::Pie)?,
        data_labels(chart)?
    );
    if chart.kind == "doughnut" {
        output.push_str(r#"<c:holeSize val="50"/>"#);
    }
    output.push_str(&format!("</c:{tag}>"));
    Ok(output)
}
