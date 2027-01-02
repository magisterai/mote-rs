use super::{
    LayoutError, LayoutStyleResolver, ListMarker, ListMarkerKind, ParagraphText, TextRun,
    lists::{ListCursor, ListGeometry, ListNumbers},
    memory,
    numbering::HeadingNumbers,
    paragraphs::plan_resolved_paragraph,
    placement::item_start,
    resolve_inline,
    spacing::collapsed_spacing,
    style_values as values,
    tolerances::FIT_TOLERANCE,
};
use crate::{
    drawings::wrap,
    measurement::TextMeasurer,
    model::{Content, Element, ElementKind, Properties, Value},
    shared::Shared,
};
use std::hash::Hash;

#[derive(Clone)]
pub(super) enum Block {
    Divider(super::dividers::Divider),
    Chart(Shared<super::charts::ChartBlock>),
    Drawing(Shared<super::drawings::Drawing>),
    Paragraph(Box<PreparedParagraph>),
    Break(String),
    Image(Box<super::images::ImageBlock>),
    Table(Shared<super::tables::TablePlan>),
}
#[derive(Clone)]
pub(super) struct PreparedParagraph {
    pub text: Shared<ParagraphText>,
    /// What the text was set from, where it may have to be set about an object.
    pub source: Option<Shared<super::around::Source>>,
    pub meaning: super::Meaning,
    pub anchors: Vec<String>,
    pub marker: Option<PreparedMarker>,
    pub clear_fill_before: bool,
    pub clear_fill_after: bool,
    /// Holds whether the paragraph shares the box of the paragraph before it:
    /// the two have identical borders, or are shaded without borders, and their
    /// boxes are identical.
    pub joined_above: bool,
    /// Holds whether the borders or the box of the paragraph part it from the
    /// paragraph before it, so that no shading crosses the space between the
    /// two.
    pub separate_above: bool,
}
#[derive(Clone)]
pub(super) struct PreparedMarker {
    pub hanging: f64,
    pub marker: ListMarker,
}
#[derive(Default, Clone)]
pub(super) struct BlockNumbers {
    pub headings: HeadingNumbers,
    pub lists: ListNumbers,
    pub captions: std::collections::BTreeMap<String, u64>,
}
pub(super) struct PreparedContent {
    pub blocks: Vec<Block>,
    /// Holds, for each block, whether the block stays on the page of the
    /// block after it.
    pub kept_with_next: Vec<bool>,
}
fn empty_paragraph() -> Element {
    Element {
        source_name: None,
        source_location: None,
        kind: ElementKind::Paragraph,
        attributes: Properties::new(),
        children: Vec::new(),
    }
}
pub(super) fn prepare_content(
    content: &[Content],
    width: f64,
    styles: &LayoutStyleResolver<'_>,
    measurer: &mut TextMeasurer<'_>,
    images: &crate::media::ImageCatalog,
    numbers: &mut BlockNumbers,
    in_cell: bool,
) -> Result<PreparedContent, LayoutError> {
    let content = super::captions::expand(content);
    let mut builder = BlockBuilder {
        width,
        styles,
        measurer,
        images,
        blocks: Vec::new(),
        numbers,
        in_cell,
        flow_start: !in_cell,
        pending_anchors: Vec::new(),
    };
    let mut kept_with_next = Vec::new();
    for content in &content {
        if let Some(labels) = crate::references::standalone_labels(content) {
            builder.pending_anchors.extend(
                labels
                    .iter()
                    .map(|label| {
                        crate::properties::text(&label.attributes, "name")
                            .trim()
                            .to_owned()
                    })
                    .filter(|name| !name.is_empty()),
            );
            continue;
        }
        let Content::Element(element) = content else {
            return Err(LayoutError::Unsupported(
                "document planning requires evaluated block content".into(),
            ));
        };
        // DOCX parts two adjacent tables by an empty paragraph, without which Word would join them.
        let follows_table = matches!(builder.blocks.last(), Some(Block::Table(_)));
        if element.kind == ElementKind::Table && !in_cell && follows_table {
            builder.paragraph(&empty_paragraph())?;
        }
        builder.remembered(element)?;
        kept_with_next.resize(
            builder.blocks.len(),
            values::boolean(&element.attributes, super::captions::KEEP_WITH_NEXT),
        );
    }
    // The content of a cell is prepared one node at a time, and its paragraphs
    // are joined once the blocks of the whole cell are gathered: a second pass
    // would take the rules that the first removed for a difference of borders.
    if !in_cell {
        join_identical_borders(&mut builder.blocks);
    }
    for (block, kept) in builder.blocks.iter().zip(&mut kept_with_next) {
        if let Block::Paragraph(paragraph) = block {
            *kept |= paragraph.text.style.keep_with_next;
        }
    }
    Ok(PreparedContent {
        blocks: builder.blocks,
        kept_with_next,
    })
}
/// Joins consecutive paragraphs whose borders and boxes are identical into one
/// box, as Word does: the bottom rule of the first and the top rule of the
/// second, each with its space, are removed, and painting carries the side
/// rules through the space between the two. Two shaded paragraphs without
/// borders whose boxes are identical are joined likewise, and have no rule to
/// remove.
pub(super) fn join_identical_borders(blocks: &mut [Block]) {
    let authored: Vec<_> = blocks
        .iter()
        .map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph.text.borders.clone()),
            _ => None,
        })
        .collect();
    for index in 1..blocks.len() {
        let (before, after) = blocks.split_at_mut(index);
        let (Some(Block::Paragraph(first)), Block::Paragraph(second)) =
            (before.last_mut(), &mut after[0])
        else {
            continue;
        };
        let (upper, lower) = (&first.text, &second.text);
        if authored[index] != authored[index - 1]
            || upper.is_empty
            || lower.is_empty
            || lower.style.page_break_before
            || upper.box_frame() != lower.box_frame()
        {
            second.separate_above = true;
            continue;
        }
        if authored[index] == Some(crate::layout::ParagraphBorders::default()) {
            second.joined_above = upper.style.fill.is_some() && lower.style.fill.is_some();
            continue;
        }
        let bottom = first.text.borders.bottom_outset();
        if let Some(last) = first.text.lines.last_mut() {
            last.height -= bottom;
        }
        first.text.borders.bottom = None;
        let top = second.text.borders.top_outset();
        if let Some(line) = second.text.lines.first_mut() {
            line.translate(0.0, -top);
            line.height -= top;
        }
        // The line between two paragraphs follows the space after the upper one, and
        // any further space before the lower one lies below the line.
        let between = second.text.borders.between.clone();
        if let Some(line) = &between {
            let after = first.text.style.spacing_after;
            let gap = collapsed_spacing(after, second.text.style.spacing_before);
            second.text.borders.space_below_between = gap - after;
            second.text.style.spacing_before = gap + line.space;
        }
        second.text.borders.top = between;
        let top = second.text.borders.top_outset();
        if let Some(line) = second.text.lines.first_mut() {
            line.translate(0.0, top);
            line.height += top;
        }
        second.joined_above = true;
    }
}
struct BlockBuilder<'builder, 'document, 'assets> {
    width: f64,
    styles: &'builder LayoutStyleResolver<'document>,
    measurer: &'builder mut TextMeasurer<'assets>,
    images: &'builder crate::media::ImageCatalog,
    blocks: Vec<Block>,
    numbers: &'builder mut BlockNumbers,
    in_cell: bool,
    flow_start: bool,
    pending_anchors: Vec<String>,
}
impl BlockBuilder<'_, '_, '_> {
    /// Lays out an element, or takes what the last layout has made of it if all is as it was.
    fn remembered(&mut self, element: &Element) -> Result<(), LayoutError> {
        let laid = memory::Laid::Element(element);
        let key = memory::key(laid, self.width, self.styles, self.images, |state| {
            (self.in_cell, self.flow_start, &self.pending_anchors).hash(state);
            self.styles.runs_about_objects.hash(state);
        });
        let Some(key) = key else {
            return self.element(element);
        };
        if let Some(kept) = self.measurer.memory.blocks(key) {
            self.blocks.extend(kept.blocks);
            self.flow_start = kept.flow_start;
            self.pending_anchors.clear();
            return Ok(());
        }
        let start = self.blocks.len();
        let earlier = self.measurer.take_warnings();
        self.element(element)?;
        let warnings = self.measurer.take_warnings();
        // Each layout gives its warnings anew.
        if warnings.is_empty() && self.pending_anchors.is_empty() {
            let kept = memory::KeptBlocks {
                blocks: self.blocks[start..].to_vec(),
                flow_start: self.flow_start,
            };
            self.measurer.memory.keep_blocks(key, kept);
        }
        self.measurer.warn_all(earlier.into_iter().chain(warnings));
        Ok(())
    }
    fn element(&mut self, element: &Element) -> Result<(), LayoutError> {
        if values::boolean(&element.attributes, super::captions::BEFORE) {
            self.flow_start = false;
        }
        match element.kind {
            ElementKind::Paragraph
            | ElementKind::Heading
            | ElementKind::Blockquote
            | ElementKind::Caption
            | ElementKind::Raw => self.paragraph(element)?,
            ElementKind::DefinitionList => {
                for paragraph in crate::block_content::definition_paragraphs(element, false) {
                    self.paragraph(&paragraph)?;
                }
                self.flow_start = false;
            }
            ElementKind::Divider => {
                let mut divider = super::dividers::Divider::prepare(element, self.styles);
                divider.anchors = std::mem::take(&mut self.pending_anchors);
                self.blocks.push(Block::Divider(divider));
                self.flow_start = false;
            }
            ElementKind::List | ElementKind::OrderedList => {
                self.pending_anchors.clear();
                self.list(element, 0, 0)?;
                self.flow_start = false;
            }
            ElementKind::Chart => {
                // Word cuts off a chart that is wider than its cell.
                let room = if self.in_cell {
                    f64::INFINITY
                } else {
                    self.width
                };
                let mut chart =
                    super::charts::ChartBlock::prepare(element, room, self.styles, self.measurer)?;
                chart.anchors = std::mem::take(&mut self.pending_anchors);
                if chart.height > 0.0 {
                    self.flow_start = false;
                }
                self.blocks.push(Block::Chart(chart.into()));
            }
            // A line states its place by its ends.
            ElementKind::Shape | ElementKind::Group | ElementKind::Line => {
                let mut drawing =
                    super::drawings::Drawing::prepare(element, self.styles, self.measurer)?;
                drawing.anchors = std::mem::take(&mut self.pending_anchors);
                self.blocks.push(Block::Drawing(drawing.into()));
                self.flow_start = false;
            }
            ElementKind::Image => {
                match super::images::ImageBlock::prepare(element, self.images, self.width) {
                    Ok(image) if wrap::floats(element) => {
                        let place = crate::drawings::place(&element.attributes).unwrap_or_default();
                        let mut drawing = super::drawings::Drawing::picture(image, element, place)?;
                        drawing.anchors = std::mem::take(&mut self.pending_anchors);
                        self.blocks.push(Block::Drawing(drawing.into()));
                    }
                    Ok(mut image) => {
                        image.anchors = std::mem::take(&mut self.pending_anchors);
                        let plain = self.styles.plain_paragraph();
                        if !explicit_before(&element.attributes) {
                            image.before = plain.spacing_before;
                        }
                        if !explicit_spacing(&element.attributes, "after") {
                            image.after = plain.spacing_after;
                        }
                        let is_placed = crate::drawings::place(&element.attributes).is_some();
                        if !self.in_cell && !is_placed && image.width > self.width + FIT_TOLERANCE {
                            self.measurer.warn(super::overflow::picture(element));
                        }
                        self.blocks
                            .push(match crate::drawings::place(&element.attributes) {
                                Some(place) => Block::Drawing(
                                    super::drawings::Drawing::picture(image, element, place)?
                                        .into(),
                                ),
                                None => Block::Image(Box::new(image)),
                            });
                    }
                    Err(_) => self.paragraph(&super::images::fallback(element))?,
                }
                self.flow_start = false;
            }
            ElementKind::Table => {
                let mut table = super::tables::prepare(
                    element,
                    self.width,
                    self.styles,
                    self.measurer,
                    self.images,
                    self.numbers,
                )?;
                table.anchors = std::mem::take(&mut self.pending_anchors);
                if wrap::Standing::of(element).is_some() && !self.in_cell {
                    let drawing = super::drawings::Drawing::table(&table, element)?;
                    self.blocks.push(Block::Drawing(drawing.into()));
                } else {
                    self.blocks.push(Block::Table(table.into()));
                }
                self.flow_start = false;
            }
            ElementKind::Break => {
                self.pending_anchors.clear();
                let kind = values::text(&element.attributes, "type");
                if kind == "line" {
                    // DOCX writes a line break between blocks as an empty
                    // paragraph.
                    self.paragraph(&empty_paragraph())?;
                    self.flow_start = false;
                } else {
                    self.flow_start = true;
                    self.blocks.push(Block::Break(kind));
                }
            }
            ElementKind::Math => {
                let mut paragraph = element.clone();
                paragraph.kind = ElementKind::Paragraph;
                paragraph
                    .attributes
                    .entry("alignment".into())
                    .or_insert(Value::String("center".into()));
                paragraph.children = vec![Content::Element(element.clone().into())];
                self.paragraph(&paragraph)?;
                if let Some(Block::Paragraph(paragraph)) = self.blocks.last_mut() {
                    paragraph.clear_fill_before = true;
                    paragraph.clear_fill_after = true;
                }
                self.flow_start = false;
            }
            _ => {
                return Err(LayoutError::Unsupported(format!(
                    "native document planning cannot place a standalone {}",
                    element.kind.as_text()
                )));
            }
        }
        Ok(())
    }
    fn source(
        &self,
        runs: Vec<TextRun>,
        marker: Option<[f64; 2]>,
    ) -> Option<Shared<super::around::Source>> {
        let is_kept = self.styles.runs_about_objects && !self.in_cell;
        is_kept.then(|| {
            let width = self.width;
            super::around::Source {
                runs,
                width,
                marker,
            }
            .into()
        })
    }
    fn paragraph(&mut self, original: &Element) -> Result<(), LayoutError> {
        let mut element = original.clone();
        if element.kind == ElementKind::Raw {
            element
                .attributes
                .entry("style".into())
                .or_insert(Value::String("Code".into()));
        }
        if element.kind == ElementKind::Blockquote {
            element
                .attributes
                .entry("style".into())
                .or_insert(Value::String("BlockQuote".into()));
        }
        if self.flow_start
            && element.kind == ElementKind::Heading
            && !explicit_before(&element.attributes)
        {
            element
                .attributes
                .insert("spacing_before".into(), Value::Number(0.0));
        }
        if element.kind == ElementKind::Paragraph {
            display_lone_equation(&mut element);
        }
        let mut style = self.styles.paragraph(&element);
        self.styles.hold_empty_span(&mut style, &element.children);
        let mut runs = resolve_inline(&element.children, &style.text, self.styles);
        super::images::load_line_pictures(&mut runs, self.images, self.width)?;
        if element.kind == ElementKind::Raw
            && values::boolean(&element.attributes, "preserve_space")
        {
            for run in &mut runs {
                run.preserve_space = true;
            }
        }
        if element.kind == ElementKind::Caption && !self.in_cell {
            let parent = match element.attributes.get(super::captions::PARENT) {
                Some(Value::Object(parent)) => parent.clone(),
                _ => Properties::new(),
            };
            let numbering = crate::captions::Numbering::resolve(
                &values::text(&element.attributes, super::captions::KIND),
                &element.attributes,
                &parent,
            );
            if let Some(number) = numbering
                .advance(&mut self.numbers.captions)
                .map_err(LayoutError::InvalidGeometry)?
            {
                let mut prefix_style = style.text.clone();
                prefix_style.measurement.variant = crate::measurement::FontVariant::from_emphasis(
                    true,
                    matches!(
                        prefix_style.measurement.variant,
                        crate::measurement::FontVariant::Italic
                            | crate::measurement::FontVariant::BoldItalic
                    ),
                );
                runs.insert(
                    0,
                    TextRun::new(
                        format!(
                            "{} {}{}",
                            numbering.label, number.formatted, numbering.separator
                        ),
                        prefix_style,
                    ),
                );
            }
        }
        if element.kind == ElementKind::Heading
            && let Some(marker) = self.numbers.headings.next(&element)?
        {
            let marker = TextRun::new(marker, style.text.clone());
            let width = self
                .measurer
                .measure(&marker.style.measurement, &marker.text, false)?
                .measurement
                .layout_width
                .max(0.0);
            let mut separator = TextRun::new(" ", style.text.clone());
            separator.synthetic_tab = true;
            separator.preserve_space = true;
            let marker_end = style.indent_left + style.first_line + width;
            let start = item_start(&style, marker_end);
            separator.fixed_advance = Some(start - marker_end);
            runs.splice(0..0, [marker, separator]);
        }
        let mut paragraph = plan_resolved_paragraph(
            style,
            self.styles.borders(&element),
            &runs,
            self.width,
            self.measurer,
            false,
        )?;
        if element.kind == ElementKind::Caption && runs.is_empty() {
            paragraph.lines.clear();
            paragraph.style.spacing_before = 0.0;
            paragraph.style.spacing_after = 0.0;
        }
        if paragraph.is_empty && !self.in_cell {
            if paragraph.style.line_height <= 0.0 {
                return Err(LayoutError::InvalidGeometry(
                    "blank paragraph line height must be positive",
                ));
            }
            for line in &mut paragraph.lines {
                line.width = paragraph.first_frame.width;
                line.height = paragraph.style.line_height;
                line.baseline = paragraph.style.line_height * 0.8;
            }
        }
        self.blocks
            .push(Block::Paragraph(Box::new(PreparedParagraph {
                anchors: {
                    let mut anchors = std::mem::take(&mut self.pending_anchors);
                    anchors.extend(super::references::leading_names(&element.children));
                    anchors
                },
                text: paragraph.into(),
                source: self.source(runs, None),
                meaning: super::Meaning::of(&element),
                marker: None,
                clear_fill_before: values::boolean(&element.attributes, super::captions::BEFORE),
                clear_fill_after: values::boolean(&element.attributes, super::captions::AFTER),
                joined_above: false,
                separate_above: false,
            })));
        self.flow_start = false;
        Ok(())
    }
    fn list(
        &mut self,
        list: &Element,
        fallback_level: usize,
        depth: usize,
    ) -> Result<(), LayoutError> {
        let start_index = self.blocks.len();
        let level = super::lists::level(&list.attributes, fallback_level);
        let geometry = ListGeometry::default().apply(&list.attributes);
        let ordered = list.kind == ElementKind::OrderedList;
        let mut cursor = ListCursor::new(list, level, geometry);
        let mut begins_list = true;
        for child in &list.children {
            let Content::Element(item) = child else {
                continue;
            };
            if item.kind != ElementKind::ListItem {
                continue;
            }
            let item_level = super::lists::level(&item.attributes, level);
            let item_geometry = geometry.item(&item.attributes, item_level);
            if !item_geometry.hanging.is_finite() || item_geometry.hanging < 0.0 {
                return Err(LayoutError::InvalidGeometry(
                    "list marker slot width must be non-negative and finite",
                ));
            }
            let mut attributes = item
                .children
                .iter()
                .find_map(|child| match child {
                    Content::Element(paragraph) if paragraph.kind == ElementKind::Paragraph => {
                        Some(paragraph.attributes.clone())
                    }
                    _ => None,
                })
                .unwrap_or_default();
            attributes.extend(item.attributes.clone());
            let mut unit_index = 0;
            for unit in list_item_units(item, &attributes, self.in_cell) {
                let (unit_attributes, children) = match unit {
                    ListItemUnit::Paragraph(attributes, children) => (attributes, children),
                    ListItemUnit::Nested(nested) => {
                        self.list(nested, item_level.saturating_add(1), depth + 1)?;
                        continue;
                    }
                };
                let mut attributes = attributes.clone();
                attributes.extend(unit_attributes);
                for owner in [item, list] {
                    crate::properties::inherit_list_spacing(&mut attributes, &owner.attributes);
                }
                let element = Element {
                    source_name: None,
                    source_location: None,
                    kind: ElementKind::Paragraph,
                    attributes,
                    children,
                };
                let mut style = self.styles.paragraph(&element);
                style.indent_left = item_geometry.left;
                if !self.in_cell || !explicit_spacing(&element.attributes, "after") {
                    style.spacing_after = item_geometry.after;
                }
                if self.in_cell {
                    style.first_line = 0.0;
                    if !explicit_before(&element.attributes) {
                        style.spacing_before = 0.0;
                    }
                }
                let mut runs = resolve_inline(&element.children, &style.text, self.styles);
                super::images::load_line_pictures(&mut runs, self.images, self.width)?;
                if runs.iter().all(|run| run.text.is_empty()) {
                    if runs.is_empty() {
                        runs.push(TextRun::new("", style.text.clone()));
                    }
                    runs[0].text = " ".into();
                    runs[0].preserve_space = true;
                }
                let task = item.attributes.contains_key("checked");
                if task && unit_index == 0 {
                    // Word and PowerPoint write the checkbox as an MS Gothic ballot box
                    // and a space at the start of the item's hanging first line.
                    style.first_line = -item_geometry.hanging;
                    let space = self
                        .measurer
                        .measure(&style.text.measurement, " ", false)?
                        .measurement
                        .layout_width;
                    let mut checkbox = TextRun::new(" ", style.text.clone());
                    let size = style.text.measurement.size_points;
                    checkbox.fixed_advance = Some(if size > 0.0 { size } else { 11.0 } + space);
                    checkbox.preserve_space = true;
                    let metrics = super::styles::builtin_word_line_metrics("MS Gothic");
                    checkbox.style.word_line_height = metrics.map(|(height, _)| height);
                    checkbox.style.word_line_descent = metrics.map(|(_, descent)| descent);
                    runs.insert(0, checkbox);
                }
                let kind = if task {
                    ListMarkerKind::Task
                } else if ordered {
                    ListMarkerKind::Ordered
                } else {
                    ListMarkerKind::Bullet
                };
                let mut marker_text = if task || unit_index > 0 {
                    String::new()
                } else if ordered {
                    cursor.next(&mut self.numbers.lists, item_level)?
                } else {
                    crate::numbering::bullet(&item.attributes, &list.attributes)
                        .unwrap_or_else(|| crate::numbering::bullet_of_level(item_level).into())
                };
                let marker_look = self.styles.list_marker(&element.children, &style.text);
                let text = if task {
                    None
                } else {
                    let mut marker_style = style.clone();
                    marker_style.alignment = "left".into();
                    marker_style.indent_left = 0.0;
                    marker_style.indent_right = 0.0;
                    marker_style.first_line = 0.0;
                    marker_style.text = marker_look.clone();
                    if !ordered {
                        marker_text = super::lists::set_bullet(
                            &mut marker_style.text,
                            &marker_text,
                            false,
                            self.measurer,
                        );
                    }
                    let measured = self
                        .measurer
                        .measure(&marker_style.text.measurement, &marker_text, false)?
                        .measurement
                        .layout_width;
                    let paragraph = plan_resolved_paragraph(
                        marker_style.clone(),
                        Default::default(),
                        &[TextRun::new(marker_text, marker_style.text)],
                        item_geometry.hanging.max(measured).max(1.0),
                        self.measurer,
                        false,
                    )?;
                    paragraph.lines.into_iter().next().map(|mut line| {
                        line.highlights.clear();
                        line.decorations.clear();
                        line
                    })
                };
                if let Some(marker) = text.as_ref().filter(|_| unit_index == 0) {
                    let marker_end = style.indent_left - item_geometry.hanging + marker.width;
                    style.first_line = item_start(&style, marker_end) - style.indent_left;
                }
                let marker_room = text
                    .as_ref()
                    .filter(|_| unit_index == 0)
                    .map(|marker| [item_geometry.hanging, marker.width]);
                let font_size = if marker_look.measurement.size_points > 0.0 {
                    marker_look.measurement.size_points
                } else {
                    11.0
                };
                let color = marker_look.color.clone();
                if unit_index == 0
                    && let Some(line) = &text
                    && let Some(marker) = line.fragments.first()
                    && runs
                        .iter()
                        .any(|run| run.style.word_ascent() < marker.style.word_ascent())
                {
                    // A bullet or a number shares in the height of the first line in Word.
                    let mut room = TextRun::new(" ", marker.style.clone());
                    room.fixed_advance = Some(0.0);
                    room.preserve_space = true;
                    room.style.list_marker = true;
                    runs.insert(0, room);
                }
                let paragraph = plan_resolved_paragraph(
                    style,
                    self.styles.borders(&element),
                    &runs,
                    self.width,
                    self.measurer,
                    false,
                )?;
                self.blocks
                    .push(Block::Paragraph(Box::new(PreparedParagraph {
                        anchors: {
                            let mut anchors = std::mem::take(&mut self.pending_anchors);
                            anchors.extend(super::references::leading_names(&element.children));
                            anchors
                        },
                        text: paragraph.into(),
                        source: self.source(runs, marker_room),
                        meaning: super::Meaning::item(super::ItemPlace {
                            depth,
                            is_ordered: ordered,
                            begins_list: std::mem::take(&mut begins_list),
                            begins_item: unit_index == 0,
                        }),
                        marker: (unit_index == 0).then_some(PreparedMarker {
                            hanging: item_geometry.hanging,
                            marker: ListMarker {
                                kind,
                                checked: values::boolean(&item.attributes, "checked"),
                                slot: [0.0; 4],
                                baseline: 0.0,
                                font_size,
                                color,
                                text,
                            },
                        }),
                        clear_fill_before: false,
                        clear_fill_after: false,
                        joined_above: false,
                        separate_above: false,
                    })));
                unit_index += 1;
            }
        }
        if depth == 0 {
            if let Some(Block::Paragraph(paragraph)) = self.blocks.get_mut(start_index) {
                paragraph.clear_fill_before = true;
            }
            if self.blocks.len() > start_index
                && let Some(Block::Paragraph(paragraph)) = self.blocks.last_mut()
            {
                paragraph.clear_fill_after = true;
            }
        }
        Ok(())
    }
}
/// Word displays an equation that stands alone in its paragraph, centred and
/// in display style.
fn display_lone_equation(paragraph: &mut Element) {
    let mut contents = paragraph
        .children
        .iter_mut()
        .filter(|content| !matches!(content, Content::Text(text) if text.trim().is_empty()));
    let (Some(Content::Element(equation)), None) = (contents.next(), contents.next()) else {
        return;
    };
    if equation.kind != ElementKind::Math {
        return;
    }
    if crate::properties::text(&equation.attributes, "display") != "block" {
        equation
            .attributes
            .insert("display".into(), Value::String("block".into()));
    }
    paragraph
        .attributes
        .entry("alignment".into())
        .or_insert(Value::String("center".into()));
}

fn explicit_before(properties: &Properties) -> bool {
    properties.contains_key("spacing_before")
        || matches!(properties.get("spacing"),Some(Value::Object(spacing))if spacing.contains_key("before")||spacing.contains_key("spacing_before"))
}

fn explicit_spacing(properties: &Properties, name: &str) -> bool {
    properties.contains_key(&format!("spacing_{name}"))
        || matches!(properties.get("spacing"),Some(Value::Object(spacing)) if spacing.contains_key(name)||spacing.contains_key(&format!("spacing_{name}")))
}

/// Preserve block order within cell list items while retaining ordinary document list flow.
enum ListItemUnit<'source> {
    Paragraph(Properties, Vec<Content>),
    Nested(&'source Element),
}
fn list_item_units<'source>(
    item: &'source Element,
    attributes: &Properties,
    in_cell: bool,
) -> Vec<ListItemUnit<'source>> {
    let mut output = Vec::new();
    let mut pending = Vec::new();
    let mut nested_lists = Vec::new();
    for child in &item.children {
        if let Content::Element(nested) = child
            && matches!(nested.kind, ElementKind::List | ElementKind::OrderedList)
        {
            if in_cell {
                if output.is_empty()
                    || pending
                        .iter()
                        .any(|node| !matches!(node, Content::Text(text) if text.trim().is_empty()))
                {
                    output.extend(
                        crate::tables::paragraph_units(&pending).into_iter().map(
                            |(attributes, content)| ListItemUnit::Paragraph(attributes, content),
                        ),
                    );
                }
                pending.clear();
                output.push(ListItemUnit::Nested(nested));
            } else {
                nested_lists.push(&**nested);
            }
        } else {
            pending.push(child.clone());
        }
    }
    if in_cell {
        if output.is_empty()
            || pending
                .iter()
                .any(|node| !matches!(node, Content::Text(text) if text.trim().is_empty()))
        {
            output.extend(
                crate::tables::paragraph_units(&pending)
                    .into_iter()
                    .map(|(attributes, content)| ListItemUnit::Paragraph(attributes, content)),
            );
        }
    } else {
        output.push(ListItemUnit::Paragraph(attributes.clone(), pending));
        output.extend(nested_lists.into_iter().map(ListItemUnit::Nested));
    }
    output
}
