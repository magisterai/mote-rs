//! The vertical alignment of a section on its pages. Word divides the room that the
//! text of a page leaves free, the space after its last paragraph included.
use super::{PageGeometry, PageOperation, TextPage};
use crate::model::Section;
use std::collections::BTreeMap;

/// The share of the free room above the text, for a section that aligns it.
pub(super) fn share_above(section: &Section) -> Option<f64> {
    let alignment = crate::properties::text(&section.section_properties, "vertical_alignment");
    match alignment.as_str() {
        "center" | "middle" => Some(0.5),
        "bottom" => Some(1.0),
        _ => None,
    }
}

/// Moves the text of the pages down. `reaches` states how low the flow reaches on
/// a page. Word leaves a page with footnotes as it is, and so do drawings with a
/// place on the page.
pub(super) fn align(
    pages: &mut [TextPage],
    first_page: usize,
    reaches: &BTreeMap<usize, f64>,
    geometry: PageGeometry,
    share: f64,
) {
    for (index, page) in pages.iter_mut().enumerate() {
        if page.note_body_bottom.is_some() {
            continue;
        }
        let geometry = geometry.on_page(first_page + index);
        let lines = page.lines.iter().map(|line| line.top + line.line.height);
        let reach = lines
            .chain(reaches.get(&(first_page + index)).copied())
            .fold(geometry.margin_top, f64::max);
        let offset = (geometry.content_bottom() - reach) * share;
        if offset <= 0.0 {
            continue;
        }
        let text = TextPage {
            lines: std::mem::take(&mut page.lines),
            anchors: std::mem::take(&mut page.anchors),
            operations: std::mem::take::<Vec<PageOperation>>(&mut page.operations),
            ..Default::default()
        };
        page.append_content_at(text, [0.0, offset]);
    }
}
