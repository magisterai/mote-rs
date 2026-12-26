//! A source may hold a document and a presentation. Each output takes the part
//! that is its own, and a warning tells of the part that it leaves out.
use crate::{
    model::{Content, Document, ElementKind},
    properties::text,
};
use std::borrow::Cow;

/// Returns the document without its slides, and a warning that counts them.
pub(crate) fn without_slides(document: &Document) -> (Cow<'_, Document>, Option<String>) {
    let count = count(&document.content);
    if count == 0 {
        return (Cow::Borrowed(document), None);
    }
    let mut remaining = document.clone();
    remaining.content.retain(|node| !is_slide(node));
    for section in &mut remaining.sections {
        section.content.retain(|node| !is_slide(node));
    }
    let warning = match count {
        1 => "1 slide is left out of the document".into(),
        _ => format!("{count} slides are left out of the document"),
    };
    (Cow::Owned(remaining), Some(warning))
}

/// Returns the content that forms the slides. It is the whole content, unless
/// the source states that it is a document that explicit slides accompany.
pub(super) fn without_text(document: &Document) -> (Cow<'_, [Content]>, Option<String>) {
    let content = &document.content;
    if !is_stated_document(document) || count(content) == 0 {
        return (Cow::Borrowed(content), None);
    }
    let holds_text = content
        .iter()
        .any(|node| !is_slide(node) && super::automatic::meaningful(node));
    let slides = content.iter().filter(|node| is_slide(node)).cloned();
    let warning =
        holds_text.then(|| "the text of the document is left out of the presentation".into());
    (Cow::Owned(slides.collect()), warning)
}

/// Returns the number of the explicit slides, which stand in no other element.
pub(crate) fn count(content: &[Content]) -> usize {
    content.iter().filter(|node| is_slide(node)).count()
}

pub(super) fn is_stated_document(document: &Document) -> bool {
    text(&document.properties, "layout") == "document"
}

fn is_slide(node: &Content) -> bool {
    matches!(node, Content::Element(element) if element.kind == ElementKind::Slide)
}
