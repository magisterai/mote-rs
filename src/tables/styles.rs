use crate::{
    model::{Document, Element, Properties, StyleDeclaration, Value},
    properties as property_values,
};
use std::collections::BTreeSet;

pub(crate) fn declared(style: &StyleDeclaration) -> Properties {
    let mut properties = style.properties.clone();
    properties.remove("paragraph");
    properties.remove("run");
    properties.remove("table");
    if let Some(table) = property_values::object(&style.properties, "table") {
        properties.extend(table.clone());
    }
    properties
}
pub(crate) fn resolved(document: &Document, name: &str) -> Properties {
    let mut chain = Vec::new();
    let mut seen = BTreeSet::new();
    let mut current = name.to_owned();
    loop {
        let declaration = document.find_style(&current).map(|(_, style)| style);
        let Some(style) = declaration else { break };
        if !seen.insert(style.name.clone()) {
            break;
        }
        chain.push(style);
        current = property_values::text(&style.properties, "based_on");
    }
    let mut properties = Properties::new();
    for style in chain.into_iter().rev() {
        property_values::merge(&mut properties, &declared(style));
    }
    properties
}
/// Returns a property of a table as a whole, its width or its alignment: the
/// value that the table states, or else the value that its style states.
pub(crate) fn table_property<'table>(
    table: &'table Element,
    style: &'table Properties,
    name: &str,
) -> Option<&'table Value> {
    table.attributes.get(name).or_else(|| style.get(name))
}
pub(crate) fn bands(properties: &Properties) -> (bool, bool) {
    let Some(banding) = property_values::object(properties, "banding") else {
        return (false, false);
    };
    (
        property_values::boolean(banding, "rows")
            || region(banding, "odd")
            || region(banding, "even"),
        property_values::boolean(banding, "columns")
            || region(banding, "odd_column")
            || region(banding, "even_column"),
    )
}
/// The band of a row or a column: 0 for an odd and 1 for an even one. A first row or
/// column that the style sets apart belongs to none, and the count begins behind it.
pub(crate) fn band(style: &Properties, first: &str, index: usize) -> Option<usize> {
    index
        .checked_sub(usize::from(region(style, first)))
        .map(|index| index % 2)
}
pub(crate) fn region(properties: &Properties, name: &str) -> bool {
    property_values::object(properties, name).is_some_and(|region| !region.is_empty())
}
/// The properties that the style of a table and that of a cell give a cell by its place, from the
/// weakest.
pub(crate) fn regions(
    document: &Document,
    style: &Properties,
    cell: &Element,
    row: usize,
    row_count: usize,
) -> Vec<Properties> {
    let mut regions = vec![style.clone()];
    if let Some(banding) = property_values::object(style, "banding") {
        let name = band(style, "first_row", row).map(|band| ["odd", "even"][band]);
        if let Some(band) = name.and_then(|name| property_values::object(banding, name)) {
            regions.push(band.clone());
        }
    }
    let cell_style = resolved(document, &property_values::text(&cell.attributes, "style"));
    for properties in [style, &cell_style] {
        for (name, applies) in [("first_row", row == 0), ("last_row", row + 1 == row_count)] {
            if applies && let Some(region) = property_values::object(properties, name) {
                regions.push(region.clone());
            }
        }
    }
    regions
}
pub(crate) fn text(
    document: &Document,
    style: &Properties,
    cell: &Element,
    row: usize,
    row_count: usize,
) -> Properties {
    let mut text = Properties::new();
    for region in regions(document, style, cell, row, row_count) {
        if let Some(properties) = property_values::object(&region, "text") {
            text.extend(properties.clone());
        }
    }
    text
}
