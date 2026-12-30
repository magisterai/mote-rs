use super::super::{Chart, Error, Series, workbook};
use crate::xml::escape;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Bar,
    Line,
    Radar,
    Scatter,
    Bubble,
    /// The prices of a stock chart, which lines and bars join.
    Stock,
    FilledRadar,
    Area,
    Pie,
}
pub(super) fn write(
    index: usize,
    series: &Series,
    chart: &Chart,
    kind: Kind,
) -> Result<String, Error> {
    let color = escape(chart.color(index))?;
    let number = series.index;
    let mut output = format!(
        r#"<c:ser><c:idx val="{number}"/><c:order val="{number}"/><c:tx><c:strRef><c:f>{}</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx>"#,
        workbook::cell_reference(workbook::value_column(chart, number), 1),
        escape(&series.name)?
    );
    match kind {
        Kind::Bar | Kind::Area | Kind::Bubble | Kind::FilledRadar => output.push_str(&format!(r#"<c:spPr><a:solidFill><a:srgbClr val="{color}"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr>"#)),
        // The points alone are shown unless a line joins them.
        Kind::Stock => output.push_str("<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>"),
        Kind::Scatter if !series.is_line() => output.push_str("<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>"),
        Kind::Line | Kind::Radar | Kind::Scatter => output.push_str(&format!(r#"<c:spPr><a:ln w="25400"><a:solidFill><a:srgbClr val="{color}"/></a:solidFill></a:ln></c:spPr>"#)),
        Kind::Pie => {},
    }
    if matches!(kind, Kind::Bar | Kind::Bubble) {
        output.push_str(r#"<c:invertIfNegative val="0"/>"#);
    }
    // The closing price alone has a mark, where no opening price has a bar for both.
    let is_marked = match kind {
        Kind::Stock => chart.series.len() == 3 && index == 2,
        Kind::Line | Kind::Radar => series.has_markers(),
        Kind::Scatter => series.has_markers() || !series.is_line(),
        _ => false,
    };
    if matches!(kind, Kind::Line | Kind::Radar | Kind::Scatter | Kind::Stock) && !is_marked {
        output.push_str(r#"<c:marker><c:symbol val="none"/></c:marker>"#);
    }
    if is_marked {
        output.push_str(&format!(r#"<c:marker><c:symbol val="circle"/><c:size val="5"/><c:spPr><a:solidFill><a:srgbClr val="{color}"/></a:solidFill><a:ln><a:solidFill><a:srgbClr val="{color}"/></a:solidFill></a:ln></c:spPr></c:marker>"#));
    }
    if kind == Kind::Pie {
        // The sector that stands for the second plot of a divided pie follows the others.
        let is_divided = matches!(chart.kind.as_str(), "pie_of_pie" | "bar_of_pie");
        let count = series.values.len();
        for index in 0..count + usize::from(is_divided) {
            let color = if index < count {
                chart.color(index).to_owned()
            } else {
                chart.others_color(count)
            };
            output.push_str(&format!(r#"<c:dPt><c:idx val="{index}"/><c:spPr><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr></c:dPt>"#, escape(&color)?));
        }
    }
    let column = workbook::value_column(chart, number);
    let smooth = u8::from(series.is_smooth());
    if matches!(kind, Kind::Scatter | Kind::Bubble) {
        let places = numbers(workbook::place_column(chart, number), &series.places);
        let values = numbers(column, &series.values);
        output.push_str(&format!(
            "<c:xVal>{places}</c:xVal><c:yVal>{values}</c:yVal>"
        ));
        if kind == Kind::Bubble {
            let sizes = numbers(column + 1, &series.sizes);
            output.push_str(&format!(
                r#"<c:bubbleSize>{sizes}</c:bubbleSize><c:bubble3D val="0"/></c:ser>"#
            ));
        } else {
            output.push_str(&format!(r#"<c:smooth val="{smooth}"/></c:ser>"#));
        }
        return Ok(output);
    }
    output.push_str(&format!(
        r#"<c:cat><c:strRef><c:f>{}</c:f><c:strCache><c:ptCount val="{}"/>"#,
        workbook::range_reference(1, chart.categories.len()),
        chart.categories.len()
    ));
    for (index, category) in chart.categories.iter().enumerate() {
        output.push_str(&format!(
            r#"<c:pt idx="{index}"><c:v>{}</c:v></c:pt>"#,
            escape(category)?
        ));
    }
    output.push_str(&format!(
        "</c:strCache></c:strRef></c:cat><c:val>{}</c:val>",
        numbers(column, &series.values)
    ));
    if matches!(kind, Kind::Line | Kind::Stock) {
        output.push_str(&format!(r#"<c:smooth val="{smooth}"/>"#));
    }
    output.push_str("</c:ser>");
    Ok(output)
}

fn numbers(column: usize, values: &[f64]) -> String {
    let mut output = format!(
        r#"<c:numRef><c:f>{}</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{}"/>"#,
        workbook::range_reference(column, values.len()),
        values.len()
    );
    for (index, value) in values.iter().enumerate() {
        output.push_str(&format!(r#"<c:pt idx="{index}"><c:v>{value}</c:v></c:pt>"#));
    }
    output.push_str("</c:numCache></c:numRef>");
    output
}
