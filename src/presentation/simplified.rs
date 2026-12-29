//! What a page without a body shows of the content that needs a text to flow. A
//! note has no foot of a page there and a reference no pages to count, and yet
//! neither keeps the rest of the page from being shown.
use crate::{
    contents,
    model::{Content, Element, ElementKind, Properties, Value},
    properties::text,
    references::Catalog,
};
use std::collections::BTreeSet;

/// Puts simpler content in the place of what text boxes cannot hold, and reports
/// what is lost by it.
pub(super) fn simplify(
    content: &mut Vec<Content>,
    anchors: &Catalog,
    warnings: &mut BTreeSet<String>,
) {
    let mut output = Vec::new();
    for node in std::mem::take(content) {
        let Content::Element(mut element) = node else {
            output.push(node);
            continue;
        };
        let was_empty = element.children.is_empty();
        simplify(&mut element.children, anchors, warnings);
        match element.kind {
            ElementKind::Footnote | ElementKind::Endnote => {
                warn(&element, "is left out of", warnings);
            }
            ElementKind::Label if contents::is_label(&text(&element.attributes, "name")) => {}
            ElementKind::Reference if contents::is_entry(&element.attributes) => {
                if element.children.is_empty() {
                    // The number of the page is the link of an entry.
                    let url = format!("#{}", text(&element.attributes, "target"));
                    let number = text(&element.attributes, "fallback");
                    element.kind = ElementKind::Link;
                    element.attributes = Properties::from([("url".into(), Value::String(url))]);
                    element.children.push(Content::Text(number));
                    output.push(Content::Element(element));
                } else {
                    output.append(&mut element.children);
                }
            }
            ElementKind::Label => warn(&element, "is no target on", warnings),
            ElementKind::Reference => {
                let resolved = anchors.resolve(&element);
                if resolved.display == "page" {
                    warn(&element, "knows no page number on", warnings);
                } else {
                    warn(&element, "is no link on", warnings);
                    output.push(Content::Text(resolved.text));
                }
            }
            ElementKind::Bookmark => {
                warn(&element, "leaves its text alone on", warnings);
                output.append(&mut element.children);
            }
            ElementKind::Figure => {
                if element.attributes.contains_key("numbering") {
                    warn(&element, "has no number on", warnings);
                }
                output.append(&mut element.children);
            }
            ElementKind::Caption => {
                output.push(Content::Element(caption(element.into_inner()).into()))
            }
            ElementKind::Break => {
                // A column has no meaning there, and a line is an empty one.
                if text(&element.attributes, "type") == "line" {
                    element.kind = ElementKind::Paragraph;
                    element.attributes = Properties::new();
                    output.push(Content::Element(element));
                } else {
                    warn(&element, "has no effect on", warnings);
                }
            }
            // A paragraph that held a label alone was no line of the text.
            ElementKind::Paragraph if !was_empty && element.children.is_empty() => {}
            _ => output.push(Content::Element(element)),
        }
    }
    *content = output;
}

/// The paragraph that a caption is without its number.
fn caption(mut element: Element) -> Element {
    element.kind = ElementKind::Paragraph;
    let style = Value::String("Caption".into());
    element
        .attributes
        .retain(|name, _| matches!(name.as_str(), "style" | "alignment"));
    element.attributes.entry("style".into()).or_insert(style);
    element
}

fn warn(element: &Element, effect: &str, warnings: &mut BTreeSet<String>) {
    let location = element
        .source_location
        .as_ref()
        .map(|location| format!(" ({})", location.describe()))
        .unwrap_or_default();
    let name = element.kind.as_text();
    warnings.insert(format!("{name} {effect} a page without a body{location}"));
}
