//! Paint note stories into the same ordered page plan as body content.
use super::{NoteLayout, NoteLine};
use crate::layout::{
    FlowCursor, LayoutError, PageGeometry, PageOperation, Part, PlacedTextLine, Role, Rule,
    RuleRole, TextPage,
};
use crate::layout::{
    columns::ColumnSeparators,
    document::{ensure_space, next_area, page_content_bottom, pass_block},
    spacing::collapsed_spacing,
    tolerances::FIT_TOLERANCE,
};

impl NoteLayout {
    fn endnote_continuation_bottom(&self, geometry: PageGeometry, page: usize) -> f64 {
        // Pagination repeats with the discovered total, so future-page estimates
        // are replaced by their own resolved footer measurements on the next pass.
        let height = self
            .endnote_footer_heights
            .get(page - 1)
            .or_else(|| self.endnote_footer_heights.last())
            .copied()
            .unwrap_or(0.0);
        geometry.height - geometry.footer_space - height
    }
    pub(in crate::layout) fn paint_footnotes(
        &self,
        pages: &mut [TextPage],
        geometry: PageGeometry,
    ) {
        for (number, notes) in &self.pages {
            let page = &mut pages[number - 1];
            let mut top = page
                .geometry
                .unwrap_or(geometry.on_page(*number))
                .content_bottom()
                - self.stack_height(notes);
            let first = &self.footnotes[notes[0] - 1];
            let further = self.separator_height(first.before) - self.separator_band;
            separator(
                page,
                first.left,
                top - further - self.separator_rise,
                first.width.min(144.0),
            );
            let mut after: Option<f64> = None;
            for number in notes {
                let note = &self.footnotes[number - 1];
                top += after.map_or(0.0, |after| collapsed_spacing(after, note.before));
                after = Some(note.after);
                let parts = note_parts();
                for NoteLine { line, gap } in &note.lines {
                    top += gap;
                    let mut line = line.clone();
                    line.translate(note.left, top);
                    top += line.height;
                    let top = top - line.height;
                    page.within(&parts, |page| page.push_line(PlacedTextLine { top, line }));
                }
            }
        }
    }
    pub(in crate::layout) fn place_endnotes(
        &self,
        pages: &mut Vec<TextPage>,
        cursor: &mut FlowCursor,
        columns: &mut ColumnSeparators,
        geometry: PageGeometry,
        pending_spacing: f64,
        warnings: &mut Vec<String>,
    ) -> Result<(), LayoutError> {
        if self.endnotes.is_empty() {
            return Ok(());
        }
        let width = geometry.width - geometry.margin_left - geometry.margin_right;
        let first_height = self.endnotes[0]
            .lines
            .first()
            .map(|line| line.line.height)
            .unwrap_or(0.0);
        // Word keeps the space before the first endnote beside that of the separator.
        let first_band = self.separator_band + self.endnotes[0].before;
        let required = first_band + first_height;
        if pending_spacing > 0.0 {
            let previous = *cursor;
            if cursor.y + pending_spacing + required
                > page_content_bottom(pages, geometry, None, cursor.page_number) + FIT_TOLERANCE
            {
                next_area(cursor, pages, columns, geometry);
            }
            cursor.add_leading(&previous, pending_spacing);
        }
        ensure_space(cursor, pages, columns, geometry, None, required);
        separator(
            &mut pages[cursor.page_number - 1],
            geometry.margin_left,
            cursor.y + self.separator_band - self.separator_rise,
            width.min(144.0),
        );
        cursor.y += first_band;
        let mut continuation = false;
        for (index, note) in self.endnotes.iter().enumerate() {
            let mut leading = if index == 0 {
                0.0
            } else {
                collapsed_spacing(self.endnotes[index - 1].after, note.before)
            };
            let parts = note_parts();
            for NoteLine { line, gap } in &note.lines {
                leading += gap;
                let ordinary_bottom = if continuation {
                    self.endnote_continuation_bottom(geometry, cursor.page_number)
                } else {
                    geometry.on_page(cursor.page_number).content_bottom()
                };
                let bottom = pages[cursor.page_number - 1]
                    .note_body_bottom
                    .map_or(ordinary_bottom, |bottom| bottom.min(ordinary_bottom));
                if cursor.y + leading + line.height > bottom + FIT_TOLERANCE {
                    let available = self
                        .endnote_continuation_bottom(geometry, cursor.page_number + 1)
                        - geometry.on_page(cursor.page_number + 1).margin_top
                        - self.separator_band;
                    if line.height > available + FIT_TOLERANCE {
                        warnings.push(
                            "native oversized endnote line exceeds its continuation page".into(),
                        );
                    }
                    next_area(cursor, pages, columns, geometry);
                    continuation = true;
                    separator(
                        &mut pages[cursor.page_number - 1],
                        geometry.margin_left,
                        cursor.y + self.separator_band - self.separator_rise,
                        width,
                    );
                    cursor.y += self.separator_band;
                    leading = 0.0;
                }
                cursor.y += leading;
                leading = 0.0;
                let mut line = line.clone();
                line.translate(geometry.margin_left, cursor.y);
                let placed = PlacedTextLine {
                    top: cursor.y,
                    line: line.clone(),
                };
                pages[cursor.page_number - 1].within(&parts, |page| page.push_line(placed));
                pass_block(cursor, columns, geometry, line.height);
            }
        }
        Ok(())
    }
}
fn note_parts() -> [std::sync::Arc<Part>; 2] {
    [Role::Note, Role::Paragraph].map(Part::of)
}
fn separator(page: &mut TextPage, left: f64, top: f64, width: f64) {
    page.operations.push(PageOperation::Rule(Rule {
        role: RuleRole::NoteSeparator,
        start: [left, top],
        end: [left + width, top],
        width: 0.5,
        color: "111827".into(),
    }));
}
