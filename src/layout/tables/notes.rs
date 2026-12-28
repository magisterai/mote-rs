//! The footnotes of the rows of a table, for which each page keeps room below the
//! rows that it holds.
use super::{
    CellPlan, RowPlan, TablePlan,
    pagination::{self, Slice, Window},
};
use crate::layout::{
    PageGeometry, TextPage,
    blocks::Block,
    notes::NoteLayout,
    tolerances::{FIT_TOLERANCE, TABLE_POSITION_TOLERANCE},
};
use std::ops::Range;

/// The least by which the room of a page is reduced to leave out one more line.
const REDUCTION: f64 = 0.01;

/// The pages from that on which a group of rows begins.
#[derive(Clone, Copy)]
pub(super) struct Pages<'scope> {
    pub notes: &'scope NoteLayout,
    pub pages: &'scope [TextPage],
    pub geometry: PageGeometry,
    pub first: usize,
}
impl Pages<'_> {
    /// The height that further notes take from the body of a page.
    pub fn height(&self, frame: usize, numbers: &[usize]) -> f64 {
        let page = self.first + frame;
        self.notes
            .further_height(page, numbers, self.pages, self.geometry)
    }

    /// Divides rows so that each page has room for the notes of what it holds. The
    /// last of the available heights is that of every further page.
    pub fn plan(
        &self,
        table: &TablePlan,
        rows: Range<usize>,
        headers: usize,
        full: &[f64],
    ) -> Option<Vec<Slice>> {
        let mut available = full.to_vec();
        let mut frame = 0;
        loop {
            while available.len() < frame + 2 {
                available.push(*full.last()?);
            }
            let whole = full[frame.min(full.len() - 1)];
            let is_reduced = available[frame] < whole;
            let slices = pagination::plan(table, rows.start, rows.end, headers, &available);
            let is_empty = |slices: &Vec<Slice>| slices.iter().all(|slice| slice.frame != frame);
            // A line that no page holds together with its note stands all the same.
            if frame > 0 && is_reduced && slices.as_ref().is_none_or(is_empty) {
                available[frame] = whole;
                frame += 1;
                continue;
            }
            let slices = slices?;
            if frame > slices.last()?.frame {
                return Some(slices);
            }
            let held = || slices.iter().filter(|slice| slice.frame == frame);
            let height: f64 = held().map(|slice| slice.height).sum();
            let numbers: Vec<_> = held()
                .flat_map(|slice| slice_numbers(table, slice))
                .collect();
            let taken = self.height(frame, &numbers);
            if taken > 0.0 && height + taken > whole + FIT_TOLERANCE {
                available[frame] = height - REDUCTION;
            } else {
                frame += 1;
            }
        }
    }
}

/// The numbers of the notes to which some rows refer.
pub(super) fn row_numbers(rows: &[RowPlan]) -> Vec<usize> {
    let mut numbers = Vec::new();
    for cell in rows.iter().flat_map(|row| &row.cells) {
        collect(cell, 0.0, &(f64::MIN..f64::MAX), &mut numbers);
    }
    numbers
}

/// The numbers of the notes to which the part of a row on one page refers.
pub(super) fn slice_numbers(table: &TablePlan, slice: &Slice) -> Vec<usize> {
    let mut numbers = Vec::new();
    let mut note = |cell: &CellPlan, window: &Window| {
        let end = window.offset + window.height - TABLE_POSITION_TOLERANCE;
        collect(
            cell,
            0.0,
            &(window.offset - TABLE_POSITION_TOLERANCE..end),
            &mut numbers,
        );
    };
    for span in &slice.spans {
        note(&table.rows[span.row].cells[span.cell], &span.window);
    }
    let cells = table.rows[slice.row].cells.iter().zip(&slice.cells);
    for (cell, window) in cells.filter(|(cell, _)| cell.row_span == 1) {
        note(cell, window);
    }
    numbers
}

/// Collects the notes of the lines of a cell that begin within a range of heights.
fn collect(cell: &CellPlan, top: f64, range: &Range<f64>, numbers: &mut Vec<usize>) {
    for (block, content_top) in cell.blocks.iter().zip(&cell.content_tops) {
        let mut top = top + cell.margins[0] + content_top;
        match block {
            Block::Paragraph(paragraph) => {
                for line in &paragraph.text.lines {
                    if range.contains(&top) {
                        let fragments = line.fragments.iter();
                        numbers.extend(fragments.filter_map(|fragment| fragment.footnote_number));
                    }
                    top += line.height;
                }
            }
            Block::Table(table) => {
                for row in &table.rows {
                    for cell in &row.cells {
                        collect(cell, top, range, numbers);
                    }
                    top += row.height;
                }
            }
            _ => {}
        }
    }
}
