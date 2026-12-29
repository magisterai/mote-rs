//! Numbers that stand for parts of a document, by which a part is known again.
use crate::model::{Content, Document, Element, FontDeclaration, Properties, Value};
use foldhash::quality::FixedState;
use std::{
    collections::BTreeMap,
    hash::{BuildHasher, Hash, Hasher},
};

/// What the parts are entered into. It is fast, since a whole document is entered at each layout,
/// and guards against nobody who seeks two parts with one number.
pub(crate) type State = <FixedState as BuildHasher>::Hasher;

pub(crate) fn begin() -> State {
    FixedState::default().build_hasher()
}

pub(crate) fn of(enter: impl FnOnce(&mut State)) -> u64 {
    let mut state = begin();
    enter(&mut state);
    state.finish()
}

pub(crate) fn properties(properties: &Properties, state: &mut impl Hasher) {
    properties.len().hash(state);
    for (name, value) in properties {
        name.hash(state);
        self::value(value, state);
    }
}

fn value(value: &Value, state: &mut impl Hasher) {
    std::mem::discriminant(value).hash(state);
    match value {
        Value::String(text) | Value::Color(text) | Value::Date(text) => text.hash(state),
        Value::Number(number) => number.to_bits().hash(state),
        Value::Boolean(boolean) => boolean.hash(state),
        Value::Nil => {}
        Value::Object(fields) => properties(fields, state),
        Value::Array(values) => {
            values.len().hash(state);
            values.iter().for_each(|item| self::value(item, state));
        }
        Value::Length { value, unit } => {
            value.to_bits().hash(state);
            unit.as_text().hash(state);
        }
        Value::Content(content) => self::content(content, state, &mut |_, _| ()),
        Value::Element(element) => self::element(element, state, &mut |_, _| ()),
    }
}

/// Enters some content, but for its places in the source. Each element is shown to `visit`, which
/// may enter what else bears on it.
pub(crate) fn content<H: Hasher>(
    content: &[Content],
    state: &mut H,
    visit: &mut impl FnMut(&Element, &mut H),
) {
    content.len().hash(state);
    for node in content {
        match node {
            Content::Text(text) => text.hash(state),
            Content::Element(child) => element(child, state, visit),
        }
    }
}

pub(crate) fn element<H: Hasher>(
    element: &Element,
    state: &mut H,
    visit: &mut impl FnMut(&Element, &mut H),
) {
    std::mem::discriminant(&element.kind).hash(state);
    element.source_name.hash(state);
    properties(&element.attributes, state);
    content(&element.children, state, visit);
    visit(element, state);
}

pub(crate) fn fonts(fonts: &BTreeMap<String, FontDeclaration>, state: &mut impl Hasher) {
    for (name, font) in fonts {
        name.hash(state);
        font.source_name.hash(state);
        properties(&font.properties, state);
    }
}

/// Enters all that a document states beside its content.
pub(crate) fn declarations(document: &Document, state: &mut impl Hasher) {
    let Document {
        properties: stated,
        metadata,
        page,
        margin,
        columns,
        defaults,
        fonts,
        styles,
        time,
        // The content, and what is found from it.
        content: _,
        notes: _,
        sections: _,
        imports: _,
        background_source_name: _,
        layouts: _,
        warnings: _,
    } = document;
    for fields in [
        stated,
        metadata,
        page,
        margin,
        defaults,
        &columns.properties,
    ] {
        properties(fields, state);
    }
    columns.count.hash(state);
    time.map(f64::to_bits).hash(state);
    self::fonts(fonts, state);
    for (name, style) in styles {
        name.hash(state);
        style.kind.as_text().hash(state);
        properties(&style.properties, state);
    }
}
