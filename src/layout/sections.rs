//! Section flow, physical-page ownership, column balancing, and field stabilization.
use super::{
    DocumentTextPlan, FlowCursor, LayoutError, LayoutStyleResolver, PageGeometry, ParagraphStyle,
    TextPage,
};
use super::{
    around::Obstacles,
    blocks::{BlockNumbers, prepare_content},
    columns::ColumnSeparators,
    document::{
        LeadingSpace, PlacementContext, ensure_space, pass_block, place_blocks, place_leading,
    },
    page_alignment,
    spacing::collapsed_spacing,
    stories::StoryLayout,
    tolerances::BALANCE_TOLERANCE,
};
use crate::{
    measurement::TextMeasurer,
    model::{Content, Document, Element, ElementKind, Section},
};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub(super) struct FlowBoundary {
    pub page: usize,
    pub bottom: f64,
}
pub(super) fn content_bottom(
    geometry: PageGeometry,
    boundary: Option<FlowBoundary>,
    page: usize,
) -> f64 {
    let geometry = geometry.on_page(page);
    boundary
        .filter(|boundary| boundary.page == page)
        .map(|boundary| boundary.bottom.min(geometry.content_bottom()))
        .unwrap_or(geometry.content_bottom())
}
/// What the blocks of a section are placed among, which a trial of a height for
/// its columns restores.
struct Placement<'plan> {
    pages: &'plan mut Vec<TextPage>,
    cursor: &'plan mut FlowCursor,
    pending_spacing: &'plan mut f64,
    warnings: &'plan mut Vec<String>,
    obstacles: &'plan mut Obstacles,
}
struct Snapshot {
    page_count: usize,
    last_page: Option<TextPage>,
    cursor: FlowCursor,
    pending_spacing: f64,
    warning_count: usize,
    obstacle_count: usize,
}
impl Placement<'_> {
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            page_count: self.pages.len(),
            last_page: self.pages.last().cloned(),
            cursor: *self.cursor,
            pending_spacing: *self.pending_spacing,
            warning_count: self.warnings.len(),
            obstacle_count: self.obstacles.count(),
        }
    }
    fn restore(&mut self, snapshot: &Snapshot) {
        self.pages.truncate(snapshot.page_count);
        if let (Some(page), Some(last)) = (self.pages.last_mut(), &snapshot.last_page) {
            page.clone_from(last);
        }
        *self.cursor = snapshot.cursor;
        *self.pending_spacing = snapshot.pending_spacing;
        self.warnings.truncate(snapshot.warning_count);
        self.obstacles.truncate(snapshot.obstacle_count);
    }
}
/// The blocks of a section and what surrounds them.
struct SectionBlocks<'section> {
    prepared: &'section super::blocks::PreparedContent,
    geometry: PageGeometry,
    styles: &'section LayoutStyleResolver<'section>,
    next: Option<&'section Section>,
}
struct PlacedColumns {
    separators: ColumnSeparators,
    /// The place at which the last block ends.
    end: FlowCursor,
    /// The page on which the section ends, once the section after it begins.
    last_page: usize,
    /// How low the flow reaches on each of its pages.
    reaches: BTreeMap<usize, f64>,
}
struct PassResult {
    plan: DocumentTextPlan,
    fields: BTreeMap<usize, usize>,
    reference_pages: BTreeMap<String, usize>,
    /// Whether each page has drawings behind or in front of its text.
    layered: Vec<bool>,
    obstacles: Vec<super::around::Obstacle>,
}
/// What a pass finds out about the pages, and the next is told.
#[derive(Clone, Default)]
pub(super) struct Found {
    fields: BTreeMap<usize, usize>,
    reference_pages: BTreeMap<String, usize>,
    total: usize,
    /// The objects with a place, about which the text before them runs as well.
    obstacles: Vec<super::around::Obstacle>,
    binds_objects: bool,
}

fn states_run_attributes(element: &Element) -> bool {
    matches!(element.kind, ElementKind::Paragraph | ElementKind::Heading)
        && crate::properties::PARAGRAPH_RUN_ATTRIBUTES
            .iter()
            .any(|name| element.attributes.contains_key(*name))
}

fn remove_paragraph_run_attributes(content: &mut [Content]) {
    for node in content {
        if let Content::Element(element) = node
            && element.holds(&states_run_attributes)
        {
            if matches!(element.kind, ElementKind::Paragraph | ElementKind::Heading) {
                for name in crate::properties::PARAGRAPH_RUN_ATTRIBUTES {
                    element.attributes.remove(name);
                }
            }
            remove_paragraph_run_attributes(&mut element.children);
        }
    }
}

pub(super) fn plan(
    document: &Document,
    parts: Option<&[Section]>,
    planned: &DocumentTextPlan,
    measurer: &mut TextMeasurer<'_>,
    images: &crate::media::ImageCatalog,
) -> Result<DocumentTextPlan, LayoutError> {
    let mut sections = if let Some(parts) = parts {
        parts.to_vec()
    } else if document.sections.is_empty() {
        vec![Section {
            page: document.page.clone(),
            margin: document.margin.clone(),
            columns: document.columns.clone(),
            content: document.content.clone(),
            ..Default::default()
        }]
    } else {
        document.sections.clone()
    };
    for section in &mut sections {
        if !has_body(section) {
            // The page is planned already.
            section.content.clear();
        }
        remove_paragraph_run_attributes(&mut section.content);
        for content in section.story_contents_mut() {
            remove_paragraph_run_attributes(content);
        }
    }
    let mut inputs = std::mem::take(&mut measurer.memory.found);
    inputs.total = inputs.total.max(1);
    // A text may settle about its objects in more than one way, and always does in that of the
    // first layout.
    inputs.obstacles.clear();
    inputs.binds_objects = false;
    let mut styles = LayoutStyleResolver::new(document);
    styles.measure_font_line_heights(measurer);
    let is_around =
        |element: &Element| crate::drawings::wrap::around(&element.attributes).is_some();
    styles.runs_about_objects = sections
        .iter()
        .flat_map(|section| &section.content)
        .any(|node| matches!(node, Content::Element(element) if is_around(element)));
    // An object may move the next one to another page, and so each needs a pass.
    let passes = if styles.runs_about_objects { 12 } else { 6 };
    for pass in 0..passes {
        styles.reference_pages.clone_from(&inputs.reference_pages);
        let mut result = plan_pass(&styles, &sections, planned, measurer, images, &inputs)?;
        let stabilized = inputs.fields == result.fields
            && inputs.reference_pages == result.reference_pages
            && inputs.total == result.plan.pages.len().max(1)
            && inputs.obstacles == result.obstacles;
        if stabilized || pass + 1 == passes {
            if !stabilized {
                result.plan.warnings.push(format!(
                    "document page fields did not stabilize after {passes} layout passes"
                ));
            }
            styles.reference_pages = result.reference_pages;
            let mut stories = StoryLayout {
                styles: &styles,
                measurer,
                images,
            };
            super::stories::place(&mut result.plan, &sections, &mut stories, &result.layered)?;
            super::references::finalize(&mut result.plan);
            measurer.memory.found = inputs;
            return Ok(result.plan);
        }
        inputs.total = result.plan.pages.len().max(1);
        inputs.fields = result.fields;
        inputs.reference_pages = result.reference_pages;
        inputs.obstacles = result.obstacles;
        inputs.binds_objects = pass >= 3;
    }
    unreachable!()
}
impl SectionBlocks<'_> {
    /// Places the blocks, the columns of the page `boundary` ending where it states.
    fn place(
        &self,
        boundary: Option<FlowBoundary>,
        notes: &mut super::notes::NoteLayout,
        measurer: &mut TextMeasurer<'_>,
        placement: &mut Placement<'_>,
    ) -> Result<PlacedColumns, LayoutError> {
        let geometry = self.geometry;
        let mut separators = ColumnSeparators::default();
        separators.begin(placement.cursor);
        let left_columns = place_blocks(
            &self.prepared.blocks,
            PlacementContext {
                measurer,
                obstacles: placement.obstacles,
                kept_with_next: &self.prepared.kept_with_next,
                geometry,
                boundary,
                notes,
            },
            placement.pages,
            placement.cursor,
            &mut separators,
            placement.pending_spacing,
            placement.warnings,
        )?;
        let cursor = &mut *placement.cursor;
        let pending_spacing = *placement.pending_spacing;
        let end = *cursor;
        let mut last_page = cursor.page_number;
        if let Some(next) = self.next {
            if next.start == "continuous" && same_page(geometry, PageGeometry::from_section(next)?)
            {
                // Word gives the paragraph that carries a continuous section break
                // no height, so the next section inherits the pending paragraph
                // spacing of the previous content. It begins below the lowest of
                // the columns, each with the space after its last block, as the
                // line between them ends.
                let mut foot = end;
                foot.y += pending_spacing;
                separators.note(&foot, geometry);
                let balanced = boundary
                    .filter(|boundary| boundary.page == cursor.page_number)
                    .map(|boundary| boundary.bottom);
                let left = left_columns.get(&cursor.page_number).copied();
                if let Some(lowest) = balanced.into_iter().chain(left).reduce(f64::max) {
                    cursor.y = (cursor.y + pending_spacing).max(lowest) - pending_spacing;
                }
            } else {
                let mut beyond = *cursor;
                advance_boundary(
                    &mut beyond,
                    &mut vec![TextPage::default(); placement.pages.len()],
                    &mut ColumnSeparators::default(),
                    geometry,
                    boundary,
                    pending_spacing,
                    &boundary_style(self.styles),
                );
                last_page = beyond.page_number;
            }
        }
        let mut reaches = left_columns;
        let lowest = reaches.entry(end.page_number).or_insert(end.y);
        *lowest = lowest.max(end.y + pending_spacing);
        Ok(PlacedColumns {
            separators,
            end,
            last_page,
            reaches,
        })
    }

    /// Places the blocks in columns of the least height that holds them, on the last
    /// page that they reach.
    fn place_balanced(
        &self,
        notes: &mut super::notes::NoteLayout,
        measurer: &mut TextMeasurer<'_>,
        placement: &mut Placement<'_>,
    ) -> Result<PlacedColumns, LayoutError> {
        let start = placement.snapshot();
        let unbalanced = self.place(None, notes, measurer, placement)?;
        let end = unbalanced.end;
        let page = end.page_number;
        let top = if page == start.cursor.page_number {
            start.cursor.current_top
        } else {
            self.geometry.on_page(page).margin_top
        };
        let bottom = placement.pages[page - 1]
            .note_body_bottom
            .filter(|_| page == start.cursor.page_number)
            .map_or(self.geometry.on_page(page).content_bottom(), |bottom| {
                bottom.min(self.geometry.on_page(page).content_bottom())
            });
        let maximum = bottom - top;
        let height = (end.column_index as f64 * maximum + end.y - top + *placement.pending_spacing)
            / self.geometry.column_count as f64;
        if height <= 0.0 || height >= maximum - BALANCE_TOLERANCE {
            return Ok(unbalanced);
        }
        let mut place = |height: f64, placement: &mut Placement<'_>| {
            placement.restore(&start);
            let boundary = (height < maximum).then_some(FlowBoundary {
                page,
                bottom: top + height,
            });
            self.place(boundary, notes, measurer, placement)
        };
        let mut placed = place(height, placement)?;
        if placed.last_page <= page {
            return Ok(placed);
        }
        let (mut low, mut high) = (height, maximum);
        let mut present = height;
        while high - low > BALANCE_TOLERANCE {
            present = (low + high) / 2.0;
            placed = place(present, placement)?;
            if placed.last_page <= page {
                high = present;
            } else {
                low = present;
            }
        }
        if present != high {
            placed = place(high, placement)?;
        }
        Ok(placed)
    }
}
/// Word balances columns only where a continuous section break ends them.
fn is_balanced(section: &Section, geometry: PageGeometry, next: Option<&Section>) -> bool {
    next.is_some_and(|next| next.start == "continuous")
        && geometry.column_count > 1
        && !has_column_break(&section.content)
}
fn plan_pass(
    styles: &LayoutStyleResolver<'_>,
    sections: &[Section],
    planned: &DocumentTextPlan,
    measurer: &mut TextMeasurer<'_>,
    images: &crate::media::ImageCatalog,
    inputs: &Found,
) -> Result<PassResult, LayoutError> {
    let mut sections = sections.to_vec();
    let mut stories = StoryLayout {
        styles,
        measurer,
        images,
    };
    stories.reserve_heights(&mut sections, inputs.total)?;
    let mut notes =
        super::notes::NoteLayout::prepare(&mut sections, inputs.total, styles, measurer, images)?;
    let mut reference_pages = BTreeMap::new();
    let mut numbers = BlockNumbers::default();
    let mut obstacles = Obstacles::expecting(&inputs.obstacles, inputs.binds_objects);
    let mut pages: Vec<TextPage> = Vec::new();
    let mut cursor = FlowCursor::default();
    let mut pending_spacing = 0.0;
    let mut warnings = notes.warnings.clone();
    let mut previous_geometry = match sections.first() {
        Some(section) => PageGeometry::from_section(section)?,
        None => PageGeometry::from_document(styles.document)?,
    };
    let mut numbering_offset: i64 = 0;
    let mut next_field = 0;
    let mut field_offsets = BTreeMap::new();
    let mut planned = planned.pages.iter();
    let last_text = sections.iter().rposition(has_body);
    let mut every_story = sections.iter().flat_map(Section::stories);
    let has_even_pages = every_story.any(|story| story.even.is_some());
    for (section_index, section) in sections.iter().enumerate() {
        let mut geometry = PageGeometry::from_section(section)?;
        let mut restart =
            crate::properties::number(&section.page_numbering, "start").or_else(|| {
                crate::properties::boolean(&section.page_numbering, "restart").then_some(1.0)
            });
        if !has_body(section) {
            separate_sides(&mut pages, restart, has_even_pages);
            if let Some(number) = restart {
                numbering_offset = number as i64 - (pages.len() as i64 + 1);
            }
            pages.push(TextPage {
                geometry: Some(geometry),
                section_index,
                page_number: (pages.len() as i64 + 1 + numbering_offset).max(0) as usize,
                without_body: true,
                ..planned.next().cloned().unwrap_or_default()
            });
            continue;
        }
        let follows_page = section_index > 0 && !has_body(&sections[section_index - 1]);
        let next_column = section.start == "next_column"
            && geometry.column_count == previous_geometry.column_count
            && cursor.column_index + 1 < geometry.column_count;
        let new_page = pages.is_empty()
            || follows_page
            || section.start != "continuous" && !next_column
            || !same_page(geometry, previous_geometry)
            || !next_column && cursor.y >= geometry.content_bottom();
        if !new_page {
            // The page has the header and the footer of the section before.
            let previous = previous_geometry.on_page(cursor.page_number);
            let margins = &mut geometry.page_margins;
            if *margins != Default::default() || previous.page_margins != Default::default() {
                margins.first = Some([previous.margin_top, previous.margin_bottom]);
                margins.first_page = cursor.page_number;
            }
        }
        if new_page {
            let number = restart.map_or(pages.len() as i64 + 1 + numbering_offset, |number| {
                number as i64
            });
            if !pages.is_empty() && !has_parity(number, &section.start) {
                if let Some(number) = &mut restart {
                    *number += 1.0;
                } else {
                    pages.push(TextPage {
                        geometry: Some(previous_geometry),
                        section_index: section_index - 1,
                        page_number: number.max(0) as usize,
                        is_left_empty: true,
                        ..Default::default()
                    });
                }
            }
            separate_sides(&mut pages, restart, has_even_pages);
            pages.push(TextPage::default());
            geometry.page_margins.first_page = pages.len();
            if let Some(number) = restart {
                numbering_offset = number as i64 - pages.len() as i64;
            }
            geometry.page_margins.numbering_offset = numbering_offset;
            let top = geometry.on_page(pages.len()).margin_top;
            // An empty paragraph ends a section in Word, or one without a height
            // after a table. The space before the first block of the next section
            // collapses with the space after it, and loses it.
            let ends_with_paragraph = section_index > 0
                && !follows_page
                && !ends_with_table(&sections[section_index - 1].content);
            pending_spacing = if ends_with_paragraph {
                boundary_style(styles).spacing_after
            } else {
                0.0
            };
            cursor = FlowCursor {
                page_number: pages.len(),
                current_top: top,
                y: top - pending_spacing,
                ..Default::default()
            };
        } else if next_column {
            cursor.column_index += 1;
            cursor.y = cursor.current_top;
            pending_spacing = 0.0;
        } else {
            // Word begins every column of a continuous section below the spacing
            // after the preceding paragraph, with which the space before the
            // first block of the section collapses.
            cursor.column_index = 0;
            let top = geometry.on_page(cursor.page_number).margin_top;
            cursor.current_top = (cursor.y + pending_spacing).max(top);
            cursor.y = cursor.current_top - pending_spacing;
        }
        if let Some(number) = restart {
            numbering_offset = number as i64 - cursor.page_number as i64;
        }
        geometry.page_margins.numbering_offset = numbering_offset;
        let first_page = pages.len();
        let first_field = next_field;
        let mut content = section.content.clone();
        super::fields::resolve(
            &mut content,
            (cursor.page_number as i64 + numbering_offset).max(0) as usize,
            inputs.total,
            Some(&mut next_field),
            &inputs.fields,
        );
        for identifier in first_field..next_field {
            field_offsets.insert(identifier, numbering_offset);
        }
        let prepared = prepare_content(
            &content,
            geometry.column_width(),
            styles,
            measurer,
            images,
            &mut numbers,
            false,
        )?;
        let next = sections
            .get(section_index + 1)
            .filter(|next| has_body(next));
        let blocks = SectionBlocks {
            prepared: &prepared,
            geometry,
            styles,
            next,
        };
        let mut placement = Placement {
            pages: &mut pages,
            cursor: &mut cursor,
            pending_spacing: &mut pending_spacing,
            warnings: &mut warnings,
            obstacles: &mut obstacles,
        };
        let PlacedColumns {
            separators: mut columns,
            reaches,
            ..
        } = if is_balanced(section, geometry, next) {
            blocks.place_balanced(&mut notes, measurer, &mut placement)?
        } else {
            blocks.place(None, &mut notes, measurer, &mut placement)?
        };
        if Some(section_index) == last_text {
            notes.place_endnotes(
                &mut pages,
                &mut cursor,
                &mut columns,
                geometry,
                pending_spacing,
                &mut warnings,
            )?;
            notes.paint_footnotes(&mut pages, geometry);
        }
        columns.append(&mut pages, geometry);
        if let Some(share) = page_alignment::share_above(section) {
            // A page that the section shares keeps its text in place.
            let first = first_page + usize::from(!new_page);
            let shares_last = next
                .is_some_and(|next| matches!(next.start.as_str(), "continuous" | "next_column"));
            let last = pages.len() - usize::from(shares_last);
            if first <= last {
                let pages = &mut pages[first - 1..last];
                page_alignment::align(pages, first, &reaches, geometry, share);
            }
        }
        for (page_index, page) in pages.iter_mut().enumerate() {
            if page.geometry.is_none() {
                page.geometry = Some(geometry.on_page(page_index + 1));
                page.section_index = section_index;
                page.page_number = (page_index as i64 + 1 + numbering_offset).max(0) as usize;
            }
        }
        for (page_index, page) in pages.iter().enumerate() {
            for name in page.anchors.keys() {
                reference_pages
                    .entry(name.clone())
                    .or_insert((page_index as i64 + 1 + numbering_offset).max(0) as usize);
            }
        }
        previous_geometry = geometry;
    }
    // An empty document has no page, unless it states that no text flows through it.
    if styles.document.sections.is_empty()
        && styles.document.content.is_empty()
        && styles.document.body()
    {
        pages.clear();
    }
    let layered: Vec<_> = pages
        .iter()
        .map(|page| !page.behind.is_empty() || !page.in_front.is_empty())
        .collect();
    pages.iter_mut().for_each(TextPage::compose);
    let mut fields = BTreeMap::new();
    for (page_index, page) in pages.iter().enumerate() {
        for fragment in page.text_lines().flat_map(|line| &line.fragments) {
            if let Some(identifier) = fragment
                .current_page_field
                .as_ref()
                .and_then(|field| field.identifier)
            {
                fields.insert(
                    identifier,
                    (page_index as i64 + 1 + field_offsets[&identifier]).max(0) as usize,
                );
            }
        }
    }
    Ok(PassResult {
        plan: DocumentTextPlan {
            geometry: pages
                .first()
                .and_then(|page| page.geometry)
                .unwrap_or(previous_geometry),
            pages,
            warnings,
            ..Default::default()
        },
        fields,
        reference_pages,
        layered,
        obstacles: obstacles.reaching_back(),
    })
}
/// Whether a page of the number begins a section with the stated start.
fn has_parity(number: i64, start: &str) -> bool {
    match start {
        "odd_page" => number % 2 != 0,
        "even_page" => number % 2 == 0,
        _ => true,
    }
}
/// Leaves a page empty where a section numbers its pages anew with the parity of the
/// page before, as Word does once even pages have their own header or footer.
fn separate_sides(pages: &mut Vec<TextPage>, restart: Option<f64>, has_even_pages: bool) {
    let (Some(number), Some(last)) = (restart, pages.last()) else {
        return;
    };
    if has_even_pages && (number as usize).is_multiple_of(2) == last.page_number.is_multiple_of(2) {
        pages.push(TextPage {
            geometry: last.geometry,
            section_index: last.section_index,
            page_number: last.page_number + 1,
            is_left_empty: true,
            ..Default::default()
        });
    }
}
fn has_body(section: &Section) -> bool {
    section.body != Some(false)
}
fn same_page(first: PageGeometry, second: PageGeometry) -> bool {
    first.width == second.width && first.height == second.height
}
fn boundary_style(styles: &LayoutStyleResolver<'_>) -> ParagraphStyle {
    styles.paragraph(&Element {
        source_name: None,
        source_location: None,
        kind: ElementKind::Paragraph,
        attributes: Default::default(),
        children: Vec::new(),
    })
}
fn advance_boundary(
    cursor: &mut FlowCursor,
    pages: &mut Vec<TextPage>,
    columns: &mut ColumnSeparators,
    geometry: PageGeometry,
    boundary: Option<FlowBoundary>,
    pending: f64,
    style: &ParagraphStyle,
) {
    let leading = collapsed_spacing(pending, style.spacing_before);
    place_leading(
        cursor,
        pages,
        columns,
        geometry,
        boundary,
        LeadingSpace {
            height: leading,
            fit_height: leading + style.line_height,
        },
    );
    ensure_space(
        cursor,
        pages,
        columns,
        geometry,
        boundary,
        style.line_height,
    );
    pass_block(cursor, columns, geometry, style.line_height);
    // The space after the paragraph is the space above whatever follows it,
    // and is dropped as that space is.
    place_leading(
        cursor,
        pages,
        columns,
        geometry,
        boundary,
        LeadingSpace {
            height: style.spacing_after,
            fit_height: style.spacing_after,
        },
    );
}
fn ends_with_table(content: &[Content]) -> bool {
    let last = content.iter().rev().find(|node| node.is_meaningful());
    matches!(last, Some(Content::Element(element)) if element.kind == ElementKind::Table)
}
fn has_column_break(content: &[Content]) -> bool {
    content.iter().any(|child| matches!(child, Content::Element(element) if (element.kind == ElementKind::Break && crate::properties::text(&element.attributes, "type") == "column") || has_column_break(&element.children)))
}
