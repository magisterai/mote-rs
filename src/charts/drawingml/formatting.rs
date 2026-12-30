use super::super::{
    DEFAULT_AXIS_TITLE_SIZE, DEFAULT_LABEL_SIZE, DEFAULT_TITLE_SIZE, RULE_COLOR, RULE_WIDTH, Range,
    TitleStyle,
    appearance::{Border, DataLabels, Gridlines, ShapeProperties},
};
use super::{Chart, Error, Options};
use crate::xml::escape;

pub(super) fn axis_title(
    text: &str,
    style: &TitleStyle,
    options: &Options,
) -> Result<String, Error> {
    styled_title(text, style, DEFAULT_AXIS_TITLE_SIZE, options)
}
pub(super) fn chart_title(chart: &Chart, options: &Options) -> Result<String, Error> {
    if chart.title.is_empty() {
        return Ok(r#"<c:autoTitleDeleted val="1"/>"#.into());
    }
    styled_title(
        &chart.title,
        &chart.title_style,
        DEFAULT_TITLE_SIZE,
        options,
    )
}
// Office draws rich title text at 18 points and in its own default typeface and
// colour unless the run names them, so the run names all three.
fn styled_title(
    text: &str,
    style: &TitleStyle,
    default_size: f64,
    options: &Options,
) -> Result<String, Error> {
    if text.is_empty() {
        return Ok(String::new());
    }
    let mut attributes = format!(
        r#" sz="{}""#,
        crate::xml::drawing_font_size(style.size.unwrap_or(default_size))
    );
    for (name, value) in [("b", style.bold), ("i", style.italic)] {
        if let Some(value) = value {
            attributes.push_str(&format!(r#" {name}="{}""#, u8::from(value)));
        }
    }
    let children = format!(
        r#"<a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:latin typeface="{}"/>"#,
        escape(style.color.as_deref().unwrap_or(&options.text_color))?,
        escape(style.font.as_deref().unwrap_or(&options.font))?
    );
    let properties = format!(r#"<a:rPr lang="en-US"{attributes}>{children}</a:rPr>"#);
    Ok(format!(
        r#"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:r>{properties}<a:t>{}</a:t></a:r></a:p></c:rich></c:tx><c:layout/><c:overlay val="0"/></c:title>"#,
        escape(text)?
    ))
}
pub(super) fn shape_properties(properties: &ShapeProperties) -> Result<String, Error> {
    let fill = if properties.fill.is_empty() {
        "<a:noFill/>".into()
    } else {
        format!(
            r#"<a:solidFill><a:srgbClr val="{}"/></a:solidFill>"#,
            escape(&properties.fill)?
        )
    };
    Ok(format!(
        "<c:spPr>{fill}{}</c:spPr>",
        border_line(&properties.border)?
    ))
}
fn border_line(border: &Border) -> Result<String, Error> {
    if !border.enabled {
        return Ok("<a:ln><a:noFill/></a:ln>".into());
    }
    let width = if border.width > 0 {
        border.width
    } else {
        12700
    };
    let color = if border.color.is_empty() {
        "D1D5DB"
    } else {
        &border.color
    };
    Ok(format!(
        r#"<a:ln w="{width}"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:ln>"#,
        escape(color)?
    ))
}
// A label element states its size only when the chart departs from the default,
// which the chart space already supplies. The chart space default is left alone,
// so that no title can inherit an authored label size.
pub(super) fn label_text(chart: &Chart, color: &str) -> Result<String, Error> {
    let size = if chart.label_size == DEFAULT_LABEL_SIZE {
        String::new()
    } else {
        format!(
            r#" sz="{}""#,
            crate::xml::drawing_font_size(chart.label_size)
        )
    };
    if color.is_empty() && size.is_empty() {
        return Ok(String::new());
    }
    let properties = if color.is_empty() {
        format!("<a:defRPr{size}/>")
    } else {
        format!(
            r#"<a:defRPr{size}><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:defRPr>"#,
            escape(color)?
        )
    };
    Ok(format!(
        r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr>{properties}</a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#
    ))
}
pub(super) fn data_labels(chart: &Chart) -> Result<String, Error> {
    let labels: &DataLabels = &chart.data_labels;
    let kind = chart.kind.as_str();
    if !labels.enabled {
        return Ok(String::new());
    }
    let mut output = format!("<c:dLbls>{}", label_text(chart, "")?);
    // Office repairs these charts with an explicit label position, or with one that
    // belongs to a bar.
    let fits = match kind {
        "doughnut" | "radar" | "filled_radar" => false,
        "scatter" | "bubble" => matches!(labels.position.as_str(), "ctr" | "l" | "r" | "t" | "b"),
        _ => true,
    };
    if !labels.position.is_empty() && fits {
        output.push_str(&format!(
            r#"<c:dLblPos val="{}"/>"#,
            escape(&labels.position)?
        ));
    }
    for (name, value) in [
        ("showLegendKey", false),
        ("showVal", labels.value),
        ("showCatName", labels.category),
        ("showSerName", labels.series),
        ("showPercent", labels.percentage),
        ("showBubbleSize", false),
    ] {
        output.push_str(&format!(r#"<c:{name} val="{}"/>"#, u8::from(value)));
    }
    output.push_str("</c:dLbls>");
    Ok(output)
}
pub(super) fn axes(chart: &Chart, options: &Options) -> Result<String, Error> {
    let category = options.category_axis();
    let value = options.value_axis();
    let labels = label_text(chart, &options.axis_label_color)?;
    let category_line = rule_line(RULE_WIDTH, RULE_COLOR)?;
    let title = axis_title(&chart.category_title, &chart.category_title_style, options)?;
    let hidden = u8::from(!chart.category_visible);
    let position = chart.category_label_position();
    let (place_ends, place_step) = stated_range(chart.place_range);
    let mut output = if chart.is_scatter() {
        format!(
            r#"<c:valAx><c:axId val="{category}"/><c:scaling><c:orientation val="minMax"/>{place_ends}</c:scaling><c:delete val="{hidden}"/><c:axPos val="b"/>{}{title}<c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="low"/><c:spPr><a:noFill/>{category_line}</c:spPr>{labels}<c:crossAx val="{value}"/><c:crosses val="autoZero"/><c:crossBetween val="midCat"/>{place_step}</c:valAx>"#,
            gridlines(&chart.gridlines)?
        )
    } else {
        format!(
            r#"<c:catAx><c:axId val="{category}"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="{hidden}"/><c:axPos val="b"/>{title}<c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="{position}"/><c:spPr><a:noFill/>{category_line}</c:spPr>{labels}<c:crossAx val="{value}"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>"#
        )
    };
    // A value axis stands between two values of a scatter chart, and not between two
    // categories, and its labels keep to the edge of the plot.
    let (crossing, value_position) = if chart.is_scatter() {
        ("midCat", "low")
    } else {
        ("between", "nextTo")
    };
    // Office measures every series by the axis that remains where another is deleted.
    let is_measured_twice = chart.series.iter().any(|series| series.is_secondary);
    let (is_deleted, value_position) = match (chart.value_visible, is_measured_twice) {
        (false, true) => (false, "none"),
        (is_visible, _) => (!is_visible, value_position),
    };
    let (range, major_unit) = stated_range(chart.value_range);
    output.push_str(&format!(r#"<c:valAx><c:axId val="{value}"/><c:scaling><c:orientation val="minMax"/>{range}</c:scaling><c:delete val="{}"/><c:axPos val="l"/>{}{}<c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="{value_position}"/><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{labels}<c:crossAx val="{category}"/><c:crosses val="autoZero"/><c:crossBetween val="{crossing}"/>{major_unit}</c:valAx>"#, u8::from(is_deleted), gridlines(&chart.gridlines)?, axis_title(&chart.value_title, &chart.value_title_style, options)?));
    Ok(output)
}
/// The elements that hold the ends of an axis, and the one that holds its step.
fn stated_range(range: Range) -> (String, String) {
    // The schema places the maximum before the minimum.
    let ends = [("max", range.maximum), ("min", range.minimum)]
        .into_iter()
        .filter_map(|(name, bound)| bound.map(|bound| format!(r#"<c:{name} val="{bound}"/>"#)))
        .collect();
    let step = range
        .step
        .map(|step| format!(r#"<c:majorUnit val="{step}"/>"#))
        .unwrap_or_default();
    (ends, step)
}
/// The second value axis at the right, and the categories that belong to it, which are
/// not shown again.
pub(super) fn secondary_axes(chart: &Chart, options: &Options) -> Result<String, Error> {
    let [category, value] = options.axes(true);
    let labels = label_text(chart, &options.axis_label_color)?;
    let (range, major_unit) = stated_range(chart.secondary_range);
    let title = axis_title(
        &chart.secondary_title,
        &chart.secondary_title_style,
        options,
    )?;
    // An axis that were deleted would leave its series to the first one.
    let position = if chart.secondary_visible {
        "nextTo"
    } else {
        "none"
    };
    Ok(format!(
        r#"<c:valAx><c:axId val="{value}"/><c:scaling><c:orientation val="minMax"/>{range}</c:scaling><c:delete val="0"/><c:axPos val="r"/>{title}<c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="{position}"/><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{labels}<c:crossAx val="{category}"/><c:crosses val="max"/><c:crossBetween val="between"/>{major_unit}</c:valAx><c:catAx><c:axId val="{category}"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="{value}"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>"#
    ))
}
fn gridlines(gridlines: &Gridlines) -> Result<String, Error> {
    let width = if gridlines.width > 0 {
        gridlines.width
    } else {
        RULE_WIDTH
    };
    let color = if gridlines.color.is_empty() {
        RULE_COLOR
    } else {
        &gridlines.color
    };
    let line = rule_line(width, color)?;
    let mut output = String::new();
    for (name, enabled) in [
        ("majorGridlines", gridlines.major),
        ("minorGridlines", gridlines.minor),
    ] {
        if enabled {
            output.push_str(&format!("<c:{name}><c:spPr>{line}</c:spPr></c:{name}>"));
        }
    }
    Ok(output)
}
// Office writes the default chart style's rules with these explicit line attributes.
fn rule_line(width: i64, color: &str) -> Result<String, Error> {
    Ok(format!(
        r#"<a:ln w="{width}" cap="flat" cmpd="sng" algn="ctr"><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:round/></a:ln>"#,
        escape(color)?
    ))
}
