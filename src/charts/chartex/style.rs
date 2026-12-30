//! The parts for the style and the colours of a chart.
use super::{
    super::{Chart, RULE_WIDTH},
    LINE,
};
use crate::xml::HEADER;

/// The style of a chart that states all of its own looks. The part must name every element.
pub(crate) fn style() -> String {
    const ELEMENTS: [&str; 31] = [
        "axisTitle",
        "categoryAxis",
        "chartArea",
        "dataLabel",
        "dataLabelCallout",
        "dataPoint",
        "dataPoint3D",
        "dataPointLine",
        "dataPointMarker",
        "dataPointMarkerLayout",
        "dataPointWireframe",
        "dataTable",
        "downBar",
        "dropLine",
        "errorBar",
        "floor",
        "gridlineMajor",
        "gridlineMinor",
        "hiLoLine",
        "leaderLine",
        "legend",
        "plotArea",
        "plotArea3D",
        "seriesAxis",
        "seriesLine",
        "title",
        "trendline",
        "trendlineLabel",
        "upBar",
        "valueAxis",
        "wall",
    ];
    let mut output = format!(
        r#"{HEADER}<cs:chartStyle xmlns:cs="http://schemas.microsoft.com/office/drawing/2012/chartStyle" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" id="201">"#
    );
    for name in ELEMENTS {
        if name == "dataPointMarkerLayout" {
            output.push_str(r#"<cs:dataPointMarkerLayout symbol="circle" size="5"/>"#);
            continue;
        }
        // The lines between the bars of a waterfall have the look of the series lines.
        let look = match name {
            "seriesLine" | "dataPointLine" => format!(
                r#"<cs:spPr><a:ln w="{RULE_WIDTH}"><a:solidFill><a:srgbClr val="{LINE}"/></a:solidFill></a:ln></cs:spPr>"#
            ),
            // The keys of the legend of a waterfall have the look of a point.
            "dataPoint" => {
                r#"<cs:spPr><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></cs:spPr>"#.into()
            }
            _ => String::new(),
        };
        let fill = if name == "dataPoint" {
            r#"<cs:fillRef idx="0"><cs:styleClr val="auto"/></cs:fillRef>"#
        } else {
            r#"<cs:fillRef idx="0"/>"#
        };
        output.push_str(&format!(
            r#"<cs:{name}><cs:lnRef idx="0"/>{fill}<cs:effectRef idx="0"/><cs:fontRef idx="minor"/>{look}</cs:{name}>"#
        ));
    }
    output.push_str("</cs:chartStyle>");
    output
}

/// The colours of a chart, from which the legend of a waterfall takes its own.
pub(crate) fn colors(chart: &Chart) -> String {
    let colors: String = (0..6)
        .map(|index| format!(r#"<a:srgbClr val="{}"/>"#, chart.color(index)))
        .collect();
    format!(
        r#"{HEADER}<cs:colorStyle xmlns:cs="http://schemas.microsoft.com/office/drawing/2012/chartStyle" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" meth="cycle" id="10">{colors}<cs:variation/></cs:colorStyle>"#
    )
}
