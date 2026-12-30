//! Editable chart parts retain caches and an independently editable workbook.
use super::{Error, escape, package::Relationship};
use crate::{
    charts::{self, Chart, chartex, parts::ChartParts},
    model::Element,
    presentation::Theme,
};
pub(super) fn write(
    document: &crate::model::Document,
    container: &Element,
    element: &Element,
    theme: &Theme,
    next_shape: &mut usize,
    relations: &mut Vec<Relationship>,
    parts: &mut Vec<ChartParts>,
) -> Result<String, Error> {
    let mut chart = Chart::from_element(element).map_err(|error| Error(error.to_string()))?;
    theme.apply_chart_palette(&mut chart);
    let number = parts.len() + 1;
    let part = ChartParts::write(
        &chart,
        &charts::drawingml::Options {
            part_number: number,
            font: crate::presentation::font_name(
                document,
                crate::layout::charts::presentation_font(document, theme),
            ),
            text_color: theme.colors[0].clone(),
            axis_label_color: charts::axis_label_color(&theme.colors[0]),
        },
    )
    .map_err(|error| Error(error.to_string()))?;
    relations.push(Relationship {
        kind: part.relationship(),
        target: format!("../charts/{}", part.chart.name),
        external: false,
    });
    let (uri, reference) = part.reference(&format!("rId{}", relations.len()));
    let modern = part.modern;
    parts.push(part);
    let identifier = *next_shape;
    *next_shape += 1;
    let name = crate::properties::text(&container.attributes, "name");
    let name = escape(&if name.is_empty() {
        format!("Chart {identifier}")
    } else {
        name
    })?;
    let [horizontal, vertical, width, height] =
        crate::presentation::box_bounds(&container.attributes).map_err(Error)?;
    let frame = format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{identifier}" name="{name}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{horizontal}" y="{vertical}"/><a:ext cx="{width}" cy="{height}"/></p:xfrm><a:graphic><a:graphicData uri="{uri}">{reference}</a:graphicData></a:graphic></p:graphicFrame>"#
    );
    let Some(kind) = modern else {
        return Ok(frame);
    };
    let fallback = format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{identifier}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{horizontal}" y="{vertical}"/><a:ext cx="{width}" cy="{height}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr wrap="square" anchor="ctr"/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1200"/><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>"#,
        chartex::FALLBACK
    );
    Ok(chartex::with_fallback(kind, &frame, &fallback))
}
