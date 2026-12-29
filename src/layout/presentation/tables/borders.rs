//! Resolve each physical edge once, preserving explicit border suppression.
use crate::{
    layout::{LineCap, PageOperation, PaintedPath, PathPaint, PathStroke, painting::dashes},
    model::Properties,
    presentation::{
        color,
        tables::{SlideTable, border_for_side},
        units,
    },
    properties::{number, object, text},
    tables::GridCell,
};
use std::collections::BTreeMap;

#[derive(Default)]
struct Edge {
    specified: bool,
    stroke: Option<PathStroke>,
}
type Origin = (usize, usize);

/// The border that a table or a cell states for a side of the cell.
fn stated(
    table: &SlideTable,
    cell: &GridCell,
    format: &Properties,
    side: &str,
) -> Option<Properties> {
    let empty = Properties::new();
    let borders = if !table.neutral_style && format.contains_key("fill") {
        &empty
    } else {
        &table.borders
    };
    border_for_side(
        object(format, "borders"),
        borders,
        side,
        cell,
        table.grid.rows.len(),
        table.grid.column_count,
    )
}

/// The edges of a table, of which two cells may state one.
pub(crate) struct Edges<'table> {
    table: &'table SlideTable,
    edges: BTreeMap<Origin, [Edge; 4]>,
}
impl<'table> Edges<'table> {
    pub fn of(table: &'table SlideTable) -> Self {
        let mut edges = BTreeMap::<Origin, [Edge; 4]>::new();
        for (row_index, row) in table.grid.rows.iter().enumerate() {
            for (column, cell) in row.iter().enumerate() {
                let Some(cell) = cell
                    .as_ref()
                    .filter(|cell| !cell.continuation && cell.origin_column == column)
                else {
                    continue;
                };
                let format = table.authored[row_index][column]
                    .as_ref()
                    .expect("origin format");
                edges.insert(
                    (row_index, column),
                    ["top", "right", "bottom", "left"].map(|side| {
                        let border = stated(table, cell, &format.cell, side)
                            .or_else(|| table.own_border(cell, side));
                        Edge {
                            specified: border.is_some(),
                            stroke: border.as_ref().and_then(stroke).or_else(|| {
                                (border.is_none() && !table.neutral_style)
                                    .then(|| stroke(&Properties::new()).unwrap())
                            }),
                        }
                    }),
                );
            }
        }
        Self { table, edges }
    }
    fn origin(&self, row: Option<usize>, column: Option<usize>) -> Option<Origin> {
        let cell = self.table.grid.rows.get(row?)?.get(column?)?.as_ref()?;
        Some((cell.origin_row, cell.origin_column))
    }
    fn between(
        &self,
        [first, second]: [Option<Origin>; 2],
        sides: [usize; 2],
    ) -> Option<&PathStroke> {
        if first.is_some() && first == second {
            return None;
        }
        let edge = |origin: Option<Origin>, side: usize| {
            self.edges.get(&origin?).map(|edges| &edges[side])
        };
        preferred(edge(first, sides[0]), edge(second, sides[1]))
    }
    /// The line above a row at a column, or below the last row.
    pub fn above(&self, row: usize, column: usize) -> Option<&PathStroke> {
        let cells = [row.checked_sub(1), Some(row)].map(|row| self.origin(row, Some(column)));
        self.between(cells, [2, 0])
    }
    /// The line to the left of a column at a row, or behind the last column.
    pub fn left_of(&self, row: usize, column: usize) -> Option<&PathStroke> {
        let cells =
            [column.checked_sub(1), Some(column)].map(|column| self.origin(Some(row), column));
        self.between(cells, [1, 3])
    }
}

pub(super) fn operations(
    table: &SlideTable,
    origin: [f64; 2],
    columns: &[f64],
    rows: &[f64],
) -> Vec<PageOperation> {
    let edges = Edges::of(table);
    let mut paths = Vec::new();
    for (boundary, vertical) in rows.iter().enumerate() {
        for column in 0..table.grid.column_count {
            append(
                &mut paths,
                [origin[0] + columns[column], origin[1] + vertical],
                [origin[0] + columns[column + 1], origin[1] + vertical],
                edges.above(boundary, column),
            );
        }
    }
    for (boundary, horizontal) in columns.iter().enumerate() {
        for row in 0..table.grid.rows.len() {
            append(
                &mut paths,
                [origin[0] + horizontal, origin[1] + rows[row]],
                [origin[0] + horizontal, origin[1] + rows[row + 1]],
                edges.left_of(row, boundary),
            );
        }
    }
    paths
        .into_iter()
        .map(|mut path| {
            let stroke = path.stroke.as_ref().expect("border stroke");
            // PowerPoint draws a border half its width beyond the corners, where
            // it meets the borders across it, and begins its dashes there.
            let axis = usize::from(path.points[0][0] == path.points[1][0]);
            path.points[0][axis] -= stroke.width / 2.0;
            path.points[1][axis] += stroke.width / 2.0;
            if stroke.paint.alpha == 255 && stroke.cap != LineCap::Square {
                PageOperation::Stroke {
                    rule: crate::layout::Rule {
                        role: crate::layout::RuleRole::TableBorder,
                        start: path.points[0],
                        end: path.points[1],
                        width: stroke.width,
                        color: stroke.paint.color.clone(),
                    },
                    dash: stroke.dash.clone(),
                    round_cap: stroke.cap == LineCap::Round,
                }
            } else {
                PageOperation::Path(path)
            }
        })
        .collect()
}
fn preferred<'a>(first: Option<&'a Edge>, second: Option<&'a Edge>) -> Option<&'a PathStroke> {
    if let Some(first) = first.filter(|edge| edge.specified) {
        return first.stroke.as_ref();
    }
    if let Some(second) = second.filter(|edge| edge.specified) {
        return second.stroke.as_ref();
    }
    first
        .and_then(|edge| edge.stroke.as_ref())
        .or_else(|| second.and_then(|edge| edge.stroke.as_ref()))
}
fn stroke(attributes: &Properties) -> Option<PathStroke> {
    if text(attributes, "style") == "none" {
        return None;
    }
    let width = units(attributes.get("width"))
        .map(|value| value as f64 / 12700.0)
        .unwrap_or(1.0);
    if width <= 0.0 {
        return None;
    }
    let alpha = number(attributes, "opacity")
        .map(|value| {
            let percentage = if value <= 1.0 { value * 100.0 } else { value };
            (percentage.clamp(0.0, 100.0) * 255.0 / 100.0).round() as u8
        })
        .unwrap_or(255);
    let cap = match text(attributes, "cap").as_str() {
        "round" => LineCap::Round,
        "square" | "sq" => LineCap::Square,
        _ => LineCap::Flat,
    };
    let (dash, cap) = dashes(&text(attributes, "style"), width, cap);
    Some(PathStroke {
        paint: PathPaint {
            color: color(attributes.get("color")).unwrap_or_else(|| "FFFFFF".into()),
            alpha,
            gradient: None,
        },
        width,
        dash,
        cap,
    })
}
fn append(
    paths: &mut Vec<PaintedPath>,
    start: [f64; 2],
    end: [f64; 2],
    stroke: Option<&PathStroke>,
) {
    let Some(stroke) =
        stroke.filter(|stroke| stroke.paint.alpha > 0 && stroke.width > 0.0 && start != end)
    else {
        return;
    };
    if let Some(last) = paths.last_mut()
        && last.points[1] == start
        && ((last.points[0][0] == start[0] && start[0] == end[0])
            || (last.points[0][1] == start[1] && start[1] == end[1]))
        && last.stroke.as_ref() == Some(stroke)
    {
        last.points[1] = end;
        return;
    }
    paths.push(PaintedPath {
        points: vec![start, end],
        further: Vec::new(),
        closed: false,
        fill: None,
        stroke: Some(stroke.clone()),
    });
}
