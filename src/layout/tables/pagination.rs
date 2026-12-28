//! Line-safe row fragments. Each cell advances independently within a shared physical row.
use super::super::tolerances::{FIT_TOLERANCE, TABLE_POSITION_TOLERANCE};
use super::*;
#[derive(Clone, Copy, Default)]
pub(super) struct Window {
    pub offset: f64,
    pub height: f64,
    pub inset: f64,
    pub alignment: f64,
    pub top_aligned: bool,
}
pub(super) struct Slice {
    pub row: usize,
    pub frame: usize,
    pub offset: f64,
    pub height: f64,
    pub cells: Vec<Window>,
    pub spans: Vec<SpanSlice>,
}
pub(super) struct SpanSlice {
    pub row: usize,
    pub cell: usize,
    pub height: f64,
    pub window: Window,
    pub first: bool,
}
#[derive(Clone, Copy)]
struct Segment {
    top: f64,
    bottom: f64,
    break_after: bool,
    /// The space after a paragraph below its last line.
    space_after: f64,
}
fn segments(cell: &CellPlan) -> Vec<Segment> {
    let mut output = Vec::new();
    for (index, block) in cell.blocks.iter().enumerate() {
        let mut top = cell.content_tops[index];
        let final_block = index + 1 == cell.blocks.len();
        match block {
            Block::Paragraph(paragraph) => {
                let count = paragraph.text.lines.len();
                let style = &paragraph.text.style;
                for (index, line) in paragraph.text.lines.iter().enumerate() {
                    let break_after = if index + 1 == count {
                        final_block || !style.keep_with_next
                    } else {
                        !style.keep_together
                            && (!style.widow_control || (index >= 1 && count - index > 2))
                    };
                    output.push(Segment {
                        top,
                        bottom: top + line.height,
                        break_after,
                        space_after: if index + 1 == count {
                            style.spacing_after
                        } else {
                            0.0
                        },
                    });
                    top += line.height;
                }
            }
            Block::Table(table) => {
                let mut row = 0;
                while row < table.rows.len() {
                    let end = block_end(table, row);
                    let height: f64 = table.rows[row..end].iter().map(|row| row.height).sum();
                    output.push(Segment {
                        top,
                        bottom: top + height,
                        break_after: true,
                        space_after: 0.0,
                    });
                    top += height;
                    row = end;
                }
            }
            _ => output.push(Segment {
                top,
                bottom: top + cells::block_geometry(block).0,
                break_after: true,
                space_after: 0.0,
            }),
        }
    }
    output
}
/// Returns the top border of the row of a nested table at which a cell resumes
/// on a new page, which Word sets above that row as above the first row.
fn resumed_border(cell: &CellPlan, resumed_at: f64) -> f64 {
    for (index, block) in cell.blocks.iter().enumerate() {
        let Block::Table(table) = block else {
            continue;
        };
        let mut top = cell.margins[0] + cell.content_tops[index];
        let mut row = 0;
        while row < table.rows.len() {
            if row > 0 && (top - resumed_at).abs() <= TABLE_POSITION_TOLERANCE {
                return table.row_top_border(row);
            }
            let end = block_end(table, row);
            top += table.rows[row..end]
                .iter()
                .map(|row| row.height)
                .sum::<f64>();
            row = end;
        }
    }
    0.0
}
pub(super) fn content_top(cell: &CellPlan, height: f64, force_top: bool) -> f64 {
    if force_top {
        return cell.margins[0];
    }
    let height = height - cell.border_below;
    match property_values::text(&cell.attributes, "vertical_alignment").as_str() {
        "center" | "middle" => {
            let room = height - cell.margins[0] - cell.margins[2] - cell.content_height;
            cell.margins[0] + (room / 2.0).max(0.0)
        }
        "bottom" => height - cell.content_height - cell.margins[2],
        _ => cell.margins[0],
    }
}
fn break_allowed(cell: &CellPlan, height: f64, cut: f64) -> bool {
    let offset = content_top(cell, height, false);
    let mut previous = None;
    let mut following = false;
    for segment in segments(cell) {
        let top = offset + segment.top;
        let bottom = offset + segment.bottom;
        if cut > top + TABLE_POSITION_TOLERANCE && cut < bottom - TABLE_POSITION_TOLERANCE {
            return false;
        }
        if bottom <= cut + TABLE_POSITION_TOLERANCE {
            previous = Some(segment.break_after);
        } else {
            following = true;
        }
    }
    !following || previous.unwrap_or(true)
}
fn offsets(cell: &CellPlan, row_height: f64) -> (Vec<f64>, f64) {
    let segments = segments(cell);
    // Word leaves the space after a paragraph behind, for which the area must
    // have room, and takes along what the space before the next one has beyond it.
    let mut offsets: Vec<f64> = segments
        .windows(2)
        .filter(|pair| pair[0].break_after)
        .map(|pair| (pair[0].bottom + pair[0].space_after).min(pair[1].top))
        .map(|offset| (cell.margins[0] + offset).max(0.0).min(row_height))
        .filter(|offset| *offset > TABLE_POSITION_TOLERANCE)
        .collect();
    let end = (cell.margins[0] + cell.content_height + cell.margins[2] + 0.5)
        .max(0.0)
        .min(row_height);
    if end > TABLE_POSITION_TOLERANCE {
        offsets.push(end);
    }
    offsets.sort_by(f64::total_cmp);
    offsets.dedup_by(|left, right| (*left - *right).abs() <= TABLE_POSITION_TOLERANCE);
    (offsets, end)
}
fn capacity(available: &[f64], frame: usize) -> f64 {
    available[frame.min(available.len() - 1)].max(0.0)
}
fn remaining_frames(available: &[f64], frame: usize, remaining: f64) -> Vec<f64> {
    let mut output = vec![remaining.max(0.0)];
    output.extend_from_slice(&available[(frame + 1).min(available.len())..]);
    if output.len() == 1 {
        output.push(capacity(available, frame + 1));
    }
    output
}
fn row_slices(row: &RowPlan, row_index: usize, available: &[f64]) -> Option<Vec<Slice>> {
    let ordinary: Vec<_> = row
        .cells
        .iter()
        .enumerate()
        .filter(|(_, cell)| cell.row_span == 1)
        .collect();
    if ordinary.is_empty()
        || ordinary.iter().any(|(_, cell)| {
            cells::points(cell.attributes.get("height")).unwrap_or(0.0) > TABLE_POSITION_TOLERANCE
        })
    {
        return None;
    }
    let plans: Vec<_> = ordinary
        .iter()
        .map(|(_, cell)| offsets(cell, row.height))
        .collect();
    let mut cursors = vec![0.0; ordinary.len()];
    let mut output: Vec<Slice> = Vec::new();
    let mut frame = 0;
    let mut physical = 0.0;
    while plans
        .iter()
        .zip(&cursors)
        .any(|((_, end), cursor)| end - cursor > TABLE_POSITION_TOLERANCE)
    {
        let available_height = capacity(available, frame);
        if output.is_empty() && row.height <= available_height + FIT_TOLERANCE {
            return Some(vec![Slice {
                row: row_index,
                frame,
                offset: 0.0,
                height: row.height,
                cells: row
                    .cells
                    .iter()
                    .map(|_| Window {
                        height: row.height,
                        alignment: row.height,
                        ..Default::default()
                    })
                    .collect(),
                spans: Vec::new(),
            }]);
        }
        // Word begins a row of a least height in an area only if the area
        // holds that height within the margins of the cells.
        let margins = ordinary
            .iter()
            .map(|(_, cell)| cell.margins[0] + cell.margins[2])
            .fold(0.0, f64::max);
        if output.is_empty()
            && let Some((least, false)) = row.authored_height
            && (least + margins).min(row.height) > available_height + FIT_TOLERANCE
        {
            if frame < available.len() - 1 {
                frame += 1;
                continue;
            }
            return None;
        }
        let mut windows = vec![Window::default(); row.cells.len()];
        let mut next = cursors.clone();
        let mut height: f64 = 0.0;
        let mut blocked = false;
        for (index, ((column, cell), (offsets, end))) in ordinary.iter().zip(&plans).enumerate() {
            let cursor = cursors[index];
            if end - cursor <= TABLE_POSITION_TOLERANCE {
                continue;
            }
            let inset = if cursor > TABLE_POSITION_TOLERANCE {
                cell.margins[0].max(0.0) + resumed_border(cell, cursor)
            } else {
                0.0
            };
            let mut cut = cursor;
            let mut required = 0.0;
            for candidate in offsets {
                if *candidate <= cursor + TABLE_POSITION_TOLERANCE {
                    continue;
                }
                let candidate_height = candidate - cursor
                    + inset
                    + if *candidate < end - TABLE_POSITION_TOLERANCE {
                        cell.margins[2] + 0.5
                    } else {
                        0.0
                    };
                if candidate_height > available_height + FIT_TOLERANCE {
                    break;
                }
                cut = *candidate;
                required = candidate_height;
            }
            if cut <= cursor + TABLE_POSITION_TOLERANCE {
                blocked = true;
                continue;
            }
            windows[*column] = Window {
                offset: cursor,
                height: cut - cursor,
                inset,
                ..Default::default()
            };
            next[index] = cut;
            height = height.max(required);
        }
        if blocked || height <= TABLE_POSITION_TOLERANCE {
            if frame < available.len() - 1 {
                frame += 1;
                continue;
            }
            return None;
        }
        output.push(Slice {
            row: row_index,
            frame,
            offset: physical,
            height,
            cells: windows,
            spans: Vec::new(),
        });
        physical += height;
        cursors = next;
        frame += 1;
    }
    if let Some(first) = output.first() {
        let alignment = first.height;
        let counts: Vec<_> = (0..row.cells.len())
            .map(|index| {
                output
                    .iter()
                    .filter(|slice| slice.cells[index].height > TABLE_POSITION_TOLERANCE)
                    .count()
            })
            .collect();
        for slice in &mut output {
            for (index, window) in slice.cells.iter_mut().enumerate() {
                if window.height <= TABLE_POSITION_TOLERANCE {
                    continue;
                }
                window.alignment = alignment;
                window.top_aligned = counts[index] > 1;
                if counts[index] == 1 {
                    window.height = alignment;
                }
            }
        }
    }
    Some(output)
}
pub(super) fn block_end(table: &TablePlan, start: usize) -> usize {
    let mut end = start + 1;
    let mut scan = start;
    while scan < end {
        for cell in &table.rows[scan].cells {
            end = end.max(scan + cell.row_span);
        }
        scan += 1;
    }
    end
}
/// Returns whether a row may be divided between two areas. Word divides no
/// row of exact height.
fn divisible(row: &RowPlan) -> bool {
    !row.cant_split && !matches!(row.authored_height, Some((_, true)))
}
pub(super) fn plan(
    table: &TablePlan,
    start: usize,
    end: usize,
    headers: usize,
    available: &[f64],
) -> Option<Vec<Slice>> {
    if end == start + 1 {
        if start < headers || !divisible(&table.rows[start]) {
            return None;
        }
        return row_slices(&table.rows[start], start, available);
    }
    let mut output = Vec::new();
    let mut frame = 0;
    let mut remaining = capacity(available, 0);
    for row_index in start..end {
        let row = &table.rows[row_index];
        let slices = if !divisible(row) {
            None
        } else {
            row_slices(
                row,
                row_index,
                &remaining_frames(available, frame, remaining),
            )
        };
        if let Some(mut slices) = slices {
            let mut painted = 0.0;
            let initial_frame = frame;
            for slice in &mut slices {
                slice.frame += initial_frame;
                if frame != slice.frame {
                    frame = slice.frame;
                    remaining = capacity(available, frame);
                }
                remaining = (remaining - slice.height).max(0.0);
                painted += slice.height;
            }
            output.extend(slices);
            while row.height - painted > TABLE_POSITION_TOLERANCE {
                if remaining <= TABLE_POSITION_TOLERANCE {
                    frame += 1;
                    remaining = capacity(available, frame);
                }
                if remaining <= TABLE_POSITION_TOLERANCE {
                    return None;
                }
                let height = (row.height - painted).min(remaining);
                output.push(Slice {
                    row: row_index,
                    frame,
                    offset: painted,
                    height,
                    cells: vec![Window::default(); row.cells.len()],
                    spans: Vec::new(),
                });
                painted += height;
                remaining -= height;
            }
        } else {
            if row.height > remaining + FIT_TOLERANCE {
                if row.height > capacity(available, available.len() - 1) + FIT_TOLERANCE {
                    return None;
                }
                loop {
                    frame += 1;
                    remaining = capacity(available, frame);
                    if row.height <= remaining + FIT_TOLERANCE {
                        break;
                    }
                }
            }
            output.push(Slice {
                row: row_index,
                frame,
                offset: 0.0,
                height: row.height,
                cells: row
                    .cells
                    .iter()
                    .map(|cell| {
                        if cell.row_span == 1 {
                            Window {
                                height: row.height,
                                alignment: row.height,
                                ..Default::default()
                            }
                        } else {
                            Window::default()
                        }
                    })
                    .collect(),
                spans: Vec::new(),
            });
            remaining -= row.height;
        }
    }
    for row_index in start..end {
        for (cell_index, cell) in table.rows[row_index]
            .cells
            .iter()
            .enumerate()
            .filter(|(_, cell)| cell.row_span > 1)
        {
            let mut groups: Vec<(usize, usize, f64)> = Vec::new();
            for (index, slice) in output.iter().enumerate().filter(|(_, slice)| {
                slice.row >= row_index && slice.row < row_index + cell.row_span
            }) {
                if let Some((_, frame, height)) = groups.last_mut()
                    && *frame == slice.frame
                {
                    *height += slice.height;
                } else {
                    groups.push((index, slice.frame, slice.height));
                }
            }
            let alignment = groups.first()?.2;
            let top_aligned = cell.margins[0] + cell.content_height + cell.margins[2] + 0.5
                > alignment + FIT_TOLERANCE;
            let mut offset = 0.0;
            for (index, (slice, _, height)) in groups.iter().enumerate() {
                if index > 0 && !break_allowed(cell, alignment, offset) {
                    return None;
                }
                output[*slice].spans.push(SpanSlice {
                    row: row_index,
                    cell: cell_index,
                    height: *height,
                    window: Window {
                        offset,
                        height: *height,
                        alignment,
                        top_aligned,
                        ..Default::default()
                    },
                    first: index == 0,
                });
                offset += height;
            }
        }
    }
    Some(output)
}
