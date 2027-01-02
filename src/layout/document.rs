use super::{
    DocumentTextPlan, FlowArea, FlowCursor, FlowOptions, FlowStep, LayoutError, PageGeometry,
    ParagraphText, TextLine, TextPage, plan_paragraph_flow, widows::minimum_start_line_count,
};
use super::{
    around::{self, Obstacles},
    blocks::{Block, PreparedParagraph},
    columns::ColumnSeparators,
    spacing::collapsed_spacing,
    tolerances::{AREA_START_TOLERANCE, FIT_TOLERANCE, LEAST_AREA_HEIGHT},
};
use std::collections::BTreeMap;

use crate::{
    measurement::TextMeasurer,
    model::{Document, ElementKind},
};

/// Resolve block content and assemble ordered native painting operations.
pub fn plan_document_text(
    document: &Document,
    measurer: &mut TextMeasurer<'_>,
) -> Result<DocumentTextPlan, LayoutError> {
    fn has_images(content: &[crate::model::Content]) -> bool {
        content.iter().any(|node|matches!(node,crate::model::Content::Element(element) if element.kind==ElementKind::Image || has_images(&element.children)))
    }
    if has_images(&document.content) {
        return Err(LayoutError::Unsupported(
            "image layout requires asset-aware render planning".into(),
        ));
    }
    if crate::presentation::pages::parts(document).is_some() {
        return Err(LayoutError::Unsupported(
            "a page without a body requires asset-aware render planning".into(),
        ));
    }
    plan_document_with_images(
        document,
        None,
        &DocumentTextPlan::default(),
        measurer,
        &crate::media::ImageCatalog::default(),
    )
}

/// Plans the parts of a document, or its sections where all of it is text. The
/// pages without a body are planned before, and stand in the order of the parts.
pub(crate) fn plan_document_with_images(
    document: &Document,
    parts: Option<&[crate::model::Section]>,
    pages: &DocumentTextPlan,
    measurer: &mut TextMeasurer<'_>,
    images: &crate::media::ImageCatalog,
) -> Result<DocumentTextPlan, LayoutError> {
    super::sections::plan(document, parts, pages, measurer, images)
}

/// The height of the paragraph that holds a column break before a block that
/// cannot hold it.
const BREAK_LINE_HEIGHT: f64 = 1.0;

pub(super) struct PlacementContext<'scope, 'assets> {
    pub measurer: &'scope mut TextMeasurer<'assets>,
    /// The objects about which the text runs.
    pub obstacles: &'scope mut Obstacles,
    pub geometry: PageGeometry,
    pub boundary: Option<super::sections::FlowBoundary>,
    pub notes: &'scope mut super::notes::NoteLayout,
    /// Holds, for each block, whether the block stays on the page of the
    /// block after it.
    pub kept_with_next: &'scope [bool],
}
/// Places the blocks of a flow, and returns for each page on which the flow left a
/// column the lowest point that such a column reaches, with the space after its
/// last block.
pub(super) fn place_blocks(
    blocks: &[Block],
    context: PlacementContext<'_, '_>,
    pages: &mut Vec<TextPage>,
    cursor: &mut FlowCursor,
    columns: &mut ColumnSeparators,
    pending_spacing: &mut f64,
    warnings: &mut Vec<String>,
) -> Result<BTreeMap<usize, f64>, LayoutError> {
    let PlacementContext {
        measurer,
        obstacles,
        geometry,
        boundary,
        notes,
        kept_with_next,
    } = context;
    let mut painting = super::painting::ParagraphPainting::default();
    let mut heads_page = false;
    let mut left_columns = LeftColumns::default();
    let mut before_block = (*cursor, *pending_spacing);
    for (index, block) in blocks.iter().enumerate() {
        left_columns.note_block(&before_block, cursor);
        before_block = (*cursor, *pending_spacing);
        // Word leaves out the space before a block that an explicit page break
        // sets at the head of a page.
        let mut after_page_break = std::mem::take(&mut heads_page);
        let above_notes = has_notes(pages, cursor.page_number);
        let full_height = full_height(geometry, cursor.page_number);
        let kept_height = |leading: f64| {
            kept_blocks_height(
                &blocks[index..],
                &kept_with_next[index..],
                leading,
                full_height,
                above_notes,
            )
        };
        match block {
            Block::Divider(divider) => {
                painting.clear_fill();
                if divider.clamped {
                    warnings.push("divider width was clamped to one point".into());
                }
                if divider.width <= 0.0 {
                    continue;
                }
                let before = if after_page_break {
                    0.0
                } else {
                    divider.before
                };
                let leading = collapsed_spacing(*pending_spacing, before);
                let required = divider.height().max(kept_height(leading));
                seek_room_below_leading(
                    cursor, pages, columns, geometry, boundary, leading, required,
                );
                let size = [0.0, divider.height()];
                let [left, right] =
                    seek_beside(cursor, pages, columns, geometry, boundary, obstacles, size);
                divider.place(
                    &mut pages[cursor.page_number - 1],
                    left,
                    cursor.y,
                    right - left,
                );
                pass_block(cursor, columns, geometry, divider.height());
                *pending_spacing = divider.after;
            }
            Block::Chart(chart) => {
                painting.clear_fill();
                if chart.height <= 0.0 {
                    continue;
                }
                let before = if after_page_break { 0.0 } else { chart.before };
                let leading = collapsed_spacing(*pending_spacing, before);
                let required = chart.height.max(kept_height(leading));
                seek_room_below_leading(
                    cursor, pages, columns, geometry, boundary, leading, required,
                );
                let size = [chart.width, chart.height];
                let [left, _] =
                    seek_beside(cursor, pages, columns, geometry, boundary, obstacles, size);
                chart.place(&mut pages[cursor.page_number - 1], left, cursor.y);
                warnings.extend(chart.label_warnings(cursor.page_number));
                pass_block(cursor, columns, geometry, chart.height);
                *pending_spacing = chart.after;
            }
            Block::Drawing(drawing) if drawing.flow.is_some() => {
                let flow = drawing.flow.as_ref().unwrap();
                painting.clear_fill();
                let before = if after_page_break { 0.0 } else { flow.before };
                let leading = collapsed_spacing(*pending_spacing, before);
                let required = flow.height.max(kept_height(leading));
                seek_room_below_leading(
                    cursor, pages, columns, geometry, boundary, leading, required,
                );
                let size = [flow.width, flow.height];
                let [left, right] =
                    seek_beside(cursor, pages, columns, geometry, boundary, obstacles, size);
                drawing.place_in_flow(
                    flow,
                    &mut pages[cursor.page_number - 1],
                    left,
                    right - left,
                    cursor.y,
                );
                warnings.extend(
                    drawing
                        .cut_off_text
                        .iter()
                        .map(|cut_off| cut_off.warning(cursor.page_number)),
                );
                pass_block(cursor, columns, geometry, flow.height);
                *pending_spacing = flow.after;
            }
            Block::Drawing(drawing) => {
                painting.clear_fill();
                let leading = std::mem::take(pending_spacing);
                // One that floats goes to the next page if it does not fit above the margin.
                let required = drawing
                    .floating_height()
                    .max(drawing.anchor_height)
                    .max(kept_height(leading));
                seek_room_below_leading(
                    cursor, pages, columns, geometry, boundary, leading, required,
                );
                let floating = drawing.floating_corner(column(geometry, cursor), cursor.y);
                let page = match floating {
                    None if drawing.wrapping.is_some() => {
                        obstacles.page_of_next(cursor.page_number)
                    }
                    _ => cursor.page_number,
                };
                let mut page = page;
                let mut corner = floating.unwrap_or_default();
                if let Some(mut obstacle) = drawing.obstacle(page, corner) {
                    let sheet = geometry.on_page(page);
                    let edges = [sheet.width, sheet.margin_top, sheet.content_bottom()];
                    let way = drawing.way_back(obstacle.room, edges);
                    if way != [0.0; 2] {
                        for axis in 0..2 {
                            corner[axis] += way[axis];
                            obstacle.room[axis] += way[axis];
                        }
                    }
                    if obstacle.is_above
                        && let Some(held) = obstacles.held(cursor.page_number)
                    {
                        page = held.page;
                        corner =
                            [0, 1].map(|axis| corner[axis] + held.room[axis] - obstacle.room[axis]);
                        obstacle = held.clone();
                    }
                    let [left, _] = column(geometry, cursor);
                    obstacle.reaches_back |= cursor.column_index > 0 && obstacle.room[0] < left;
                    obstacles.add(obstacle);
                }
                drawing.place(&mut pages[page - 1], corner);
                // The paragraph that holds the drawing gives way to it as well.
                if drawing.anchor_height > 0.0 {
                    let (page, height) = (cursor.page_number, drawing.anchor_height);
                    let column = column(geometry, cursor);
                    cursor.y = obstacles.line_top(page, cursor.y, height, column);
                }
                warnings.extend(
                    drawing
                        .cut_off_text
                        .iter()
                        .map(|cut_off| cut_off.warning(cursor.page_number)),
                );
                pass_block(cursor, columns, geometry, drawing.anchor_height);
            }

            Block::Break(kind) => {
                painting.clear_fill();
                if kind == "column" || kind == "next_column" {
                    // Word sets the break at the head of the block after it, whose
                    // first line stands in both columns.
                    // The space before the block stays in the column that ends.
                    let (before, height) = match blocks.get(index + 1) {
                        Some(Block::Paragraph(next)) if next.marker.is_none() => {
                            heads_page = true;
                            (next.text.style.spacing_before, next.text.style.line_height)
                        }
                        Some(Block::Drawing(_)) => {
                            heads_page = true;
                            (0.0, BREAK_LINE_HEIGHT)
                        }
                        Some(Block::Divider(divider)) => {
                            heads_page = true;
                            (divider.before, BREAK_LINE_HEIGHT)
                        }
                        _ => (0.0, BREAK_LINE_HEIGHT),
                    };
                    before_block.1 = collapsed_spacing(*pending_spacing, before) + height;
                    let mut foot = *cursor;
                    foot.y += before_block.1;
                    columns.note(&foot, geometry);
                    next_area(cursor, pages, columns, geometry);
                    if !heads_page {
                        cursor.y += BREAK_LINE_HEIGHT;
                    }
                } else {
                    new_page(cursor, pages, columns, geometry);
                    heads_page = true;
                }
                *pending_spacing = 0.0;
            }
            Block::Image(image) => {
                painting.clear_fill();
                let before = if after_page_break { 0.0 } else { image.before };
                let leading = collapsed_spacing(*pending_spacing, before);
                let required = image.height().max(kept_height(leading));
                seek_room_below_leading(
                    cursor, pages, columns, geometry, boundary, leading, required,
                );
                let size = [image.room()[0], image.height()];
                let [left, right] =
                    seek_beside(cursor, pages, columns, geometry, boundary, obstacles, size);
                let page = &mut pages[cursor.page_number - 1];
                page.place_anchors(&image.anchors, [left, cursor.y]);
                page.operations
                    .extend(image.place(left, right - left, cursor.y)?);
                pass_block(cursor, columns, geometry, image.height());
                *pending_spacing = image.after;
            }
            Block::Table(table) => {
                painting.clear_fill();
                let required = kept_height(*pending_spacing);
                if required > 0.0 {
                    let previous = *cursor;
                    ensure_space(
                        cursor,
                        pages,
                        columns,
                        geometry,
                        boundary,
                        *pending_spacing + required,
                    );
                    // The table sets the space above it once it has sought room
                    // for its first row, so the space is here only dropped.
                    if !cursor.is_in_area_of(&previous) {
                        *pending_spacing = 0.0;
                    }
                }
                super::tables::flow::place(
                    table,
                    notes,
                    super::notes::FlowContext {
                        pages,
                        cursor,
                        columns,
                        geometry,
                        boundary,
                        warnings,
                    },
                    super::tables::flow::Beside {
                        obstacles,
                        pending: *pending_spacing,
                        following: match blocks.get(index + 1) {
                            Some(Block::Paragraph(next)) => {
                                next.text.style.spacing_before + start_height(next, false)
                            }
                            _ => 0.0,
                        },
                    },
                )?;
                *pending_spacing = 0.0;
            }
            Block::Paragraph(prepared) => {
                let paragraph = &prepared.text;
                if paragraph.lines.is_empty() {
                    pages[cursor.page_number - 1].place_anchors(
                        &prepared.anchors,
                        [geometry.column_left(cursor.column_index), cursor.y],
                    );
                    heads_page = after_page_break;
                    continue;
                }
                if prepared.clear_fill_before {
                    painting.clear_fill();
                }
                if paragraph.style.page_break_before
                    && (cursor.body_started
                        || cursor.column_index > 0
                        || cursor.y > geometry.on_page(cursor.page_number).margin_top)
                {
                    new_page(cursor, pages, columns, geometry);
                    *pending_spacing = 0.0;
                    painting.clear_fill();
                    after_page_break = true;
                }
                let before = if after_page_break {
                    0.0
                } else {
                    paragraph.style.spacing_before
                };
                let leading = collapsed_spacing(*pending_spacing, before);
                let minimum = keep_height(&blocks[index..], full_height, above_notes)
                    .max(kept_height(leading));
                let flow_of = |paragraph: &ParagraphText| {
                    let heights: Vec<_> = paragraph.lines.iter().map(|line| line.height).collect();
                    let frames: Vec<_> = (0..heights.len())
                        .map(|index| paragraph.line_frame(index))
                        .collect();
                    plan_paragraph_flow(
                        *cursor,
                        &heights,
                        &frames,
                        &FlowOptions {
                            leading_space: leading,
                            minimum_start_space: minimum,
                            keep_together: paragraph.style.keep_together,
                            widow_control: paragraph.style.widow_control,
                            trailing_spaces: paragraph
                                .lines
                                .iter()
                                .map(|line| line.trailing_space)
                                .collect(),
                            space_after: paragraph.style.spacing_after,
                            not_before: paragraph.not_before.clone(),
                        },
                        |page_number| {
                            let geometry = geometry.on_page(page_number);
                            let mut area = FlowArea::from(geometry);
                            area.content_bottom =
                                page_content_bottom(pages, geometry, boundary, page_number);
                            area.above_notes = has_notes(pages, page_number);
                            area.whole_lines = boundary.is_some_and(|boundary| {
                                boundary.page == page_number
                                    && boundary.bottom < geometry.content_bottom()
                            });
                            if page_number == cursor.page_number {
                                // A section that begins at the foot of a full page
                                // leaves no room there, so its first line moves on.
                                let top = cursor
                                    .current_top
                                    .min(area.content_bottom - LEAST_AREA_HEIGHT);
                                area.content_top = top;
                                area.page_start = top;
                            }
                            area
                        },
                    )
                };
                let around = match &prepared.source {
                    Some(source) if obstacles.is_ahead(cursor.page_number) => around::set(
                        paragraph,
                        source,
                        obstacles,
                        |column| geometry.column_left(column),
                        measurer,
                        |paragraph| {
                            let steps = flow_of(paragraph)?.steps.into_iter();
                            Ok(steps
                                .filter_map(|step| match step {
                                    FlowStep::Line(placement) => Some(placement),
                                    FlowStep::Advance(_) => None,
                                })
                                .collect())
                        },
                    )?,
                    _ => None,
                };
                let around = around.map(|text| PreparedParagraph {
                    text: text.into(),
                    ..PreparedParagraph::clone(prepared)
                });
                let prepared = around.as_ref().unwrap_or(prepared);
                let paragraph = &prepared.text;
                if paragraph
                    .lines
                    .iter()
                    .flat_map(|line| &line.fragments)
                    .any(|fragment| fragment.footnote_number.is_some())
                {
                    notes.place_paragraph(
                        prepared,
                        leading,
                        minimum,
                        super::notes::FlowContext {
                            pages,
                            cursor,
                            columns,
                            geometry,
                            boundary,
                            warnings,
                        },
                        &mut painting,
                    )?;
                    *pending_spacing = paragraph.style.spacing_after;
                    if prepared.clear_fill_after {
                        painting.clear_fill();
                    }
                    continue;
                }
                let flow = flow_of(paragraph)?;
                for step in flow.steps {
                    if let FlowStep::Line(placement) = step {
                        if (placement.page_number, placement.column_index)
                            != (
                                flow.final_cursor.page_number,
                                flow.final_cursor.column_index,
                            )
                        {
                            left_columns
                                .note(placement.page_number, placement.top + placement.height);
                        }
                        columns.note(
                            &FlowCursor {
                                page_number: placement.page_number,
                                column_index: placement.column_index,
                                y: placement.top + placement.height,
                                ..Default::default()
                            },
                            geometry,
                        );
                        while pages.len() < placement.page_number {
                            pages.push(TextPage::default());
                        }
                        painting.place_line(
                            &mut pages[placement.page_number - 1],
                            prepared,
                            placement,
                        );
                    }
                }
                *cursor = flow.final_cursor;
                *pending_spacing = paragraph.style.spacing_after;
                if prepared.clear_fill_after {
                    painting.clear_fill();
                }
            }
        }
    }
    left_columns.note_block(&before_block, cursor);
    Ok(left_columns.reaches)
}
/// The lowest point to which the columns that the flow has left reach, the space
/// after their last blocks included, by their page.
#[derive(Default)]
struct LeftColumns {
    reaches: BTreeMap<usize, f64>,
}
impl LeftColumns {
    fn note(&mut self, page: usize, reach: f64) {
        let lowest = self.reaches.entry(page).or_insert(reach);
        *lowest = lowest.max(reach);
    }
    fn note_block(&mut self, before: &(FlowCursor, f64), cursor: &FlowCursor) {
        if !cursor.is_in_area_of(&before.0) {
            self.note(before.0.page_number, before.0.y + before.1);
        }
    }
}
/// The ends of the column in which a flow stands.
fn column(geometry: PageGeometry, cursor: &FlowCursor) -> [f64; 2] {
    let left = geometry.column_left(cursor.column_index);
    [left, left + geometry.column_width()]
}
/// Moves the cursor to where a block of a size stands beside the objects of its page, and returns
/// the ends of the room that it has there.
fn seek_beside(
    cursor: &mut FlowCursor,
    pages: &mut Vec<TextPage>,
    columns: &mut ColumnSeparators,
    geometry: PageGeometry,
    boundary: Option<super::sections::FlowBoundary>,
    obstacles: &Obstacles,
    size: [f64; 2],
) -> [f64; 2] {
    // The next area has objects of its own.
    for _ in 0..=geometry.column_count {
        let column = column(geometry, cursor);
        let (top, room) = obstacles.room_for(cursor.page_number, cursor.y, size, column);
        let previous = *cursor;
        cursor.y = top;
        ensure_space(cursor, pages, columns, geometry, boundary, size[1]);
        if cursor.is_in_area_of(&previous) {
            return room;
        }
    }
    column(geometry, cursor)
}
fn new_page(
    cursor: &mut FlowCursor,
    pages: &mut Vec<TextPage>,
    columns: &mut ColumnSeparators,
    geometry: PageGeometry,
) {
    columns.note(cursor, geometry);
    pages.push(TextPage::default());
    let top = geometry.on_page(pages.len()).margin_top;
    *cursor = FlowCursor {
        page_number: pages.len(),
        current_top: top,
        y: top,
        ..Default::default()
    };
}
pub(super) fn ensure_space(
    cursor: &mut FlowCursor,
    pages: &mut Vec<TextPage>,
    columns: &mut ColumnSeparators,
    geometry: PageGeometry,
    boundary: Option<super::sections::FlowBoundary>,
    height: f64,
) {
    // A block that a whole page cannot hold gains nothing by a move from the
    // head of a page, and stays there as it does in Word.
    let top = geometry.on_page(cursor.page_number).margin_top;
    let heads_whole_page = cursor.y <= top + AREA_START_TOLERANCE
        && boundary.is_none_or(|boundary| boundary.page != cursor.page_number);
    if !heads_whole_page
        && cursor.y + height
            > page_content_bottom(pages, geometry, boundary, cursor.page_number) + FIT_TOLERANCE
    {
        next_area(cursor, pages, columns, geometry);
    }
}
/// The space above a block of the body.
pub(super) struct LeadingSpace {
    pub height: f64,
    /// The height that the area must hold below the cursor if the block is to
    /// stay in the area: the space and whatever must share the area with it.
    pub fit_height: f64,
}
/// Seeks room for the space above a block, and sets the space unless the move
/// of the block drops it.
pub(super) fn place_leading(
    cursor: &mut FlowCursor,
    pages: &mut Vec<TextPage>,
    columns: &mut ColumnSeparators,
    geometry: PageGeometry,
    boundary: Option<super::sections::FlowBoundary>,
    leading: LeadingSpace,
) {
    let previous = *cursor;
    ensure_space(
        cursor,
        pages,
        columns,
        geometry,
        boundary,
        leading.fit_height,
    );
    cursor.add_leading(&previous, leading.height);
}
/// Seeks room for a divider, a chart or an image: for the space above it
/// together with the height `required`, and then for that height alone.
fn seek_room_below_leading(
    cursor: &mut FlowCursor,
    pages: &mut Vec<TextPage>,
    columns: &mut ColumnSeparators,
    geometry: PageGeometry,
    boundary: Option<super::sections::FlowBoundary>,
    leading: f64,
    required: f64,
) {
    if leading > 0.0 {
        place_leading(
            cursor,
            pages,
            columns,
            geometry,
            boundary,
            LeadingSpace {
                height: leading,
                fit_height: leading + required,
            },
        );
    }
    ensure_space(cursor, pages, columns, geometry, boundary, required);
}
/// Moves the cursor past a block of the given height that has been placed at
/// the cursor.
pub(super) fn pass_block(
    cursor: &mut FlowCursor,
    columns: &mut ColumnSeparators,
    geometry: PageGeometry,
    height: f64,
) {
    cursor.y += height;
    cursor.body_started = true;
    columns.note(cursor, geometry);
}
/// The height of the page to which a block moves that its own page cannot hold.
pub(super) fn full_height(geometry: PageGeometry, page: usize) -> f64 {
    let next = geometry.on_page(page + 1);
    next.content_bottom() - next.margin_top
}
pub(super) fn next_area(
    cursor: &mut FlowCursor,
    pages: &mut Vec<TextPage>,
    columns: &mut ColumnSeparators,
    geometry: PageGeometry,
) {
    columns.note(cursor, geometry);
    if cursor.column_index + 1 < geometry.column_count {
        cursor.column_index += 1;
        cursor.y = cursor.current_top;
    } else {
        new_page(cursor, pages, columns, geometry);
    }
}
/// Returns the height that a page must hold of `lines` if they are the last
/// lines on it: their whole height less the trailing space of the last line.
pub(super) fn fitting_height(lines: &[TextLine]) -> f64 {
    lines.iter().map(|line| line.height).sum::<f64>()
        - lines.last().map_or(0.0, |line| line.trailing_space)
}
/// Returns the height that the page on which a paragraph starts must hold. Above
/// footnotes the height includes the space beneath the lines and, if the paragraph
/// ends there, the space after it.
fn start_height(prepared: &PreparedParagraph, above_notes: bool) -> f64 {
    let paragraph = &prepared.text;
    let count = minimum_start_line_count(
        paragraph.lines.len(),
        paragraph.style.widow_control,
        paragraph.style.keep_together,
    );
    if !above_notes {
        return fitting_height(&paragraph.lines[..count]);
    }
    let lines: f64 = paragraph.lines[..count]
        .iter()
        .map(|line| line.height)
        .sum();
    lines
        + if count == paragraph.lines.len() {
            paragraph.style.spacing_after
        } else {
            0.0
        }
}
fn keep_height(blocks: &[Block], maximum: f64, above_notes: bool) -> f64 {
    let Some(Block::Paragraph(first)) = blocks.first() else {
        return 0.0;
    };
    let first = &first.text;
    if !first.style.keep_with_next {
        return 0.0;
    }
    let mut count = 1;
    let mut required: f64 = first.lines.iter().map(|line| line.height).sum();
    let mut previous_after = first.style.spacing_after;
    for block in &blocks[1..] {
        let Block::Paragraph(prepared) = block else {
            break;
        };
        let paragraph = &prepared.text;
        if paragraph.style.page_break_before {
            break;
        }
        count += 1;
        required += collapsed_spacing(previous_after, paragraph.style.spacing_before);
        if paragraph.style.keep_with_next {
            required += paragraph.lines.iter().map(|line| line.height).sum::<f64>();
            previous_after = paragraph.style.spacing_after;
        } else {
            required += start_height(prepared, above_notes);
            break;
        }
    }
    if count < 2 || first.style.spacing_before + required > maximum + FIT_TOLERANCE {
        0.0
    } else {
        required
    }
}

/// The height by which a drawing anchored in the flow advances the flow.
pub(super) const DRAWING_HEIGHT: f64 = 1.0;

/// Returns the height that the first block needs below its leading space if
/// that block and the blocks kept with it are to share a page: the whole of
/// each kept block, and the start of the first block that is not kept. The
/// result is zero if the first block is not kept, or if a full page cannot
/// hold the blocks, in which case each block breaks as it would alone.
fn kept_blocks_height(
    blocks: &[Block],
    kept_with_next: &[bool],
    leading: f64,
    maximum: f64,
    above_notes: bool,
) -> f64 {
    if !kept_with_next.first().copied().unwrap_or(false) {
        return 0.0;
    }
    let mut required: f64 = 0.0;
    let mut previous_after: Option<f64> = None;
    for (index, (block, kept)) in blocks.iter().zip(kept_with_next).enumerate() {
        let (height, before, after) = match block {
            Block::Break(_) => return 0.0,
            Block::Paragraph(prepared) if index > 0 && prepared.text.style.page_break_before => {
                return 0.0;
            }
            Block::Paragraph(prepared) => {
                let paragraph = &prepared.text;
                let height = if *kept {
                    paragraph.lines.iter().map(|line| line.height).sum()
                } else {
                    start_height(prepared, above_notes)
                };
                (
                    height,
                    paragraph.style.spacing_before,
                    paragraph.style.spacing_after,
                )
            }
            Block::Divider(divider) => (divider.height(), divider.before, divider.after),
            Block::Chart(chart) => (chart.height, chart.before, chart.after),
            Block::Drawing(drawing) => match &drawing.flow {
                Some(flow) => (flow.height, flow.before, flow.after),
                None => (drawing.anchor_height, 0.0, 0.0),
            },
            Block::Image(image) => (image.height(), image.before, image.after),
            Block::Table(table) => (
                table.top_border()
                    + if *kept {
                        table.height()
                    } else {
                        table.opening_height()
                    },
                0.0,
                0.0,
            ),
        };
        if height > 0.0 {
            if let Some(previous_after) = previous_after {
                required += collapsed_spacing(previous_after, before);
            }
            required += height;
            previous_after = Some(after);
        }
        if !kept {
            break;
        }
    }
    if leading + required > maximum + FIT_TOLERANCE {
        0.0
    } else {
        required
    }
}

pub(super) fn has_notes(pages: &[TextPage], page_number: usize) -> bool {
    pages
        .get(page_number.wrapping_sub(1))
        .is_some_and(|page| page.note_body_bottom.is_some())
}
pub(super) fn page_content_bottom(
    pages: &[TextPage],
    geometry: PageGeometry,
    boundary: Option<super::sections::FlowBoundary>,
    page_number: usize,
) -> f64 {
    super::sections::content_bottom(geometry, boundary, page_number).min(
        pages
            .get(page_number.wrapping_sub(1))
            .and_then(|page| page.note_body_bottom)
            .unwrap_or(f64::INFINITY),
    )
}
