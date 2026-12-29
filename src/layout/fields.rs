//! Private, per-pass field values on cloned content. Authored models are never mutated.
use super::{CurrentPageField, TextRun, TextStyle};
use crate::{
    model::{Content, Element, ElementKind, Value},
    shared::Shared,
};
use std::collections::BTreeMap;
const RESOLVED_TEXT: &str = "__layout_field_text";
const IDENTIFIER: &str = "__layout_field_identifier";
/// The attributes that hold a resolved value, and that no source states.
pub(crate) const RESOLVED: [&str; 2] = [RESOLVED_TEXT, IDENTIFIER];

/// The run of a page number, whose value was resolved before.
pub(crate) fn run(element: &Element, style: Shared<TextStyle>) -> TextRun {
    let text = element
        .attributes
        .get(RESOLVED_TEXT)
        .map(Value::to_text)
        .unwrap_or_else(|| "1".into());
    let mut run = TextRun::new(text, style);
    if crate::properties::text(&element.attributes, "kind") != "total" {
        run.current_page_field = Some(CurrentPageField {
            identifier: crate::properties::number(&element.attributes, IDENTIFIER)
                .map(|number| number as usize),
        });
    }
    run
}

/// Whether some content states a page number.
pub(crate) fn holds_page_number(content: &[Content]) -> bool {
    content
        .iter()
        .any(|node| matches!(node, Content::Element(element) if element.holds(&is_page_number)))
}

fn is_page_number(element: &Element) -> bool {
    element.kind == ElementKind::PageNumber
}

pub(crate) fn resolve(
    content: &mut [Content],
    current: usize,
    total: usize,
    mut identifiers: Option<&mut usize>,
    values: &BTreeMap<usize, usize>,
) {
    for child in content {
        let Content::Element(element) = child else {
            continue;
        };
        if !element.holds(&is_page_number) {
            continue;
        }
        if element.kind == ElementKind::PageNumber {
            let number = if crate::properties::text(&element.attributes, "kind") == "total" {
                total
            } else if let Some(next) = &mut identifiers {
                let identifier = **next;
                **next += 1;
                element
                    .attributes
                    .insert(IDENTIFIER.into(), Value::Number(identifier as f64));
                values.get(&identifier).copied().unwrap_or(current)
            } else {
                current
            };
            element
                .attributes
                .insert(RESOLVED_TEXT.into(), Value::String(number.to_string()));
        }
        resolve(
            &mut element.children,
            current,
            total,
            identifiers.as_deref_mut(),
            values,
        );
    }
}
