mod grid;
pub(super) mod measured;
mod properties;
mod styles;
use super::{
    Error,
    document::{self, DocumentState},
    paragraphs, sections,
    styles::Styles,
    values, xml,
};
use crate::{
    drawings,
    model::{Content, Element, ElementKind, Properties, Unit, Value},
    properties as property_values, tables,
};
pub(super) use properties::shaded;
pub(super) use styles::write as write_style;

pub(super) fn write(
    table: &Element,
    styles: &Styles<'_>,
    state: &mut DocumentState,
) -> Result<String, Error> {
    let grid = tables::grid(table).map_err(Error::InvalidValue)?;
    let attributes = &table.attributes;
    let defaults = property_values::object(attributes, "cell")
        .map(tables::with_fill_opacity)
        .unwrap_or_default();
    let table_style =
        tables::styles::resolved(styles.document, &property_values::text(attributes, "style"));
    let fixed = attributes
        .get("layout")
        .or_else(|| table_style.get("layout"))
        .is_some_and(|value| value.to_text() == "fixed");
    let grid_defaults = tables::cell_defaults(
        &defaults,
        &property_values::object(&table_style, "cell")
            .cloned()
            .unwrap_or_default(),
        false,
    );
    // Word takes the width and the alignment of a table from the table and
    // not from its style, so both are written on the table.
    let width = tables::styles::table_property(table, &table_style, "width");
    let grid::ColumnWidths { widths, automatic } =
        grid::widths(table, width, &grid, &grid_defaults, fixed)?;
    let mut output = String::from("<w:tbl><w:tblPr>");
    // A table that names an undeclared style is written as one that names none.
    let style = Some(property_values::text(attributes, "style"))
        .filter(|style| !style.is_empty())
        .and_then(|style| styles.reference(&style, "style"));
    if let Some(identifier) = style {
        output.push_str(&format!(
            "<w:tblStyle w:val=\"{}\"/>",
            xml::escape(identifier)?
        ));
    }
    if let Some(standing) = drawings::wrap::Standing::of(table) {
        let beside = (drawings::wrap::DISTANCE * 20.0) as i64;
        let [across, down] = drawings::place(attributes)
            .unwrap_or_default()
            .map(|points| (points * 20.0).round() as i64);
        // A place of zero is none to Word.
        let [across, down] = [across, down].map(|twips| if twips == 0 { 1 } else { twips });
        let place = match standing {
            drawings::wrap::Standing::Side(side) => {
                format!("w:vertAnchor=\"text\" w:tblpXSpec=\"{side}\" w:tblpY=\"1\"")
            }
            drawings::wrap::Standing::Paragraph => format!(
                "w:vertAnchor=\"text\" w:horzAnchor=\"text\" w:tblpX=\"{across}\" w:tblpY=\"{down}\""
            ),
            drawings::wrap::Standing::Page => format!(
                "w:vertAnchor=\"page\" w:horzAnchor=\"page\" w:tblpX=\"{across}\" w:tblpY=\"{down}\""
            ),
        };
        output.push_str(&format!(
            "<w:tblpPr w:leftFromText=\"{beside}\" w:rightFromText=\"{beside}\" {place}/>"
        ));
    }
    if let Some(width) = width {
        output.push_str(&format!(
            "<w:tblW w:w=\"{}\" w:type=\"dxa\"/>",
            values::twips(width)?
        ));
    } else {
        output.push_str("<w:tblW w:w=\"0\" w:type=\"auto\"/>");
    }
    let alignment = tables::styles::table_property(table, &table_style, "alignment")
        .map(Value::to_text)
        .unwrap_or_default();
    let alignment = if matches!(alignment.as_str(), "center" | "right") {
        alignment.as_str()
    } else {
        "left"
    };
    output.push_str(&format!("<w:jc w:val=\"{alignment}\"/>"));
    for (name, tag) in [("cell_spacing", "tblCellSpacing"), ("indent", "tblInd")] {
        if let Some(value) = attributes.get(name) {
            output.push_str(&format!(
                "<w:{tag} w:w=\"{}\" w:type=\"dxa\"/>",
                values::signed_twips(value)?
            ));
        }
    }
    let borders = property_values::object(attributes, "borders")
        .map(|borders| properties::borders("tblBorders", borders, true))
        .transpose()?
        .unwrap_or_default();
    let style_borders = property_values::object(&table_style, "borders")
        .map(|borders| properties::borders("tblBorders", borders, true))
        .transpose()?
        .unwrap_or_default();
    let style_cell_borders = property_values::object(&table_style, "cell")
        .and_then(|cell| property_values::object(cell, "borders"))
        .map(|borders| properties::borders("tcBorders", borders, false))
        .transpose()?
        .unwrap_or_default();
    output.push_str(&if borders.is_empty()
        && style_borders.is_empty()
        && style_cell_borders.is_empty()
    {
        properties::default_borders()
    } else {
        borders
    });
    if fixed {
        output.push_str("<w:tblLayout w:type=\"fixed\"/>");
    }
    // Word gives a cell no margin unless the table or its style states one, and
    // does not take the margin of a style from the style on which it is based.
    let mut margins = tables::default_margins();
    if let Some(declared) = property_values::object(&table_style, "cell")
        .and_then(|cell| property_values::object(cell, "margin"))
    {
        margins.extend(tables::margins(declared));
    }
    if let Some(declared) = property_values::object(&defaults, "margin") {
        margins.extend(tables::margins(declared));
    }
    output.push_str(&properties::margins("tblCellMar", &margins)?);
    output.push_str(&self::styles::look(&table_style));
    output.push_str("</w:tblPr>");
    output.push_str("<w:tblGrid>");
    for width in &widths {
        output.push_str(&format!("<w:gridCol w:w=\"{width}\"/>"));
    }
    output.push_str("</w:tblGrid>");
    for (row, slots) in tables::rows(table).iter().zip(&grid.rows) {
        output.push_str("<w:tr>");
        output.push_str(&properties::row(&row.attributes)?);
        for (column, cell) in slots.iter().enumerate() {
            if cell
                .as_ref()
                .is_some_and(|cell| column != cell.origin_column)
            {
                continue;
            }
            let span = cell.as_ref().map_or(1, |cell| cell.column_span);
            let grid_width: i64 = widths.iter().skip(column).take(span).sum();
            output.push_str("<w:tc><w:tcPr>");
            let attributes = cell
                .as_ref()
                .filter(|cell| !cell.continuation)
                .map(|cell| {
                    let own = tables::with_fill_opacity(&cell.element.attributes);
                    tables::cell_defaults(&own, &defaults, true)
                })
                .unwrap_or_default();
            let width = attributes
                .get("width")
                .map(values::twips)
                .transpose()?
                .or_else(|| (grid_width > 0).then_some(grid_width));
            let is_automatic = !attributes.contains_key("width")
                && automatic
                    .iter()
                    .skip(column)
                    .take(span)
                    .any(|automatic| *automatic);
            if is_automatic {
                output.push_str("<w:tcW w:w=\"0\" w:type=\"auto\"/>");
            } else if let Some(width) = width {
                output.push_str(&format!("<w:tcW w:w=\"{width}\" w:type=\"dxa\"/>"));
            }
            if span > 1 {
                output.push_str(&format!("<w:gridSpan w:val=\"{span}\"/>"));
            }
            if let Some(cell) = cell {
                if cell.continuation {
                    output.push_str("<w:vMerge/>");
                } else if cell.row_span > 1 {
                    output.push_str("<w:vMerge w:val=\"restart\"/>");
                }
            }
            output.push_str(&properties::cell(&attributes)?);
            output.push_str("</w:tcPr>");
            let formatting = cell
                .as_ref()
                .map(|cell| {
                    let (element, row) = (&cell.element, cell.origin_row);
                    let rows = grid.rows.len();
                    let text =
                        tables::styles::text(styles.document, &table_style, element, row, rows);
                    self::styles::text_formatting(text, styles)
                })
                .transpose()?
                .unwrap_or_default();
            if let Some(cell) = cell.as_ref().filter(|cell| !cell.continuation) {
                let previous = std::mem::replace(&mut state.resources.active_text, formatting);
                state.table_cell_depth += 1;
                let picture_width = state.resources.picture_width;
                let own = attributes.contains_key("width").then_some(width).flatten();
                let width = own.map_or(picture_width, |width| width as f64 / 20.0);
                state.resources.picture_width = width - horizontal_margins(&attributes);
                let result = write_cell_content(&cell.element.children, &attributes, styles, state);
                state.resources.picture_width = picture_width;
                state.table_cell_depth -= 1;
                state.resources.active_text = previous;
                let content = result?;
                output.push_str(&content);
                // WordprocessingML requires the last child of a cell to be a paragraph;
                // Word misplaces a nested table that closes its cell.
                if !content.ends_with("</w:p>") {
                    output.push_str(sections::CLOSING_PARAGRAPH);
                }
            } else {
                let mark = super::numbering::marker_format(&formatting, styles)?;
                output.push_str(&format!(
                    r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/>{mark}</w:pPr></w:p>"#
                ));
            }
            output.push_str("</w:tc>");
        }
        output.push_str("</w:tr>");
    }
    output.push_str("</w:tbl>");
    Ok(output)
}
fn paragraph_attributes(actual: &Properties, cell: &Properties) -> Properties {
    let mut attributes = actual.clone();
    if !attributes.contains_key("alignment")
        && let Some(alignment) = cell.get("alignment")
    {
        attributes.insert("alignment".into(), alignment.clone());
    }
    if let Some(direction) = cell.get("text_direction") {
        attributes.insert("text_direction".into(), direction.clone());
    }
    for name in ["before", "after"] {
        let flat = format!("spacing_{name}");
        if !attributes.contains_key(&flat)
            && property_values::object(&attributes, "spacing")
                .is_none_or(|spacing| !spacing.contains_key(name) && !spacing.contains_key(&flat))
        {
            attributes.insert(
                flat,
                Value::Length {
                    value: 0.0,
                    unit: Unit::Point,
                },
            );
        }
    }
    attributes
}
/// The margins on both sides of the content of a cell, in points.
fn horizontal_margins(attributes: &Properties) -> f64 {
    let margin = property_values::object(attributes, "margin")
        .map(tables::margins)
        .unwrap_or_default();
    let side = |name: &str| margin.get(name).map_or(Ok(120), values::twips);
    let sides = ["left", "right"].map(|name| side(name).unwrap_or(120));
    sides.iter().sum::<i64>() as f64 / 20.0
}
fn write_cell_content(
    children: &[Content],
    attributes: &Properties,
    styles: &Styles<'_>,
    state: &mut DocumentState,
) -> Result<String, Error> {
    if children
        .iter()
        .any(|child| matches!(child,Content::Element(element) if element.is_block()))
    {
        let mut children = children.to_vec();
        for child in &mut children {
            if let Content::Element(element) = child
                && element.kind == ElementKind::Paragraph
            {
                element.attributes = paragraph_attributes(&element.attributes, attributes);
            }
        }
        document::write_blocks(&children, styles, state)
    } else {
        paragraphs::write(
            &paragraph_attributes(&Properties::new(), attributes),
            children,
            styles,
            None,
            false,
            &mut state.resources,
        )
    }
}
