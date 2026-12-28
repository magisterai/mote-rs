use super::super::{
    RuleRole,
    border_lines::{self, BorderLine},
};
use super::*;
use crate::model::{Document, Value};
use std::collections::BTreeMap;
#[derive(Clone, Default, PartialEq)]
pub(super) struct Candidate {
    specified: bool,
    priority: u8,
    weight: u8,
    /// The room that the lines of the border take across it.
    pub width: f64,
    color: String,
    style: String,
}
fn candidate(value: &Value, priority: u8, fallback: &str) -> Candidate {
    let properties = match value {
        Value::Object(properties) => properties.clone(),
        _ => Properties::from([("style".into(), value.clone())]),
    };
    let mut style = property_values::text(&properties, "style");
    if style.is_empty() {
        style = property_values::text(&properties, "val");
    }
    if style.is_empty() {
        style = "single".into();
    }
    let width = if matches!(style.as_str(), "nil" | "none") {
        0.0
    } else if let Some(value) = properties.get("width") {
        match value {
            Value::Number(number) => *number,
            _ => cells::points(Some(value)).unwrap_or(0.5),
        }
    } else if let Some(value) = properties.get("size") {
        match value {
            Value::Number(number) => number / 8.0,
            _ => cells::points(Some(value)).unwrap_or(0.5),
        }
    } else {
        0.5
    };
    Candidate {
        specified: true,
        priority,
        weight: match style.as_str() {
            "double" => 3,
            "thick" => 2,
            _ => 1,
        },
        width: border_lines::extent(&style, width.max(0.0)),
        color: super::super::style_values::color(&properties, "color")
            .unwrap_or_else(|| fallback.into()),
        style,
    }
}
pub(super) fn resolve(
    document: &Document,
    table: &Element,
    attributes: &Properties,
    position: [usize; 6],
) -> [Candidate; 4] {
    let [row, column, row_span, column_span, row_count, column_count] = position;
    let style =
        tables::styles::resolved(document, &property_values::text(&table.attributes, "style"));
    let style_borders = property_values::object(&style, "borders");
    let direct = property_values::object(&table.attributes, "borders");
    let mut borders = style_borders.cloned().unwrap_or_default();
    if let Some(direct) = direct {
        borders.extend(direct.clone());
    }
    let use_defaults = direct.is_none_or(Properties::is_empty)
        && style_borders.is_none_or(Properties::is_empty)
        && property_values::object(&style, "cell")
            .is_none_or(|cell| property_values::object(cell, "borders").is_none());
    let cell = property_values::object(attributes, "borders");
    let outside = [
        row == 0,
        column + column_span >= column_count,
        row + row_span >= row_count,
        column == 0,
    ];
    std::array::from_fn(|side| {
        let name = ["top", "right", "bottom", "left"][side];
        if let Some(value) = cell.and_then(|cell| cell.get(name).or_else(|| cell.get("all"))) {
            return candidate(value, 2, tables::BORDER_COLOR);
        }
        let aliases = if outside[side] {
            [name, "outside", "all", ""]
        } else if side.is_multiple_of(2) {
            ["insideH", "inside_h", "inside", "all"]
        } else {
            ["insideV", "inside_v", "inside", "all"]
        };
        if let Some(value) = aliases.iter().find_map(|name| borders.get(*name)) {
            return candidate(value, 1, tables::BORDER_COLOR);
        }
        if use_defaults {
            Candidate {
                specified: false,
                priority: 0,
                weight: 1,
                width: 0.5,
                color: if outside[side] {
                    tables::BORDER_COLOR
                } else {
                    tables::INSIDE_BORDER_COLOR
                }
                .into(),
                style: "single".into(),
            }
        } else {
            Candidate::default()
        }
    })
}
fn winner<'candidate>(
    preferred: &'candidate Candidate,
    alternate: &'candidate Candidate,
) -> &'candidate Candidate {
    if !preferred.specified && preferred.width <= 0.0 {
        return alternate;
    }
    if !alternate.specified && alternate.width <= 0.0 {
        return preferred;
    }
    if preferred.priority != alternate.priority {
        return if alternate.priority > preferred.priority {
            alternate
        } else {
            preferred
        };
    }
    if alternate.width != preferred.width {
        return if alternate.width > preferred.width {
            alternate
        } else {
            preferred
        };
    }
    if alternate.weight != preferred.weight {
        return if alternate.weight > preferred.weight {
            alternate
        } else {
            preferred
        };
    }
    fn brightness(color: &str) -> f64 {
        u32::from_str_radix(color, 16)
            .map(|value| {
                0.299 * ((value >> 16) & 255) as f64
                    + 0.587 * ((value >> 8) & 255) as f64
                    + 0.114 * (value & 255) as f64
            })
            .unwrap_or(0.0)
    }
    if brightness(&alternate.color) < brightness(&preferred.color) {
        alternate
    } else {
        preferred
    }
}
pub(super) fn add_row_heights(plan: &mut TablePlan, grid: &tables::TableGrid) {
    let borders: BTreeMap<_, _> = plan
        .rows
        .iter()
        .enumerate()
        .flat_map(|(row, cells)| {
            cells
                .cells
                .iter()
                .map(move |cell| ((row, cell.column), cell.borders.clone()))
        })
        .collect();
    for (row_index, row) in plan.rows.iter_mut().enumerate() {
        if matches!(row.authored_height, Some((_, true))) {
            continue;
        }
        let mut width: f64 = 0.0;
        for column in 0..grid.column_count {
            let above = grid.rows[row_index]
                .get(column)
                .and_then(Option::as_ref)
                .map(|cell| (cell.origin_row, cell.origin_column));
            let below = grid
                .rows
                .get(row_index + 1)
                .and_then(|row| row.get(column))
                .and_then(Option::as_ref)
                .map(|cell| (cell.origin_row, cell.origin_column));
            if above == below {
                continue;
            }
            let empty = Candidate::default();
            let above = above
                .and_then(|origin| borders.get(&origin))
                .map(|borders| &borders[2])
                .unwrap_or(&empty);
            let below = below
                .and_then(|origin| borders.get(&origin))
                .map(|borders| &borders[0])
                .unwrap_or(&empty);
            width = width.max(winner(above, below).width);
        }
        row.height += width;
    }
}
type EdgeGroups = BTreeMap<(usize, bool, i64), Vec<(f64, f64, Candidate)>>;
#[derive(Default)]
pub(super) struct Collector {
    segments: EdgeGroups,
    /// The feet of the areas that the table has left before its end, each with
    /// the page, the edge and the border that closes the table there.
    closed: Vec<(usize, i64, Candidate)>,
}
fn edge_key(position: f64) -> i64 {
    (position * 1000.0).round() as i64
}
impl Collector {
    /// Closes the table at the foot of an area that it leaves: Word draws the
    /// bottom border of the table beneath the last row there, in place of the
    /// border of that row.
    pub fn close(&mut self, page: usize, edge: f64, border: &Candidate) {
        self.closed.push((page, edge_key(edge), border.clone()));
    }
    pub fn cell(
        &mut self,
        page: usize,
        bounds: [f64; 4],
        borders: &[Candidate; 4],
        first: bool,
        last: bool,
    ) {
        let [left, top, width, height] = bounds;
        for (side, horizontal, fixed, start, end, include) in [
            (0, true, top, left, left + width, first),
            (2, true, top + height, left, left + width, last),
            (3, false, left, top, top + height, true),
            (1, false, left + width, top, top + height, true),
        ] {
            if include && end - start > 0.01 {
                self.segments
                    .entry((page, !horizontal, edge_key(fixed)))
                    .or_default()
                    .push((start, end, borders[side].clone()));
            }
        }
    }
    pub fn append(mut self, pages: &mut [super::super::TextPage]) {
        for (page, edge, border) in std::mem::take(&mut self.closed) {
            let Some(mut segments) = self.segments.remove(&(page, false, edge)) else {
                continue;
            };
            let own = segments
                .iter()
                .map(|(_, _, candidate)| candidate.width)
                .fold(0.0, f64::max);
            // The closing border begins where the border of the row began.
            let excess = border.width - own;
            if excess > 0.0 {
                for (_, _, candidate) in &mut segments {
                    *candidate = border.clone();
                }
            }
            self.segments
                .entry((page, false, edge + edge_key(excess.max(0.0))))
                .or_default()
                .extend(segments);
        }
        let crossing = Crossing(&self.segments);
        for ((page, vertical, fixed), segments) in &self.segments {
            let (page, vertical, fixed) = (*page, *vertical, *fixed);
            let mut points: Vec<f64> = segments
                .iter()
                .flat_map(|(start, end, _)| [*start, *end])
                .collect();
            points.sort_by(f64::total_cmp);
            points.dedup_by(|left, right| (*left - *right).abs() <= 0.01);
            let mut resolved: Vec<(f64, f64, Candidate)> = Vec::new();
            for endpoints in points.windows(2) {
                let middle = (endpoints[0] + endpoints[1]) / 2.0;
                let mut selected = Candidate::default();
                for (start, end, candidate) in segments {
                    if middle > *start - 0.01 && middle < *end + 0.01 {
                        selected = winner(&selected, candidate).clone();
                    }
                }
                if selected.width <= 0.0 {
                    continue;
                }
                if let Some((_, end, previous)) = resolved.last_mut()
                    && *end == endpoints[0]
                    && previous.width == selected.width
                    && previous.color == selected.color
                    && previous.style == selected.style
                    && border_lines::count(&selected.style) == 1
                {
                    *end = endpoints[1];
                } else {
                    resolved.push((endpoints[0], endpoints[1], selected));
                }
            }
            for (start, end, candidate) in resolved {
                // A row ends with the border beneath it, and the table begins
                // with its top border, so a horizontal border lies wholly above
                // the edge it belongs to; a vertical border straddles its edge.
                let center =
                    fixed as f64 / 1000.0 - if vertical { 0.0 } else { candidate.width / 2.0 };
                let band = [center, candidate.width / 2.0];
                let count = border_lines::count(&candidate.style);
                let line = candidate.width / (2 * count - 1) as f64;
                for index in 0..count {
                    // The distance of the line from the middle of the border.
                    let aside = (2.0 * index as f64 - (count - 1) as f64) * line;
                    let [start, end] = [(start, 1.0), (end, -1.0)].map(|(node, inward)| {
                        crossing.end((page, vertical), node, band, aside, inward)
                    });
                    let place = |along: f64| {
                        if vertical {
                            [center + aside, along]
                        } else {
                            [along, center + aside]
                        }
                    };
                    BorderLine {
                        role: RuleRole::TableBorder,
                        style: &candidate.style,
                        width: line,
                        color: &candidate.color,
                        start: place(start),
                        end: place(end),
                    }
                    .paint(&mut pages[page].operations);
                }
            }
        }
    }
}

/// Finds where the lines of a border of several end at the borders that cross it.
struct Crossing<'segments>(&'segments EdgeGroups);

impl Crossing<'_> {
    /// Returns the end of a line `aside` of the middle of its border at the node
    /// where another border crosses it. The lines of a cell meet in its corner, and
    /// the outermost meet beyond the node. The band of the border is given by its
    /// middle and half its width, and `inward` is the way into the border.
    fn end(
        &self,
        (page, vertical): (usize, bool),
        node: f64,
        [center, half]: [f64; 2],
        aside: f64,
        inward: f64,
    ) -> f64 {
        let beside = |sign: f64| {
            let group = self.0.get(&(page, !vertical, edge_key(node)))?;
            let near = center + sign * (half + 0.5);
            let covers = |(start, end, candidate): &&(f64, f64, Candidate)| {
                *start < near && near < *end && border_lines::count(&candidate.style) > 1
            };
            group.iter().find(covers).map(|(_, _, candidate)| candidate)
        };
        let side = if aside < 0.0 { -1.0 } else { 1.0 };
        let (own, other) = (beside(side), beside(-side));
        let Some(border) = own.or(other) else {
            return node;
        };
        let line = border.width / (2 * border_lines::count(&border.style) - 1) as f64;
        let middle = node - if vertical { border.width / 2.0 } else { 0.0 };
        let way = if own.is_some() { inward } else { -inward };
        // The corner of the two lines includes the width of the crossing one.
        middle + way * aside.abs() - inward * line / 2.0
    }
}
