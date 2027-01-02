//! Table measurement, cell content and physical edges shared by both native painters.
mod borders;
mod cells;
mod columns;
pub(super) mod flow;
mod notes;
mod pagination;
use super::{LayoutError, LayoutStyleResolver, blocks::Block, spacing::collapsed_spacing};
use crate::{
    measurement::TextMeasurer,
    media::ImageCatalog,
    model::{Element, Properties},
    properties as property_values, tables,
};
pub(crate) use columns::Intrinsic;

#[derive(Clone)]
pub(super) struct TablePlan {
    pub anchors: Vec<String>,
    pub rows: Vec<RowPlan>,
    pub widths: Vec<f64>,
    /// The least width that the table may take within a cell: the one that it states,
    /// or that of its longest words.
    pub least_width: f64,
    pub alignment: String,
    /// The distance of a table on the left from the text, which may be negative.
    indent: f64,
}
#[derive(Clone)]
pub(super) struct RowPlan {
    pub cells: Vec<CellPlan>,
    pub height: f64,
    /// The authored height, and whether its rule is exact rather than a
    /// minimum. An automatic rule leaves it absent.
    pub authored_height: Option<(f64, bool)>,
    pub repeat_header: bool,
    pub cant_split: bool,
    /// Whether the row stays with the one after it, or with the paragraph after the table,
    /// as the first paragraph of its first cell decides in Word.
    pub keep_with_next: bool,
    /// Whether an exact height cuts off the content of a cell of the row.
    pub cut_off: bool,
}
impl RowPlan {
    /// The width of the widest border on one side of the cells: 0 for the top, and on
    /// clockwise.
    fn widest_border(&self, side: usize) -> f64 {
        let widths = self.cells.iter().map(|cell| cell.borders[side].width);
        widths.fold(0.0, f64::max)
    }
}
#[derive(Clone)]
pub(super) struct CellPlan {
    pub column: usize,
    pub column_span: usize,
    pub row_span: usize,
    pub attributes: Properties,
    /// Top, right, bottom, left in points.
    pub margins: [f64; 4],
    pub blocks: Vec<Block>,
    pub block_frames: Vec<super::LineFrame>,
    pub content_tops: Vec<f64>,
    pub content_height: f64,
    /// The part of its rows that the border below the cell takes.
    pub border_below: f64,
    borders: [borders::Candidate; 4],
}
impl TablePlan {
    pub fn parts(&self) -> super::TableParts {
        super::TableParts::new(self.rows.iter().map(|row| {
            let roles = row.cells.iter().map(|cell| super::Role::Cell {
                is_header: row.repeat_header,
                column: cell.column,
                spans: [cell.column_span, cell.row_span],
            });
            roles.collect()
        }))
    }
    pub fn width(&self) -> f64 {
        self.widths.iter().sum()
    }
    pub fn height(&self) -> f64 {
        self.rows.iter().map(|row| row.height).sum()
    }
    /// Returns the width of the table's top border, which Word sets above the
    /// first row.
    pub fn top_border(&self) -> f64 {
        self.row_top_border(0)
    }
    /// Returns the number of rows that the area in which the table begins must
    /// hold: Word keeps the header rows of a table on the page of the row
    /// that follows them, as its export of the table-header-rows probe shows.
    pub fn opening_rows(&self) -> usize {
        let headers = self.rows.iter().take_while(|row| row.repeat_header).count();
        if headers < self.rows.len() {
            headers + 1
        } else {
            1
        }
    }
    /// Returns the height of the rows that the area in which the table begins
    /// must hold.
    pub fn opening_height(&self) -> f64 {
        self.rows
            .iter()
            .take(self.opening_rows())
            .map(|row| row.height)
            .sum()
    }
    /// Word draws the table's bottom border beneath the last row on every page,
    /// in place of that row's own bottom border. The function returns the room
    /// the row needs at the foot of a page beyond its own height: the excess of
    /// the table's bottom border over the border for which the row has room.
    pub fn closing_border_excess(&self, row: usize) -> f64 {
        if row + 1 >= self.rows.len() {
            return 0.0;
        }
        let closing = self.rows.last().map_or(0.0, |row| row.widest_border(2));
        (closing - self.row_top_border(row + 1)).max(0.0)
    }
    /// Returns the width of the top border of a row, which Word sets above the
    /// row that begins a page.
    pub fn row_top_border(&self, row: usize) -> f64 {
        self.rows.get(row).map_or(0.0, |row| row.widest_border(0))
    }
    /// Returns the room the table takes in a cell: its grid and the halves of
    /// its left and right borders that lie outside the grid, which Word adds
    /// to the column that holds a nested table.
    pub fn outer_width(&self) -> f64 {
        let side = |edge: fn(&RowPlan) -> Option<&CellPlan>, border: usize| {
            self.rows
                .iter()
                .filter_map(edge)
                .map(|cell| cell.borders[border].width)
                .fold(0.0, f64::max)
                / 2.0
        };
        self.width() + side(|row| row.cells.first(), 3) + side(|row| row.cells.last(), 1)
    }
    /// Word sets the outer edge of a left-aligned table's left border on the
    /// margin, so the table starts half that border's width inside it.
    pub fn left(&self, left: f64, available: f64) -> f64 {
        left + match self.alignment.as_str() {
            "center" => (available - self.width()) / 2.0,
            "right" => available - self.width(),
            _ => {
                self.indent
                    + self
                        .rows
                        .iter()
                        .filter_map(|row| row.cells.first())
                        .map(|cell| cell.borders[3].width)
                        .fold(0.0, f64::max)
                        / 2.0
            }
        }
    }
}
/// Gives a row the upper margin that clears the border above it, where that is wider than
/// the room that the top border of the row makes, and so is drawn into the row.
fn clear_borders(rows: &mut [RowPlan]) {
    for index in 1..rows.len() {
        let overhang = rows[index - 1].widest_border(2) - rows[index].widest_border(0);
        for cell in &mut rows[index].cells {
            cell.margins[0] = cell.margins[0].max(overhang);
        }
    }
}
/// Gives all cells of a row the largest upper and lower margin among them, as Word does. A
/// cell of several rows counts with its own margins in the first of them, and with those of
/// the table in the others.
fn share_margins(rows: &mut [RowPlan], usual: [f64; 4]) {
    let mut largest = vec![[0.0_f64; 4]; rows.len()];
    for (index, row) in rows.iter().enumerate() {
        for cell in &row.cells {
            for (offset, largest) in largest[index..].iter_mut().take(cell.row_span).enumerate() {
                let margins = if offset == 0 { &cell.margins } else { &usual };
                for side in [0, 2] {
                    largest[side] = largest[side].max(margins[side]);
                }
            }
        }
    }
    for (index, row) in rows.iter_mut().enumerate() {
        for cell in &mut row.cells {
            cell.margins[0] = largest[index][0];
            cell.margins[2] = largest[index + cell.row_span.max(1) - 1][2];
        }
    }
}

/// How far the text of a cell may stand over the edge of a side border in Word.
const BORDER_OVERLAP: f64 = 0.5;

/// The width that a cell or a table states, in the whole twips of a Word file, or zero.
fn stated_width(width: Option<&crate::model::Value>) -> f64 {
    (cells::points(width).unwrap_or(0.0) * 20.0).round() / 20.0
}
/// Word sizes an automatic column to its content, in whole twips.
fn whole_twips(width: f64) -> f64 {
    (width * 20.0 - 1e-6).ceil() / 20.0
}
/// The widths of the columns of a table of a document, in points.
pub(crate) fn column_widths(
    table: &Element,
    available: f64,
    styles: &LayoutStyleResolver<'_>,
    measurer: &mut TextMeasurer<'_>,
    images: &ImageCatalog,
) -> Result<Vec<f64>, LayoutError> {
    let numbers = &mut Default::default();
    Ok(prepare(table, available, styles, measurer, images, numbers)?.widths)
}
pub(super) fn prepare(
    table: &Element,
    available: f64,
    styles: &LayoutStyleResolver<'_>,
    measurer: &mut TextMeasurer<'_>,
    images: &ImageCatalog,
    numbers: &mut super::blocks::BlockNumbers,
) -> Result<TablePlan, LayoutError> {
    let grid = tables::grid(table).map_err(LayoutError::Unsupported)?;
    let style = tables::styles::resolved(
        styles.document,
        &property_values::text(&table.attributes, "style"),
    );
    let defaults = cells::defaults(table, &style);
    let source_rows = tables::rows(table);
    let mut plan = TablePlan {
        anchors: Vec::new(),
        rows: Vec::new(),
        widths: Vec::new(),
        least_width: 0.0,
        alignment: tables::styles::table_property(table, &style, "alignment")
            .map(crate::model::Value::to_text)
            .unwrap_or_default(),
        indent: tables::styles::table_property(table, &style, "indent")
            .and_then(|indent| crate::drawings::length_in_drawing_units(Some(indent)))
            .map_or(0.0, |units| units as f64 / 12700.0),
    };
    if grid.column_count == 0 {
        return Ok(plan);
    }
    let default_margins = cells::margins(&defaults);
    let default_style = styles.paragraph(&Element {
        source_name: None,
        source_location: None,
        kind: crate::model::ElementKind::Paragraph,
        attributes: defaults.clone(),
        children: Vec::new(),
    });
    let default_width = (default_style.text.measurement.size_points * 2.0
        + default_margins[1]
        + default_margins[3])
        .ceil();
    let mut constraints = Vec::new();
    let mut contents = Vec::new();
    for (row_index, row) in grid.rows.iter().enumerate() {
        let mut row_plan = RowPlan {
            cells: Vec::new(),
            height: 0.0,
            repeat_header: property_values::boolean(
                &source_rows[row_index].attributes,
                "repeat_header",
            ),
            cant_split: property_values::boolean(&source_rows[row_index].attributes, "cant_split"),
            keep_with_next: false,
            cut_off: false,
            authored_height: {
                let attributes = &source_rows[row_index].attributes;
                let rule = property_values::text(attributes, "height_rule");
                cells::points(attributes.get("height"))
                    .filter(|_| rule != "auto")
                    .map(|height| (height, rule == "exact"))
            },
        };
        for (column, slot) in row.iter().enumerate() {
            let Some(cell) = slot
                .as_ref()
                .filter(|cell| !cell.continuation && cell.origin_column == column)
            else {
                continue;
            };
            let attributes = cells::attributes(
                styles.document,
                table,
                &style,
                &cell.element,
                &defaults,
                row_index,
                grid.rows.len(),
            );
            let borders = borders::resolve(
                table,
                &style,
                &attributes,
                [
                    row_index,
                    column,
                    cell.row_span,
                    cell.column_span,
                    grid.rows.len(),
                    grid.column_count,
                ],
            );
            let mut margins = cells::margins(&attributes);
            // The text keeps clear of a side border that is wider than its margin.
            for side in [1, 3] {
                margins[side] = margins[side].max(borders[side].width / 2.0 - BORDER_OVERLAP);
            }
            let mut content = cells::content(&cell.element.children, &attributes);
            cells::inherit_image_alignment(
                &mut content,
                styles.document,
                &style,
                row_index,
                grid.rows.len(),
            );
            let intrinsic = columns::intrinsic(
                &content,
                &attributes,
                available,
                styles,
                measurer,
                images,
                numbers,
            )?;
            constraints.push(columns::Constraint {
                column,
                span: cell.column_span,
                explicit: stated_width(attributes.get("width")),
                preferred: whole_twips(intrinsic.preferred + margins[1] + margins[3]),
                minimum: whole_twips(intrinsic.minimum + margins[1] + margins[3]),
                widest: whole_twips(intrinsic.widest + margins[1] + margins[3]),
                longest: whole_twips(intrinsic.longest + margins[1] + margins[3]),
            });
            row_plan.cells.push(CellPlan {
                column,
                column_span: cell.column_span,
                row_span: cell.row_span.min(grid.rows.len() - row_index),
                attributes,
                margins,
                blocks: Vec::new(),
                block_frames: Vec::new(),
                content_tops: Vec::new(),
                content_height: 0.0,
                border_below: 0.0,
                borders,
            });
            contents.push(content);
        }
        plan.rows.push(row_plan);
    }
    share_margins(&mut plan.rows, default_margins);
    clear_borders(&mut plan.rows);
    let requested = stated_width(tables::styles::table_property(table, &style, "width"));
    let is_fixed = tables::styles::table_property(table, &style, "layout")
        .is_some_and(|layout| layout.to_text() == "fixed");
    plan.widths = columns::resolve(
        grid.column_count,
        available,
        requested,
        default_width,
        &constraints,
        styles.word_document && !is_fixed,
    );
    let is_stated = requested > 0.0 || constraints.iter().any(|cell| cell.explicit > 0.0);
    plan.least_width = if is_stated {
        plan.outer_width()
    } else {
        let borders = plan.outer_width() - plan.width();
        columns::longest_words(&plan.widths, &constraints)
            .iter()
            .sum::<f64>()
            + borders
    };
    let mut contents = contents.into_iter();
    let mut spans = Vec::new();
    for (row_index, row) in plan.rows.iter_mut().enumerate() {
        for cell in &mut row.cells {
            let width = plan
                .widths
                .iter()
                .skip(cell.column)
                .take(cell.column_span)
                .sum::<f64>()
                - cell.margins[1]
                - cell.margins[3];
            for node in contents.next().unwrap() {
                let frame = cells::object_frame(&node, &cell.attributes, width.max(1.0), styles);
                let blocks = super::blocks::prepare_content(
                    std::slice::from_ref(&node),
                    frame.width,
                    styles,
                    measurer,
                    images,
                    numbers,
                    true,
                )?
                .blocks;
                cell.block_frames
                    .extend(std::iter::repeat_n(frame, blocks.len()));
                cell.blocks.extend(blocks);
            }
            super::blocks::join_identical_borders(&mut cell.blocks);
            if cell.column == 0
                && let Some(Block::Paragraph(first)) = cell.blocks.first()
            {
                row.keep_with_next = first.text.style.keep_with_next;
            }
            let mut previous_after: f64 = 0.0;
            for block in &cell.blocks {
                let (height, before, after) = cells::block_geometry(block);
                cell.content_height += collapsed_spacing(previous_after, before);
                // Word sets the top border of a nested table above its first row,
                // as it does for a table in the body.
                if let Block::Table(nested) = block {
                    cell.content_height += nested.top_border();
                }
                cell.content_tops.push(cell.content_height);
                cell.content_height += height;
                previous_after = after;
            }
            cell.content_height += previous_after;
            let height = (cell.content_height + cell.margins[0] + cell.margins[2])
                .max(cells::points(cell.attributes.get("height")).unwrap_or(0.0));
            if cell.row_span > 1 {
                spans.push((row_index, cell.row_span, height));
            } else {
                row.height = row.height.max(height);
            }
        }
        if row.height == 0.0 {
            row.height = default_style.line_height + default_margins[0] + default_margins[2];
        }
        match row.authored_height {
            // Word sets an exact height above the cells' bottom margin and
            // draws the row's border within it.
            Some((height, true)) => {
                row.height = height
                    + row
                        .cells
                        .iter()
                        .map(|cell| cell.margins[2])
                        .fold(0.0, f64::max);
                row.cut_off = row.cells.iter().any(|cell| {
                    cell.row_span == 1
                        && cell.margins[0] + cells::visible_height(cell)
                            > row.height + cells::CUT_OFF_TOLERANCE
                });
            }
            Some((height, false)) => {
                // Word holds a minimum height for the content within the
                // cells' top and bottom margins.
                let margins = row
                    .cells
                    .iter()
                    .filter(|cell| cell.row_span == 1)
                    .map(|cell| cell.margins[0] + cell.margins[2])
                    .reduce(f64::max)
                    .unwrap_or(default_margins[0] + default_margins[2]);
                row.height = row.height.max(height + margins);
            }
            None => {}
        }
    }
    for (start, span, required) in spans {
        let height: f64 = plan.rows[start..start + span]
            .iter()
            .map(|row| row.height)
            .sum();
        if required > height {
            plan.rows[start + span - 1].height += required - height;
        }
    }
    borders::add_row_heights(&mut plan);
    Ok(plan)
}
