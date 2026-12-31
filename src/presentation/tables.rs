//! Drawing-unit table geometry and formatting shared by slide outputs.
mod formatting;
mod own_style;
use super::units;
use crate::{
    formatting::StyleResolver,
    model::{Content, Document, Element, ElementKind, Properties, Value},
    properties::{object, text},
    tables::{self, GridCell, TableGrid},
};
pub(crate) use formatting::{CellFormat, border_for_side, option_enabled};
pub(crate) use own_style::Regions;

/// The style without borders and fills, which leaves the look of a table to the document.
const NEUTRAL_STYLE: &str = "{2D5ABB26-0587-4C30-8999-92F81FD0307C}";
const OWN_STYLE: &str = "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}";

pub(crate) struct SlideTable {
    pub grid: TableGrid,
    pub bounds: [i64; 4],
    pub widths: Vec<i64>,
    pub heights: Vec<i64>,
    /// Whether each row states its own height. A row that states none takes a
    /// share of the box.
    pub stated_heights: Vec<bool>,
    pub borders: Properties,
    pub style_identifier: String,
    pub neutral_style: bool,
    pub regions: Regions,
    normal_states_color: bool,
    /// The format that the document states for each cell.
    pub authored: Vec<Vec<Option<CellFormat>>>,
    /// The format with which each cell is drawn, which has what the style of PowerPoint adds.
    pub formats: Vec<Vec<Option<CellFormat>>>,
}
impl SlideTable {
    pub fn resolve(
        document: &Document,
        container: &Element,
        table: &Element,
        theme: &super::Theme,
    ) -> Result<Self, String> {
        let mut bounds = super::box_bounds(&container.attributes)?;
        if let Some(width) = units(table.attributes.get("width"))
            && width > 0
            && width < bounds[2]
        {
            bounds[0] += match text(&table.attributes, "alignment").as_str() {
                "center" => (bounds[2] - width) / 2,
                "right" => bounds[2] - width,
                _ => 0,
            };
            bounds[2] = width;
        }
        let grid = tables::grid(table)?;
        let widths = column_widths(table, bounds[2], grid.column_count)?;
        let heights = if grid.rows.is_empty() {
            Vec::new()
        } else {
            let divided = bounds[3] / grid.rows.len() as i64;
            let default = if divided > 0 { divided } else { bounds[3] };
            tables::rows(table)
                .iter()
                .map(|row| units(row.attributes.get("height")).unwrap_or(default))
                .collect()
        };
        let stated_heights = tables::rows(table)
            .iter()
            .map(|row| units(row.attributes.get("height")).is_some())
            .collect();
        let style = formatting::style(document, table);
        let mut borders = object(&style, "borders").cloned().unwrap_or_default();
        borders.extend(
            object(&table.attributes, "borders")
                .cloned()
                .unwrap_or_default(),
        );
        let inherited_text = formatting::inherited_text(container);
        let mut formats = Vec::new();
        let mut authored = !borders.is_empty();
        for row in &grid.rows {
            let mut cells = Vec::new();
            for (column, cell) in row.iter().enumerate() {
                let format = cell
                    .as_ref()
                    .filter(|cell| !cell.continuation && cell.origin_column == column)
                    .map(|cell| {
                        formatting::resolve(
                            document,
                            table,
                            &style,
                            &inherited_text,
                            cell,
                            grid.rows.len(),
                            grid.column_count,
                        )
                    });
                authored |= format.as_ref().is_some_and(|format| {
                    object(&format.cell, "borders").is_some_and(|borders| !borders.is_empty())
                });
                cells.push(format);
            }
            formats.push(cells);
        }
        let mut properties = style.clone();
        properties.extend(table.attributes.clone());
        let explicit = ["style_id", "powerpoint_style_id"]
            .iter()
            .map(|name| text(&properties, name))
            .find(|value| !value.is_empty())
            .unwrap_or_default();
        let neutral_style = authored && explicit.is_empty() || explicit == NEUTRAL_STYLE;
        let regions = Regions::of(&properties);
        let normal = StyleResolver::new(document).resolve_style("Normal");
        let normal_states_color = normal.run.contains_key("color");
        let size = [grid.rows.len(), grid.column_count];
        let drawn = |cell: &Option<GridCell>, format: &Option<CellFormat>| {
            let format = format.as_ref()?;
            Some(match cell {
                Some(cell) if !neutral_style => regions
                    .format(theme, cell, size, format, normal_states_color)
                    .beneath(format),
                _ => format.clone(),
            })
        };
        let drawn = grid
            .rows
            .iter()
            .zip(&formats)
            .map(|(row, formats)| {
                row.iter()
                    .zip(formats)
                    .map(|(cell, format)| drawn(cell, format))
            })
            .map(Iterator::collect)
            .collect();
        let style_identifier = if !explicit.is_empty() {
            explicit
        } else if neutral_style {
            NEUTRAL_STYLE.into()
        } else {
            OWN_STYLE.into()
        };
        Ok(Self {
            grid,
            bounds,
            widths,
            heights,
            stated_heights,
            borders,
            style_identifier,
            neutral_style,
            regions,
            normal_states_color,
            authored: formats,
            formats: drawn,
        })
    }
    /// Whether the style of PowerPoint has bold letters in a cell.
    pub fn is_bold(&self, cell: &GridCell) -> bool {
        let (rows, columns) = (self.grid.rows.len(), self.grid.column_count);
        !self.neutral_style && self.regions.is_outer(cell, rows, columns)
    }
    /// The color that is stated for the text of a cell lest the one of `Normal` be.
    pub fn color_above_normal(&self, row: usize, column: usize) -> Option<&Value> {
        let format = self.formats[row][column].as_ref()?;
        let color = format.text.get("color");
        color.filter(|_| self.normal_states_color)
    }
    /// The line that the style of PowerPoint draws at a side of a cell which states none.
    pub fn own_border(&self, cell: &GridCell, side: &str) -> Option<Properties> {
        let border = self.regions.border(cell, side, self.grid.rows.len());
        border.filter(|_| !self.neutral_style)
    }
    pub fn border(
        &self,
        cell: &GridCell,
        attributes: &Properties,
        side: &str,
    ) -> Option<Properties> {
        border_for_side(
            object(attributes, "borders"),
            &self.borders,
            side,
            cell,
            self.grid.rows.len(),
            self.grid.column_count,
        )
    }
}
fn column_widths(table: &Element, total: i64, count: usize) -> Result<Vec<i64>, String> {
    for row in tables::rows(table) {
        let mut widths = Vec::new();
        for child in &row.children {
            let Content::Element(cell) = child else {
                continue;
            };
            if cell.kind != ElementKind::Cell {
                continue;
            }
            let Some(width) = units(cell.attributes.get("width")).filter(|width| *width > 0) else {
                widths.clear();
                break;
            };
            let span = tables::span(cell, "colspan")?;
            widths.extend(std::iter::repeat_n(width / span as i64, span));
        }
        if widths.len() == count {
            return Ok(widths);
        }
    }
    Ok(if count == 0 {
        Vec::new()
    } else {
        vec![total / count as i64; count]
    })
}
