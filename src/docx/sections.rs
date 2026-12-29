//! Section boundaries and independently related header/footer parts.
use super::{
    Error, configuration,
    document::{DocumentState, write_blocks},
    styles::Styles,
    values, xml,
};
use crate::layout::{LayoutError, PageGeometry};
use crate::model::{Content, Document, Element, ElementKind, HeaderFooter, Section, Unit, Value};

pub(super) struct StoryPart {
    pub kind: &'static str,
    pub name: String,
    pub content: String,
    pub relationships: Option<String>,
}

/// The properties of a paragraph of negligible height.
macro_rules! collapsed {
    () => {
        concat!(
            r#"<w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/>"#,
            r#"<w:rPr><w:sz w:val="2"/><w:szCs w:val="2"/></w:rPr>"#
        )
    };
}
/// Word ends every story and every table cell with a paragraph and inserts one in
/// the style's spacing after a final table, which native layout does not. The
/// inserted paragraph is therefore written explicitly, collapsed to a negligible
/// height, so that it cannot carry the document onto a further page.
pub(super) const CLOSING_PARAGRAPH: &str = concat!("<w:p><w:pPr>", collapsed!(), "</w:pPr></w:p>");

/// Closes the blocks of a story that end with a table. A table cell is closed
/// by its own writer, since a cell may not be empty either.
pub(super) fn close_final_table(blocks: &mut String) {
    if blocks.ends_with("</w:tbl>") {
        blocks.push_str(CLOSING_PARAGRAPH);
    }
}

/// Writes the blocks of a story other than the body: a header, a footer, a note,
/// a comment or a text box.
pub(super) fn write_story_blocks(
    content: &[Content],
    styles: &Styles<'_>,
    state: &mut DocumentState,
) -> Result<String, Error> {
    let mut blocks = write_blocks(content, styles, state)?;
    close_final_table(&mut blocks);
    Ok(blocks)
}

/// Writes the parts of a document, among which stand the planned pages without a
/// body, or its sections where all of it is text.
pub(super) fn write(
    document: &Document,
    mut planned: Option<super::pages::Planned<'_>>,
    measurer: &mut crate::measurement::TextMeasurer<'_>,
    styles: &Styles<'_>,
    state: &mut DocumentState,
) -> Result<String, Error> {
    // Word opens a page that has no room for text, where nothing can be fitted.
    let column_width = |geometry: Result<PageGeometry, LayoutError>| {
        geometry.map_or(f64::INFINITY, |geometry| geometry.column_width())
    };
    if planned.is_none() && document.sections.is_empty() {
        state.resources.picture_width = column_width(PageGeometry::from_document(document));
        let mut body = write_blocks(&document.content, styles, state)?;
        close_final_table(&mut body);
        body.push_str(&configuration::section_properties(document)?);
        return Ok(body);
    }
    let mut body = String::new();
    // Which of the stories for the several pages the section before has.
    let mut written_headers = [false; 3];
    let mut written_footers = [false; 3];
    let sections = planned
        .as_ref()
        .map_or(&document.sections[..], |planned| planned.parts);
    let mut stories = sections.iter().flat_map(Section::stories);
    let has_even_pages = stories.any(|story| story.even.is_some());
    state.resources.has_even_pages = has_even_pages;
    for (index, section) in sections.iter().enumerate() {
        state.resources.picture_width = column_width(PageGeometry::from_section(section));
        // The one paragraph of a page without a body anchors its objects.
        let mut anchors = String::new();
        let page = planned
            .as_mut()
            .filter(|_| section.body == Some(false))
            .and_then(|planned| planned.pages.next_slide());
        let backdrop = planned
            .as_mut()
            .filter(|planned| planned.backdrops[index].is_some())
            .and_then(|planned| planned.backgrounds.next_slide());
        // The page or what lies behind the text, with what it is written from.
        let behind = planned.as_ref().and_then(|planned| {
            let page = page.as_ref().map(|page| (page, &planned.pages));
            page.or_else(|| Some((backdrop.as_ref()?, &planned.backgrounds)))
        });
        if let Some((page, pages)) = behind.filter(|_| page.is_some()) {
            anchors = pages.write(page, document, measurer, state)?;
        } else {
            body.push_str(&write_blocks(&section.content, styles, state)?);
        }
        let mut prefix = String::new();
        let is_titled = section.stories().any(|story| story.first.is_some());
        for (kind, story, written) in [
            ("header", &section.header, &mut written_headers),
            ("footer", &section.footer, &mut written_footers),
        ] {
            let background =
                behind.filter(|(page, _)| kind == "header" && page.background.is_stated());
            // A section inherits what it leaves out from the section before it.
            for (index, (pages, story)) in [
                ("default", Some(story)),
                ("first", is_titled.then(|| story.on_page(true, 1))),
                ("even", has_even_pages.then(|| story.on_page(false, 2))),
            ]
            .into_iter()
            .enumerate()
            {
                let Some(story) = story else { continue };
                let has_own = !story.content.is_empty() || background.is_some();
                if !has_own && !written[index] {
                    continue;
                }
                written[index] = has_own;
                let background = |state: &mut DocumentState| match background {
                    Some((page, pages)) => pages.background(page, document, measurer, state),
                    None => Ok(String::new()),
                };
                let relationship = write_story(kind, story, background, styles, state)?;
                prefix.push_str(&format!(
                    r#"<w:{kind}Reference w:type="{pages}" r:id="{relationship}"/>"#
                ));
            }
        }
        if !section.start.is_empty() {
            let start = match section.start.as_str() {
                "continuous" => "continuous",
                "even_page" => "evenPage",
                "odd_page" => "oddPage",
                "next_column" => "nextColumn",
                _ => "nextPage",
            };
            prefix.push_str(&format!(r#"<w:type w:val="{start}"/>"#));
        }
        let geometry = geometry_document(document, section)?;
        let numbering = page_numbering(section)?;
        let alignment = crate::properties::text(&section.section_properties, "vertical_alignment");
        let suffix = if alignment.is_empty() {
            None
        } else {
            values::vertical_alignment(&alignment, "section")
        }
        .map(|alignment| format!(r#"<w:vAlign w:val="{alignment}"/>"#))
        .unwrap_or_default()
            + if is_titled { "<w:titlePg/>" } else { "" };
        let properties = configuration::section_geometry(&geometry, &prefix, &numbering, &suffix)?;
        if section.body == Some(false) {
            let is_last = index + 1 == sections.len();
            let (within, behind) = if is_last {
                ("", properties.as_str())
            } else {
                (properties.as_str(), "")
            };
            body.push_str(&format!(
                "<w:p><w:pPr>{}{within}</w:pPr>{anchors}</w:p>{behind}",
                collapsed!()
            ));
        } else if index + 1 == sections.len() {
            close_final_table(&mut body);
            body.push_str(&properties);
        } else {
            // Word gives the paragraph that carries a section break no height, unless
            // the paragraph follows a table.
            let height = if body.ends_with("</w:tbl>") {
                collapsed!()
            } else {
                ""
            };
            body.push_str(&format!("<w:p><w:pPr>{height}{properties}</w:pPr></w:p>"));
        }
    }
    Ok(body)
}

fn geometry_document(document: &Document, section: &Section) -> Result<Document, Error> {
    let mut geometry = Document {
        properties: document.properties.clone(),
        page: section.page.clone(),
        margin: section.margin.clone(),
        columns: section.columns.clone(),
        ..Document::default()
    };
    for (side, kind, story) in [
        ("top", "header", &section.header),
        ("bottom", "footer", &section.footer),
    ] {
        if !geometry.margin.contains_key(kind)
            && let Some(distance) = story.properties.get("distance")
        {
            geometry.margin.insert(kind.into(), distance.clone());
        }
        if let Some(height) = story.properties.get("height") {
            let height = values::twips(height)?;
            let distance = geometry
                .margin
                .get(kind)
                .map(values::twips)
                .transpose()?
                .unwrap_or(720);
            let margin = geometry
                .margin
                .get(side)
                .map(values::twips)
                .transpose()?
                .unwrap_or(1440);
            geometry.margin.insert(
                side.into(),
                Value::Length {
                    value: margin.max(height + distance) as f64 / 20.0,
                    unit: Unit::Point,
                },
            );
        }
    }
    Ok(geometry)
}

fn page_numbering(section: &Section) -> Result<String, Error> {
    let start = crate::properties::number(&section.page_numbering, "start")
        .or_else(|| crate::properties::boolean(&section.page_numbering, "restart").then_some(1.0));
    let format = crate::properties::text(&section.page_numbering, "format");
    if start.is_none() && format.is_empty() {
        return Ok(String::new());
    }
    let mut result = String::from("<w:pgNumType");
    if let Some(start) = start {
        result.push_str(&format!(r#" w:start="{start}""#));
    }
    if !format.is_empty() {
        let format = match format.as_str() {
            "lower_alpha" => "lowerLetter",
            "upper_alpha" => "upperLetter",
            "lower_roman" => "lowerRoman",
            "upper_roman" => "upperRoman",
            _ => "decimal",
        };
        result.push_str(&format!(r#" w:fmt="{format}""#));
    }
    result.push_str("/>");
    Ok(result)
}

fn write_story(
    kind: &'static str,
    story: &HeaderFooter,
    background: impl FnOnce(&mut DocumentState) -> Result<String, Error>,
    styles: &Styles<'_>,
    state: &mut DocumentState,
) -> Result<String, Error> {
    let number = state
        .resources
        .stories
        .iter()
        .filter(|story| story.kind == kind)
        .count()
        + 1;
    let name = format!("{kind}{number}.xml");
    let relationship = state.resources.story(kind, &name);
    let parent = state.resources.enter_story();
    let style = if kind == "header" { "Header" } else { "Footer" };
    let tag = if kind == "header" { "hdr" } else { "ftr" };
    let mut content = story.content.clone();
    if content.is_empty() {
        content.push(Content::Element(
            Element {
                source_name: None,
                source_location: None,
                kind: ElementKind::Paragraph,
                attributes: Default::default(),
                children: Vec::new(),
            }
            .into(),
        ));
    }
    for child in &mut content {
        if let Content::Element(element) = child
            && element.kind == ElementKind::Paragraph
            && crate::properties::text(&element.attributes, "style").is_empty()
        {
            element
                .attributes
                .insert("style".into(), Value::String(style.into()));
        }
    }
    let written = background(state).and_then(|background| {
        let blocks = write_story_blocks(&content, styles, state)?;
        // The background is anchored in the first paragraph, of which it is no
        // text.
        let end = blocks
            .find("</w:pPr>")
            .map(|start| start + "</w:pPr>".len());
        Ok(match end.filter(|_| !background.is_empty()) {
            Some(end) => format!("{}{background}{}", &blocks[..end], &blocks[end..]),
            None => blocks,
        })
    });
    let relationships = state.resources.leave_story(parent)?;
    let content = format!(
        "{}<w:{tag}{}>{}</w:{tag}>",
        xml::HEADER,
        xml::ROOT_ATTRIBUTES,
        written?
    );
    state.resources.stories.push(StoryPart {
        kind,
        name,
        content,
        relationships,
    });
    Ok(relationship)
}

pub(super) fn field_number_format(format: &str) -> &'static str {
    match format {
        "lower_alpha" => "alphabetic",
        "upper_alpha" => "ALPHABETIC",
        "lower_roman" => "roman",
        "upper_roman" => "ROMAN",
        _ => "ARABIC",
    }
}
