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
/// Adds to each row the room for the border below it. Word makes room for the top
/// border of the row that follows and for the bottom border of the last row, and
/// draws a wider bottom border of any other row into the row that follows.
pub(super) fn add_row_heights(plan: &mut TablePlan) {
    for index in 0..plan.rows.len() {
        let border = match plan.rows.get(index + 1) {
            Some(next) => next.widest_border(0),
            None => plan
                .rows
                .iter()
                .enumerate()
                .flat_map(|(row, plan)| plan.cells.iter().map(move |cell| (row, cell)))
                .filter(|(row, cell)| row + cell.row_span > index)
                .map(|(_, cell)| cell.borders[2].width)
                .fold(0.0, f64::max),
        };
        if matches!(plan.rows[index].authored_height, Some((_, true))) {
            continue;
        }
        plan.rows[index].height += border;
        for (first, row) in plan.rows[..=index].iter_mut().enumerate() {
            let ending = row.cells.iter_mut();
            for cell in ending.filter(|cell| first + cell.row_span == index + 1) {
                cell.border_below = border;
            }
        }
    }
}
/// The border of a cell along an edge of the table.
struct Segment {
    start: f64,
    end: f64,
    /// The side of the cell: 0 for the top, and on clockwise.
    side: usize,
    border: Candidate,
}
type EdgeGroups = BTreeMap<(usize, bool, i64), Vec<Segment>>;
fn widest<'segment>(segments: impl Iterator<Item = &'segment Segment>) -> f64 {
    segments
        .map(|segment| segment.border.width)
        .fold(0.0, f64::max)
}
/// Whether an edge has cells on one side alone.
fn is_outer(segments: &[Segment]) -> bool {
    segments
        .iter()
        .all(|segment| segment.side == segments[0].side)
}
#[derive(Default)]
pub(super) struct Collector {
    segments: EdgeGroups,
    /// The room that the rows made for the border at the foot of an area, by page and
    /// edge.
    rooms: BTreeMap<(usize, i64), f64>,
}
fn edge_key(position: f64) -> i64 {
    (position * 1000.0).round() as i64
}
impl Collector {
    /// Closes the table at the foot of an area that it leaves: Word draws the
    /// bottom border of the table beneath the last row there, in place of the
    /// border of that row. A whole row made `room` for the border below it.
    pub fn close(&mut self, page: usize, edge: f64, border: &Candidate, room: Option<f64>) {
        let edge = edge_key(edge);
        let Some(segments) = self.segments.get_mut(&(page, false, edge)) else {
            return;
        };
        if let Some(room) = room {
            self.rooms.insert((page, edge), room);
        }
        let own = widest(segments.iter());
        self.rooms.entry((page, edge)).or_insert(own);
        if border.width > own {
            for segment in segments {
                segment.border = border.clone();
            }
        }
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
                    .push(Segment {
                        start,
                        end,
                        side,
                        border: borders[side].clone(),
                    });
            }
        }
    }
    /// The top of the border along a horizontal edge. The rows make room above the
    /// edge for the top border of the row below it, or for the last border of all.
    fn border_top(&self, page: usize, edge: i64, segments: &[Segment]) -> f64 {
        let room = self.rooms.get(&(page, edge)).copied().unwrap_or_else(|| {
            let is_top = |segment: &&Segment| segment.side == 0;
            if segments.iter().any(|segment| is_top(&segment)) {
                widest(segments.iter().filter(is_top))
            } else {
                widest(segments.iter())
            }
        });
        edge as f64 / 1000.0 - room
    }
    /// How far the first and the last border of the table reach beyond a corner.
    fn beyond(&self, page: usize, node: f64) -> f64 {
        let crossing = self.segments.get(&(page, true, edge_key(node)));
        crossing
            .filter(|segments| is_outer(segments))
            .map_or(0.0, |segments| widest(segments.iter()) / 2.0)
    }
    pub fn append(self, pages: &mut [super::super::TextPage]) {
        // Word draws a border across those that are no wider, the sides of the table
        // over the borders between its cells, and its first and last border over all.
        let mut lines = Vec::new();
        for ((page, vertical, fixed), segments) in &self.segments {
            let (page, vertical, fixed) = (*page, *vertical, *fixed);
            let mut points: Vec<f64> = segments
                .iter()
                .flat_map(|segment| [segment.start, segment.end])
                .collect();
            points.sort_by(f64::total_cmp);
            points.dedup_by(|left, right| (*left - *right).abs() <= 0.01);
            let mut resolved: Vec<(f64, f64, Candidate)> = Vec::new();
            for endpoints in points.windows(2) {
                let middle = (endpoints[0] + endpoints[1]) / 2.0;
                let mut selected = Candidate::default();
                for segment in segments {
                    if middle > segment.start - 0.01 && middle < segment.end + 0.01 {
                        selected = winner(&selected, &segment.border).clone();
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
            let is_outer = is_outer(segments);
            let layer = match (is_outer, vertical) {
                (false, _) => 0,
                (true, true) => 1,
                (true, false) => 2,
            };
            for (start, end, border) in resolved {
                let center = if vertical {
                    fixed as f64 / 1000.0
                } else {
                    self.border_top(page, fixed, segments) + border.width / 2.0
                };
                let count = border_lines::count(&border.style);
                let [mut start, mut end] = [start, end];
                if is_outer && !vertical && count == 1 {
                    start -= self.beyond(page, start);
                    end += self.beyond(page, end);
                }
                lines.push((
                    (layer, edge_key(border.width), !vertical),
                    page,
                    center,
                    [start, end],
                    border,
                ));
            }
        }
        lines.sort_by_key(|(order, page, ..)| (*page, *order));
        for ((_, _, horizontal), page, center, ends, border) in lines {
            let vertical = !horizontal;
            let band = [center, border.width / 2.0];
            let count = border_lines::count(&border.style);
            let line = border.width / (2 * count - 1) as f64;
            for index in 0..count {
                // The distance of the line from the middle of the border.
                let aside = (2.0 * index as f64 - (count - 1) as f64) * line;
                let [start, end] = [(ends[0], 1.0), (ends[1], -1.0)].map(|(node, inward)| {
                    Crossing(&self).end((page, vertical), node, band, aside, inward)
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
                    style: &border.style,
                    width: line,
                    color: &border.color,
                    start: place(start),
                    end: place(end),
                }
                .paint(&mut pages[page].operations);
            }
        }
    }
}

/// Finds where the lines of a border of several end at the borders that cross it.
struct Crossing<'collector>(&'collector Collector);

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
            let group = self.0.segments.get(&(page, !vertical, edge_key(node)))?;
            let near = center + sign * (half + 0.5);
            let covers = |segment: &&Segment| {
                let is_several = border_lines::count(&segment.border.style) > 1;
                segment.start < near && near < segment.end && is_several
            };
            let segment = group.iter().find(covers)?;
            Some((&segment.border, group))
        };
        let side = if aside < 0.0 { -1.0 } else { 1.0 };
        let (own, other) = (beside(side), beside(-side));
        let Some((border, group)) = own.or(other) else {
            return node;
        };
        let line = border.width / (2 * border_lines::count(&border.style) - 1) as f64;
        let middle = if vertical {
            self.0.border_top(page, edge_key(node), group) + border.width / 2.0
        } else {
            node
        };
        let way = if own.is_some() { inward } else { -inward };
        // The corner of the two lines includes the width of the crossing one.
        middle + way * aside.abs() - inward * line / 2.0
    }
}
