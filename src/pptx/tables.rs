//! Editable DrawingML tables backed by shared slide table resolution.
use super::{Error, escape, package::Relationship};
use crate::{
    model::{Document, Element, Properties, Value},
    presentation::{Theme, color, tables::SlideTable, units},
    properties::{number, object, text},
};

pub(super) fn write(
    document: &Document,
    container: &Element,
    resolved: &SlideTable,
    theme: &Theme,
    next_shape: &mut usize,
    relationships: &mut Vec<Relationship>,
) -> Result<String, Error> {
    let identifier = *next_shape;
    *next_shape += 1;
    let mut name = text(&container.attributes, "name");
    if name.is_empty() {
        name = format!("Table {identifier}");
    }
    let name = escape(&name)?;
    let [left, top, width, height] = resolved.bounds;
    let mut output = format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{identifier}" name="{name}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{left}" y="{top}"/><a:ext cx="{width}" cy="{height}"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl>"#
    );
    output.push_str(&table_properties(resolved)?);
    output.push_str("<a:tblGrid>");
    for width in &resolved.widths {
        output.push_str(&format!(r#"<a:gridCol w="{width}"/>"#));
    }
    output.push_str("</a:tblGrid>");
    for (row_index, row) in resolved.grid.rows.iter().enumerate() {
        output.push_str(&format!(r#"<a:tr h="{}">"#, resolved.heights[row_index]));
        for column in 0..resolved.grid.column_count {
            let cell = row.get(column).and_then(Option::as_ref);
            let original = cell.filter(|cell| !cell.continuation && cell.origin_column == column);
            output.push_str("<a:tc");
            if let Some(cell) = original {
                if cell.row_span > 1 {
                    output.push_str(&format!(r#" rowSpan="{}""#, cell.row_span));
                }
                if cell.column_span > 1 {
                    output.push_str(&format!(r#" gridSpan="{}""#, cell.column_span));
                }
            }
            if let Some(cell) = cell {
                if cell.origin_column < column {
                    output.push_str(r#" hMerge="1""#);
                }
                if cell.continuation {
                    output.push_str(r#" vMerge="1""#);
                }
            }
            output.push_str("><a:txBody><a:bodyPr/><a:lstStyle/>");
            if let Some(cell) = original {
                let format = resolved.authored[row_index][column].as_ref().unwrap();
                // The style of the table has bold letters there, so that others are stated too.
                let is_bold = resolved.is_bold(cell);
                let mut attributes = format.text_attributes();
                if is_bold {
                    attributes
                        .entry("bold".into())
                        .or_insert(Value::Boolean(true));
                }
                if let Some(color) = resolved.color_above_normal(row_index, column) {
                    attributes
                        .entry("color".into())
                        .or_insert_with(|| color.clone());
                }
                output.push_str(&super::text::write(
                    document,
                    &cell.element.children,
                    &attributes,
                    theme,
                    is_bold,
                    relationships,
                )?);
                output.push_str("</a:txBody>");
                output.push_str(&cell_properties(resolved, cell, &format.cell)?);
            } else {
                output.push_str("<a:p/></a:txBody><a:tcPr/>");
            }
            output.push_str("</a:tc>");
        }
        output.push_str("</a:tr>");
    }
    output.push_str("</a:tbl></a:graphicData></a:graphic></p:graphicFrame>");
    Ok(output)
}
fn table_properties(resolved: &SlideTable) -> Result<String, Error> {
    let regions = &resolved.regions;
    let mut output = String::from("<a:tblPr");
    for (is_apart, field) in [
        (regions.first_row, "firstRow"),
        (regions.last_row, "lastRow"),
        (regions.first_column, "firstCol"),
        (regions.last_column, "lastCol"),
        (regions.banded_rows, "bandRow"),
        (regions.banded_columns, "bandCol"),
    ] {
        if is_apart {
            output.push_str(&format!(r#" {field}="1""#));
        }
    }
    output.push_str(&format!(
        "><a:tableStyleId>{}</a:tableStyleId></a:tblPr>",
        escape(&resolved.style_identifier)?
    ));
    Ok(output)
}
fn cell_properties(
    resolved: &SlideTable,
    cell: &crate::tables::GridCell,
    attributes: &Properties,
) -> Result<String, Error> {
    let mut output = String::from("<a:tcPr");
    let direction = match text(attributes, "text_direction").as_str() {
        "tb_rl" => "vert270",
        "bt_lr" => "vert",
        _ => "",
    };
    if !direction.is_empty() {
        output.push_str(&format!(r#" vert="{direction}""#));
    }
    if let Some(margin) = object(attributes, "margin") {
        for (side, field) in [
            ("left", "marL"),
            ("right", "marR"),
            ("top", "marT"),
            ("bottom", "marB"),
        ] {
            if let Some(value) = units(margin.get(side)) {
                output.push_str(&format!(r#" {field}="{value}""#));
            }
        }
    }
    let anchor = match text(attributes, "vertical_alignment").as_str() {
        "top" => "t",
        "center" | "middle" => "ctr",
        "bottom" => "b",
        _ => "",
    };
    if !anchor.is_empty() {
        output.push_str(&format!(r#" anchor="{anchor}""#));
    }
    output.push('>');
    for (side, tag) in [
        ("left", "a:lnL"),
        ("right", "a:lnR"),
        ("top", "a:lnT"),
        ("bottom", "a:lnB"),
    ] {
        if let Some(border) = resolved.border(cell, attributes, side) {
            output.push_str(&line(&border, tag));
        }
    }
    if let Some(fill) = color(attributes.get("fill")) {
        output.push_str(&super::boxes::solid_fill(
            &fill,
            number(attributes, crate::tables::FILL_OPACITY),
        ));
    }
    output.push_str("</a:tcPr>");
    Ok(output)
}
fn line(border: &Properties, tag: &str) -> String {
    if text(border, "style") == "none" {
        return format!("<{tag}><a:noFill/></{tag}>");
    }
    let width = units(border.get("width")).unwrap_or(12700);
    let fill = super::boxes::solid_fill(
        &color(border.get("color")).unwrap_or_else(|| "D9D9D9".into()),
        number(border, "opacity"),
    );
    let dash = match text(border, "style").as_str() {
        "dashed" => "<a:prstDash val=\"dash\"/>",
        "dotted" => "<a:prstDash val=\"dot\"/>",
        _ => "",
    };
    format!("<{tag} w=\"{width}\">{fill}{dash}</{tag}>")
}
