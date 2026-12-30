//! Tables in text boxes, with the grid that a slide resolves. Word would divide a
//! table that floats by itself where it passes the lower margin of its page.
use super::{Anchored, Error, Writer, named, objects::SHAPE_URI, xml};
use crate::{
    layout::{PathStroke, presentation::tables},
    model::{Element, Properties},
    presentation::{tables::SlideTable, units},
    properties::{object, text},
    tables::GridCell,
};

/// Drawing units in a twentieth of a point.
const TWIP: i64 = 635;
/// The room about a table within its text box: four points.
const ROOM: i64 = 4 * 12700;

impl Writer<'_, '_> {
    pub(super) fn table(
        &mut self,
        container: &Element,
        table: &Element,
    ) -> Result<Anchored, Error> {
        let (bounds, graphic) = self.table_shape(container, table)?;
        let identifier = self.state.resources.next_drawing();
        Ok(Anchored {
            identifier,
            name: named(container, "Table", identifier)?,
            description: String::new(),
            bounds,
            declaration: String::new(),
            border: 0,
            uri: SHAPE_URI,
            graphic,
            modern: None,
        })
    }

    /// Writes a table as a text box, with its bounds. Within a group the box has a
    /// place of its own.
    pub(super) fn table_shape(
        &mut self,
        container: &Element,
        table: &Element,
    ) -> Result<([i64; 4], String), Error> {
        let resolved = SlideTable::resolve(self.document, container, table, self.theme)
            .map_err(Error::InvalidValue)?;
        let heights = tables::row_heights(self.document, &resolved, self.theme, self.measurer)
            .map_err(|error| Error::Unsupported(error.to_string()))?;
        let [left, top, width, _] = resolved.bounds;
        let mut output = format!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/><w:tblInd w:w="0" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblCellMar><w:left w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid>"#,
            width / TWIP
        );
        for width in &resolved.widths {
            output.push_str(&format!(r#"<w:gridCol w:w="{}"/>"#, width / TWIP));
        }
        output.push_str("</w:tblGrid>");
        for (row_index, row) in resolved.grid.rows.iter().enumerate() {
            let mut column = 0;
            let (mut cells, mut below) = (String::new(), 0);
            while column < resolved.grid.column_count {
                let cell = row.get(column).and_then(Option::as_ref);
                let span = cell.map_or(1, |cell| cell.column_span.max(1));
                let (written, bottom) = self.cell(&resolved, cell, row_index, column, span)?;
                cells.push_str(&written);
                below = below.max(bottom);
                column += span;
            }
            // Word adds the greatest margin below a text to an exact height.
            output.push_str(&format!(
                r#"<w:tr><w:trPr><w:trHeight w:val="{}" w:hRule="exact"/></w:trPr>{cells}</w:tr>"#,
                (heights[row_index] / TWIP - below).max(1)
            ));
        }
        output.push_str("</w:tbl>");
        output.push_str(crate::docx::sections::CLOSING_PARAGRAPH);
        // A border lies half outside its table, where the box would cut it off, and
        // the paragraph after the table needs a little room of its own.
        let [left, top, width, height] = [
            left - ROOM,
            top - ROOM,
            width + 2 * ROOM,
            heights.iter().sum::<i64>() + 2 * ROOM,
        ];
        let graphic = format!(
            r#"<wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr><a:xfrm><a:off x="{left}" y="{top}"/><a:ext cx="{width}" cy="{height}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln><a:noFill/></a:ln></wps:spPr><wps:txbx><w:txbxContent>{output}</w:txbxContent></wps:txbx><wps:bodyPr wrap="square" lIns="{ROOM}" tIns="{ROOM}" rIns="0" bIns="0" anchor="t"><a:noAutofit/></wps:bodyPr></wps:wsp>"#
        );
        Ok(([left, top, width, height], graphic))
    }

    /// Writes a cell, and returns the margin below its text.
    fn cell(
        &mut self,
        table: &SlideTable,
        cell: Option<&GridCell>,
        row: usize,
        column: usize,
        span: usize,
    ) -> Result<(String, i64), Error> {
        let width: i64 = table.widths.iter().skip(column).take(span).sum();
        let mut properties = format!(r#"<w:tcW w:w="{}" w:type="dxa"/>"#, width / TWIP);
        if span > 1 {
            properties.push_str(&format!(r#"<w:gridSpan w:val="{span}"/>"#));
        }
        let format = table.formats[row].get(column).and_then(Option::as_ref);
        let continued = cell
            .filter(|cell| cell.continuation)
            .and_then(|cell| table.formats[cell.origin_row][cell.origin_column].as_ref());
        if let Some(format) = continued {
            let look = self.cell_look(table, &format.cell, [row, column, span])?;
            let written =
                format!("<w:tc><w:tcPr>{properties}<w:vMerge/>{look}</w:tcPr><w:p/></w:tc>");
            return Ok((written, 0));
        }
        let (Some(cell), Some(format)) = (cell, format) else {
            let written = format!("<w:tc><w:tcPr>{properties}</w:tcPr><w:p/></w:tc>");
            return Ok((written, 0));
        };
        if cell.row_span > 1 {
            properties.push_str(r#"<w:vMerge w:val="restart"/>"#);
        }
        let attributes = &format.cell;
        properties.push_str(&self.cell_look(table, attributes, [row, column, span])?);
        let written = self.text(
            &cell.element.children,
            &format.text_attributes(),
            crate::layout::drawing_text::Shrinking::NONE,
            crate::layout::drawing_text::TextFrame::TableCell,
        )?;
        let drop = (written.drop * 20.0).round() as i64;
        let anchor = match text(attributes, "vertical_alignment").as_str() {
            "center" | "middle" => "center",
            "bottom" => "bottom",
            _ => "top",
        };
        // A slide gives a cell a tenth of an inch at its sides, and half of that
        // above and below its text.
        let margin = |side, fallback| {
            object(attributes, "margin")
                .and_then(|margin| units(margin.get(side)))
                .unwrap_or(fallback)
                / TWIP
        };
        let (mut top, mut bottom) = (margin("top", 45720), margin("bottom", 45720));
        match anchor {
            "center" => bottom += 2 * drop,
            "bottom" => bottom += drop,
            _ => top = (top - drop).max(0),
        }
        properties.push_str("<w:tcMar>");
        for (side, value) in [
            ("top", top),
            ("left", margin("left", 91440)),
            ("bottom", bottom),
            ("right", (margin("right", 91440) - 10).max(0)),
        ] {
            properties.push_str(&format!(r#"<w:{side} w:w="{value}" w:type="dxa"/>"#));
        }
        properties.push_str("</w:tcMar>");
        let direction = match text(attributes, "text_direction").as_str() {
            "tb_rl" => "btLr",
            "bt_lr" => "tbRl",
            _ => "",
        };
        if !direction.is_empty() {
            properties.push_str(&format!(r#"<w:textDirection w:val="{direction}"/>"#));
        }
        properties.push_str(&format!(r#"<w:vAlign w:val="{anchor}"/>"#));
        let written = format!(
            "<w:tc><w:tcPr>{properties}</w:tcPr>{}</w:tc>",
            written.paragraphs
        );
        Ok((written, bottom))
    }

    /// The borders and the fill of a cell. Each line has the look that PowerPoint
    /// chooses between the two cells beside it, so that Word need not choose.
    fn cell_look(
        &self,
        table: &SlideTable,
        attributes: &Properties,
        [row, column, span]: [usize; 3],
    ) -> Result<String, Error> {
        let edges = tables::borders::Edges::of(table);
        let mut output = String::from("<w:tcBorders>");
        for (side, stroke) in [
            ("top", edges.above(row, column)),
            ("left", edges.left_of(row, column)),
            ("bottom", edges.above(row + 1, column)),
            ("right", edges.left_of(row, column + span)),
        ] {
            output.push_str(&border_xml(side, stroke)?);
        }
        output.push_str("</w:tcBorders>");
        if let Some(fill) = crate::presentation::color(attributes.get("fill")) {
            let alpha = crate::tables::fill_alpha(attributes);
            let fill = super::super::tables::shaded(&fill, alpha);
            output.push_str(&format!(
                r#"<w:shd w:val="clear" w:color="auto" w:fill="{fill}"/>"#
            ));
        }
        Ok(output)
    }
}

fn border_xml(side: &str, stroke: Option<&PathStroke>) -> Result<String, Error> {
    let Some(stroke) = stroke else {
        return Ok(format!(r#"<w:{side} w:val="nil"/>"#));
    };
    // A dot is as long as the line is wide, and a dash four times that.
    let kind = match stroke.dash.first() {
        None => "single",
        Some(length) if *length < 2.0 * stroke.width => "dotted",
        Some(_) => "dashed",
    };
    // Word counts the width of a border in eighths of a point.
    let width = (stroke.width * 8.0).round().clamp(2.0, 96.0) as i64;
    let color = xml::escape(&stroke.paint.color)?;
    Ok(format!(
        r#"<w:{side} w:val="{kind}" w:sz="{width}" w:space="0" w:color="{color}"/>"#
    ))
}
