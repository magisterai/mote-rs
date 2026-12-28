//! The blocks of footnotes and endnotes, which every output sets alike.
use crate::model::{Content, Document, Element, ElementKind, Value, wrap_block_content};

/// The style of the paragraphs of a note that name none, if the document has it.
pub(crate) const STYLES: [(ElementKind, &str); 2] = [
    (ElementKind::Footnote, "Footnote"),
    (ElementKind::Endnote, "Endnote"),
];

/// The blocks of a note, whose paragraphs all name the style that they take.
pub(crate) fn blocks(note: &Element, document: &Document) -> Vec<Content> {
    let name = STYLES.iter().find(|(kind, _)| *kind == note.kind);
    let style = name.and_then(|(_, name)| document.find_style(name));
    let mut blocks = wrap_block_content(&note.children);
    for block in &mut blocks {
        if let (Content::Element(block), Some((name, _))) = (block, style)
            && block.kind == ElementKind::Paragraph
        {
            let attributes = &mut block.attributes;
            attributes
                .entry("style".into())
                .or_insert_with(|| Value::String(name.to_owned()));
        }
    }
    blocks
}
