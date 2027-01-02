//! The headers and the footers, whose blocks are laid out as those of the body are,
//! over the full width of the text.
use super::{
    DocumentTextPlan, FlowCursor, LayoutError, LayoutStyleResolver, PageGeometry, PageOperation,
    TextPage,
    blocks::prepare_content,
    columns::ColumnSeparators,
    document::{PlacementContext, place_blocks},
    tolerances::FIT_TOLERANCE,
};
use crate::{
    measurement::TextMeasurer,
    media::ImageCatalog,
    model::{
        Content, Document, Element, ElementKind, HeaderFooter, Properties, Section, Unit, Value,
    },
};

/// The height of the paragraph with which Word closes a story after a table.
const CLOSING_HEIGHT: f64 = 1.0;
/// More than any story is high.
const UNBOUNDED: f64 = 1e6;

/// The page of a story: its geometry, its number and the number of all pages.
type PlaceInDocument = (PageGeometry, usize, usize);

/// What lays out the blocks of a story.
pub(super) struct StoryLayout<'scope, 'document, 'source> {
    pub styles: &'scope LayoutStyleResolver<'document>,
    pub measurer: &'scope mut TextMeasurer<'source>,
    pub images: &'scope ImageCatalog,
}

/// The blocks of a header or a footer below each other, from a top of zero.
struct Story {
    page: TextPage,
    /// The height with the space after the last block.
    height: f64,
}

pub(super) fn place(
    plan: &mut DocumentTextPlan,
    sections: &[Section],
    layout: &mut StoryLayout<'_, '_, '_>,
    layered: &[bool],
) -> Result<(), LayoutError> {
    let total = plan.pages.len().max(1);
    for (index, page) in plan.pages.iter_mut().enumerate() {
        if page.is_left_empty {
            continue;
        }
        let geometry = page.geometry.unwrap_or(plan.geometry);
        let is_first = geometry.page_margins.is_first(index + 1);
        let body = page.operations.len();
        let section = &sections[page.section_index];
        for (is_header, story) in [(true, &section.header), (false, &section.footer)] {
            let story = story.on_page(is_first, page.page_number);
            let place = (geometry, page.page_number, total);
            let (mut laid, is_whole) = layout.placed(story, is_header, place)?;
            if !is_whole {
                let name = if is_header { "header" } else { "footer" };
                plan.warnings
                    .push(format!("{name} content exceeds its reserved area"));
            }
            laid.anchors.clear();
            for line in &mut laid.lines {
                for fragment in &mut line.line.fragments {
                    fragment.anchors.clear();
                }
            }
            let decoration = super::Part::of(super::Role::Decoration);
            page.within(&[decoration], |page| page.append_content(laid));
        }
        // Word paints the header and the footer first, so that a drawing of the
        // page covers them, even one that lies behind the text.
        if layered.get(index) == Some(&true) {
            page.operations.rotate_left(body);
        }
    }
    Ok(())
}

/// Where the lines of a header or a footer stand on a page, and its pictures.
pub(crate) struct StoryPlaces {
    pub baselines: Vec<f64>,
    pub pictures: Vec<[f64; 4]>,
}

pub(crate) fn places(
    story: &HeaderFooter,
    is_header: bool,
    place: PlaceInDocument,
    document: &Document,
    measurer: &mut TextMeasurer<'_>,
    images: &ImageCatalog,
) -> Result<StoryPlaces, LayoutError> {
    let mut styles = LayoutStyleResolver::new(document);
    styles.measure_font_line_heights(measurer);
    let mut layout = StoryLayout {
        styles: &styles,
        measurer,
        images,
    };
    let (page, _) = layout.placed(story, is_header, place)?;
    let pictures = page.operations.iter().filter_map(|operation| {
        if let PageOperation::Image(image) = operation {
            Some(image.bounds)
        } else {
            None
        }
    });
    Ok(StoryPlaces {
        pictures: pictures.collect(),
        baselines: page.lines.iter().map(|line| line.line.baseline).collect(),
    })
}

fn declared_height(properties: &Properties) -> f64 {
    let height = properties.get("height");
    height.and_then(super::style_values::points).unwrap_or(0.0)
}

fn first_number(section: &Section) -> usize {
    crate::properties::number(&section.page_numbering, "start")
        .unwrap_or(1.0)
        .max(0.0) as usize
}

impl StoryLayout<'_, '_, '_> {
    /// Word begins the body below a header taller than its margin and ends it above
    /// such a footer, as its export of the headers-and-footers probe shows. The
    /// function raises the height of each story of each section to the height of
    /// its blocks on the first page of the section, so that the page geometry
    /// reserves the story.
    pub fn reserve_heights(
        &mut self,
        sections: &mut [Section],
        total: usize,
    ) -> Result<(), LayoutError> {
        for section in sections {
            let place = (
                PageGeometry::from_section(section)?,
                first_number(section),
                total,
            );
            for (story, style_name) in [
                (&mut section.header, "Header"),
                (&mut section.footer, "Footer"),
            ] {
                for (properties, content) in story.all_mut() {
                    let height = self.lay_out(content, style_name, place)?.height;
                    if height > declared_height(properties) {
                        // The page geometry holds whole twips, so the height rises to
                        // the next whole twip lest the last line lose its room.
                        properties.insert(
                            "height".into(),
                            Value::Length {
                                value: (height * 20.0).ceil() / 20.0,
                                unit: Unit::Point,
                            },
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// The height of the footer of a section on each page of the document.
    pub fn footer_heights(
        &mut self,
        section: &Section,
        geometry: PageGeometry,
        total: usize,
    ) -> Result<Vec<f64>, LayoutError> {
        let total = total.max(1);
        (0..total)
            .map(|index| {
                let place = (geometry, first_number(section) + index, total);
                let story = section.footer.on_page(false, place.1);
                let footer = self.lay_out(&story.content, "Footer", place)?;
                Ok(declared_height(&story.properties).max(footer.height))
            })
            .collect()
    }

    /// A header or a footer at its place, and whether the page has room for all of it.
    fn placed(
        &mut self,
        story: &HeaderFooter,
        is_header: bool,
        place: PlaceInDocument,
    ) -> Result<(TextPage, bool), LayoutError> {
        let geometry = place.0;
        let style_name = if is_header { "Header" } else { "Footer" };
        let Story { page, height } = self.lay_out(&story.content, style_name, place)?;
        let (available, top) = if is_header {
            let top = geometry.header_space;
            (geometry.margin_top - top, top)
        } else {
            let foot = geometry.footer_space;
            (
                geometry.margin_bottom - foot,
                geometry.height - foot - height,
            )
        };
        let mut output = TextPage::default();
        output.append_content_at(page, [0.0, top]);
        Ok((output, height <= available.max(0.0) + FIT_TOLERANCE))
    }

    fn lay_out(
        &mut self,
        content: &[Content],
        style_name: &str,
        (geometry, page_number, total): PlaceInDocument,
    ) -> Result<Story, LayoutError> {
        let mut content = in_paragraphs(content, style_name);
        super::fields::resolve(&mut content, page_number, total, None, &Default::default());
        let prepared = prepare_content(
            &content,
            geometry.content_width(),
            self.styles,
            self.measurer,
            self.images,
            &mut Default::default(),
            false,
        )?;
        let mut pages = vec![TextPage::default()];
        let mut cursor = FlowCursor {
            page_number: 1,
            ..Default::default()
        };
        let mut pending_spacing = 0.0;
        place_blocks(
            &prepared.blocks,
            PlacementContext {
                measurer: self.measurer,
                obstacles: &mut Default::default(),
                geometry: PageGeometry {
                    height: UNBOUNDED,
                    margin_top: 0.0,
                    margin_bottom: 0.0,
                    column_count: 1,
                    ..geometry
                },
                boundary: None,
                notes: &mut Default::default(),
                kept_with_next: &prepared.kept_with_next,
            },
            &mut pages,
            &mut cursor,
            &mut ColumnSeparators::default(),
            &mut pending_spacing,
            &mut Vec::new(),
        )?;
        let last = content.iter().rev().find(|node| node.is_meaningful());
        let ends_with_table =
            matches!(last, Some(Content::Element(last)) if last.kind == ElementKind::Table);
        let closing = if ends_with_table { CLOSING_HEIGHT } else { 0.0 };
        let mut page = pages.swap_remove(0);
        page.compose();
        Ok(Story {
            page,
            height: cursor.y + pending_spacing + closing,
        })
    }
}

/// The content of a story with its loose text in paragraphs, which have the style of
/// the story where they name none.
fn in_paragraphs(content: &[Content], style_name: &str) -> Vec<Content> {
    let paragraph = |node: &Content| {
        let mut paragraph = match node {
            Content::Element(element) if element.kind == ElementKind::Paragraph => element.clone(),
            Content::Element(element) if element.is_block() => return node.clone(),
            _ => Element {
                source_name: None,
                source_location: None,
                kind: ElementKind::Paragraph,
                attributes: Default::default(),
                children: vec![node.clone()],
            }
            .into(),
        };
        if crate::properties::text(&paragraph.attributes, "style").is_empty() {
            let style = Value::String(style_name.into());
            paragraph.attributes.insert("style".into(), style);
        }
        Content::Element(paragraph)
    };
    content.iter().map(paragraph).collect()
}
