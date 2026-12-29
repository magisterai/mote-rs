//! The widths of a table of fixed layout that states none for some column. Word
//! takes them from the file, which therefore holds those that the layout measures.
use super::super::Error;
use crate::{
    layout::{LayoutStyleResolver, PageGeometry},
    measurement::TextMeasurer,
    media::ImageCatalog,
    model::{Content, Document, Element, ElementKind, Unit, Value},
    properties::text,
    tables,
};
use std::borrow::Cow;

/// Returns the document with a width in each cell of such tables.
pub(in crate::docx) fn stated<'document>(
    document: &'document Document,
    measurer: &mut TextMeasurer<'_>,
    load: impl FnOnce() -> ImageCatalog,
) -> Result<Cow<'document, Document>, Error> {
    let sections = crate::presentation::pages::sections(document);
    if !sections
        .iter()
        .any(|section| lacks(&section.content, document))
    {
        return Ok(Cow::Borrowed(document));
    }
    let mut output = document.clone();
    let mut images = load();
    let styles = LayoutStyleResolver::new(document);
    let mut complete = |content: &mut Vec<Content>, geometry: PageGeometry| {
        images.prepare_all(content);
        let width = geometry.column_width();
        state(content, width, &styles, measurer, &images)
    };
    let geometries = sections
        .iter()
        .map(PageGeometry::from_section)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| Error::InvalidValue(error.to_string()))?;
    if output.sections.is_empty() {
        complete(&mut output.content, geometries[0])?;
    }
    for (section, geometry) in output.sections.iter_mut().zip(geometries) {
        if section.body.unwrap_or(document.body()) {
            complete(&mut section.content, geometry)?;
        }
    }
    Ok(Cow::Owned(output))
}

fn lacks(content: &[Content], document: &Document) -> bool {
    content.iter().any(|node| match node {
        Content::Element(element) if element.kind == ElementKind::Table => {
            lacks_width(element, document)
        }
        Content::Element(element) if element.kind == ElementKind::Figure => {
            lacks(&element.children, document)
        }
        _ => false,
    })
}

/// Whether the layout of a table is fixed, and a row has a cell without a width.
fn lacks_width(table: &Element, document: &Document) -> bool {
    let style = tables::styles::resolved(document, &text(&table.attributes, "style"));
    let layout = table
        .attributes
        .get("layout")
        .or_else(|| style.get("layout"));
    layout.is_some_and(|layout| layout.to_text() == "fixed")
        && tables::styles::table_property(table, &style, "width").is_none()
        && tables::rows(table)
            .iter()
            .all(|row| cells(row).any(|cell| !cell.attributes.contains_key("width")))
}

fn cells(row: &Element) -> impl Iterator<Item = &Element> {
    row.children.iter().filter_map(|node| match node {
        Content::Element(cell) if cell.kind == ElementKind::Cell => Some(&**cell),
        _ => None,
    })
}

fn state(
    content: &mut [Content],
    available: f64,
    styles: &LayoutStyleResolver<'_>,
    measurer: &mut TextMeasurer<'_>,
    images: &ImageCatalog,
) -> Result<(), Error> {
    for node in content {
        let Content::Element(element) = node else {
            continue;
        };
        if element.kind == ElementKind::Figure {
            state(&mut element.children, available, styles, measurer, images)?;
        }
        if element.kind != ElementKind::Table || !lacks_width(element, styles.document) {
            continue;
        }
        let widths =
            crate::layout::table_column_widths(element, available, styles, measurer, images)
                .map_err(|error| Error::InvalidValue(error.to_string()))?;
        let grid = tables::grid(element).map_err(Error::InvalidValue)?;
        let places: Vec<Vec<f64>> = grid
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .enumerate()
                    .filter_map(|(column, cell)| Some((column, cell.as_ref()?)))
                    .filter(|(column, cell)| !cell.continuation && cell.origin_column == *column)
                    .map(|(column, cell)| widths[column..column + cell.column_span].iter().sum())
                    .collect()
            })
            .collect();
        let rows = element.children.iter_mut().filter_map(|node| match node {
            Content::Element(row) if row.kind == ElementKind::Row => Some(row),
            _ => None,
        });
        for (row, places) in rows.zip(places) {
            let cells = row.children.iter_mut().filter_map(|node| match node {
                Content::Element(cell) if cell.kind == ElementKind::Cell => Some(cell),
                _ => None,
            });
            for (cell, width) in cells.zip(places) {
                let unit = Unit::Point;
                let width = Value::Length { value: width, unit };
                cell.attributes.insert("width".into(), width);
            }
        }
    }
    Ok(())
}
