//! Reserve page-bottom note space at the first placed reference line.
use super::NoteLayout;
use crate::layout::{FlowCursor, LayoutError, LinePlacement, PageGeometry, TextPage};
use crate::layout::{
    blocks::PreparedParagraph,
    columns::ColumnSeparators,
    document::{
        LeadingSpace, ensure_space, fitting_height, has_notes, next_area, page_content_bottom,
        pass_block, place_leading,
    },
    painting::ParagraphPainting,
    sections::FlowBoundary,
    tolerances::{AREA_START_TOLERANCE, FIT_TOLERANCE},
};

pub(in crate::layout) struct FlowContext<'scope> {
    pub pages: &'scope mut Vec<TextPage>,
    pub cursor: &'scope mut FlowCursor,
    pub columns: &'scope mut ColumnSeparators,
    pub geometry: PageGeometry,
    pub boundary: Option<FlowBoundary>,
    pub warnings: &'scope mut Vec<String>,
}
impl NoteLayout {
    pub(in crate::layout) fn place_paragraph(
        &mut self,
        prepared: &PreparedParagraph,
        leading: f64,
        minimum: f64,
        context: FlowContext<'_>,
        painting: &mut ParagraphPainting,
    ) -> Result<(), LayoutError> {
        let FlowContext {
            pages,
            cursor,
            columns,
            geometry,
            boundary,
            warnings,
        } = context;
        let paragraph = &prepared.text;
        let height = fitting_height(&paragraph.lines);
        let numbers: Vec<_> = paragraph
            .lines
            .iter()
            .flat_map(|line| &line.fragments)
            .filter_map(|fragment| fragment.footnote_number)
            .collect();
        let candidate = self.joined(cursor.page_number, &numbers);
        if (minimum > 0.0
            || paragraph.lines.len() > 1
                && (paragraph.style.keep_together || paragraph.style.widow_control))
            && cursor.y + leading + height
                > self.body_bottom(&candidate, Self::foot(pages, cursor.page_number, geometry))
                    + FIT_TOLERANCE
        {
            warnings.push("native footnote reservation takes precedence over paragraph keep and widow/orphan preferences".into());
        }
        let first_height = paragraph.lines[0].height - paragraph.lines[0].trailing_space;
        if leading > 0.0 {
            place_leading(
                cursor,
                pages,
                columns,
                geometry,
                boundary,
                LeadingSpace {
                    height: leading,
                    fit_height: leading + first_height,
                },
            );
        }
        let available =
            page_content_bottom(pages, geometry, boundary, cursor.page_number) - cursor.current_top;
        let required =
            if paragraph.style.keep_together && leading + height <= available + FIT_TOLERANCE {
                minimum.max(height)
            } else {
                minimum
            };
        if required > 0.0 && cursor.y > cursor.current_top + AREA_START_TOLERANCE {
            ensure_space(cursor, pages, columns, geometry, boundary, required);
        }
        let last = paragraph.lines.len() - 1;
        for (index, line) in paragraph.lines.iter().enumerate() {
            let earliest = paragraph.not_before.get(index).copied().unwrap_or_default();
            while (cursor.page_number, cursor.column_index) < earliest {
                next_area(cursor, pages, columns, geometry);
            }
            // Word holds the whole line above the notes of a page, and the space
            // after the last line of a paragraph.
            let height_above_notes = line.height
                + if index == last {
                    paragraph.style.spacing_after
                } else {
                    0.0
                };
            let numbers: Vec<_> = line
                .fragments
                .iter()
                .filter_map(|fragment| fragment.footnote_number)
                .filter(|number| !self.assigned.contains(number))
                .collect();
            if numbers.is_empty() {
                ensure_space(
                    cursor,
                    pages,
                    columns,
                    geometry,
                    boundary,
                    if has_notes(pages, cursor.page_number) {
                        height_above_notes
                    } else {
                        line.height - line.trailing_space
                    },
                );
            } else {
                // The second attempt is always a fresh frame. An oversized note is
                // retained visibly with a warning rather than causing a retry loop.
                for attempt in 0..2 {
                    let candidate = self.joined(cursor.page_number, &numbers);
                    let foot = Self::foot(pages, cursor.page_number, geometry);
                    let bottom = self.body_bottom(&candidate, foot);
                    let fits = cursor.y + height_above_notes <= bottom + FIT_TOLERANCE;
                    let top = geometry.on_page(cursor.page_number).margin_top;
                    let fresh = cursor.y <= top + AREA_START_TOLERANCE;
                    if fits || fresh || attempt == 1 {
                        if !fits {
                            warnings.push("native oversized footnote exceeds its page-bottom reservation on a fresh page".into());
                        }
                        self.assign(cursor.page_number, &numbers, pages, geometry);
                        break;
                    }
                    next_area(cursor, pages, columns, geometry);
                }
            }
            let mut frame = paragraph.line_frame(index);
            frame.x += geometry.column_left(cursor.column_index);
            painting.place_line(
                &mut pages[cursor.page_number - 1],
                prepared,
                LinePlacement {
                    line_index: index,
                    page_number: cursor.page_number,
                    column_index: cursor.column_index,
                    frame,
                    top: cursor.y,
                    height: line.height,
                },
            );
            pass_block(cursor, columns, geometry, line.height);
        }
        Ok(())
    }
}
