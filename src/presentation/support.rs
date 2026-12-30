//! Retained properties must not imply an output effect.
use crate::{
    drawings::{LINE_SPACING_REDUCTION, SCALE, has_idle_scale, idle_scale},
    model::{Content, Document, Element, ElementKind, Properties},
    properties::{object, text},
};
use std::collections::BTreeSet;
const RUN: &[&str] = &[
    "style",
    "font",
    "size",
    "color",
    "highlight",
    "fill",
    "bold",
    "italic",
    "underline",
    "strike",
    "double_strike",
    "small_caps",
    "capitalization",
    "letter_spacing",
    "opacity",
    "shadow",
    // What the Word output notes with them.
    crate::text_effects::SIZE,
    crate::text_effects::COLOR,
];
const PARAGRAPH: &[&str] = &[
    "alignment",
    "spacing",
    "spacing_before",
    "spacing_after",
    "line_spacing",
    "indent",
    "tabs",
    "list",
];
const LIST: &[&str] = &["marker", "start", "format", "opening", "ending", "checked"];
fn unknown(properties: &Properties, allowed: &[&str], path: &str, warnings: &mut BTreeSet<String>) {
    for name in properties
        .keys()
        .filter(|name| !allowed.contains(&name.as_str()))
    {
        warnings.insert(format!(
            "{path}.{name} is retained without a presentation output effect"
        ));
    }
}
fn states_leader(stops: &crate::model::Value) -> bool {
    use crate::model::Value::{Array, Object};
    match stops {
        Array(stops) => stops.iter().any(states_leader),
        Object(stop) => !matches!(text(stop, "leader").as_str(), "" | "none"),
        _ => false,
    }
}
fn formatting(properties: &Properties, path: &str, is_list: bool, warnings: &mut BTreeSet<String>) {
    let indent = ["left", "right", "first_line", "hanging", "level"];
    let indent = &indent[..if is_list { 5 } else { 4 }];
    for (name, allowed) in [
        (
            "spacing",
            &[
                "before",
                "after",
                "spacing_before",
                "spacing_after",
                "line",
                "line_spacing",
            ][..],
        ),
        ("indent", indent),
        ("margin", &["top", "right", "bottom", "left"][..]),
    ] {
        if let Some(nested) = object(properties, name) {
            unknown(nested, allowed, &format!("{path}.{name}"), warnings);
        }
    }
    if let Some(stops) = properties.get("tabs")
        && states_leader(stops)
    {
        warnings.insert(format!("{path}.tabs draws no leader on a slide"));
    }
    for name in ["paragraph", "list", "run"] {
        if let Some(nested) = object(properties, name) {
            let mut allowed = RUN.to_vec();
            if name != "run" {
                allowed.extend_from_slice(PARAGRAPH);
            }
            if name == "list" {
                allowed.extend_from_slice(LIST);
            }
            let path = format!("{path}.{name}");
            unknown(nested, &allowed, &path, warnings);
            formatting(nested, &path, name == "list", warnings);
        }
    }
}
/// Reports what the document configuration states without an effect on the slides
/// of a deck.
/// Reports what the fonts and the styles of a deck state without an effect upon
/// slides. The styles of a document with text serve the text as well.
pub(super) fn style_warnings(document: &Document) -> BTreeSet<String> {
    let mut warnings = BTreeSet::new();
    for (name, font) in &document.fonts {
        unknown(
            &font.properties,
            &["name", "latin", "files", "word_line_height"],
            &format!("font[{name:?}]"),
            &mut warnings,
        );
    }
    for (name, style) in &document.styles {
        let mut allowed = RUN.to_vec();
        allowed.extend_from_slice(PARAGRAPH);
        allowed.extend([
            "name",
            "type",
            "based_on",
            "next",
            "link",
            "run",
            "paragraph",
        ]);
        if text(&style.properties, "type") == "table" {
            allowed.extend([
                "table",
                "cell",
                "text",
                "borders",
                "banding",
                "first_row",
                "last_row",
                "first_column",
                "last_column",
                "style_id",
                "powerpoint_style_id",
            ]);
        }
        let path = format!("style[{name:?}]");
        unknown(&style.properties, &allowed, &path, &mut warnings);
        formatting(&style.properties, &path, false, &mut warnings);
    }
    warnings
}
pub(super) fn slide_warnings(slides: &[Element]) -> BTreeSet<String> {
    let mut warnings = BTreeSet::new();
    for (index, slide) in slides.iter().enumerate() {
        inspect(slide, &format!("page[{index}].content"), &mut warnings);
        // A picture that no box holds has the size that it states.
        for (place, node) in slide.children.iter().enumerate() {
            if matches!(node, Content::Element(element) if element.kind == ElementKind::Image) {
                let path = format!("page[{index}].content[{place}].image");
                for name in ["width", "height"] {
                    warnings.remove(&unused_size(&path, name));
                }
            }
        }
    }
    warnings
}
fn content(nodes: &[Content], path: &str, warnings: &mut BTreeSet<String>) {
    for (index, node) in nodes.iter().enumerate() {
        if let Content::Element(element) = node {
            inspect(
                element,
                &format!("{path}[{index}].{}", element.kind.as_text()),
                warnings,
            );
        }
    }
}
fn unused_size(path: &str, name: &str) -> String {
    format!("{path}.{name} has no effect on a slide: the box sets the size of its image")
}

/// Reports the arguments that an effect of an object does not take.
fn effects(attributes: &Properties, path: &str, warnings: &mut BTreeSet<String>) {
    let Some(crate::model::Value::Array(entries)) = attributes.get("animate") else {
        return;
    };
    for (index, entry) in entries.iter().enumerate() {
        let crate::model::Value::Object(fields) = entry else {
            continue;
        };
        let mut allowed = vec!["effect", "start", "easing"];
        allowed.extend(match text(fields, "effect").as_str() {
            "appear" | "disappear" => &[][..],
            "move" | "rotate" => &["duration", "by"][..],
            "scale" => &["duration", "to"][..],
            "wipe_in" | "wipe_out" => &["duration", "from"][..],
            _ => &["duration"][..],
        });
        let path = format!("{path}.animate[{index}]");
        unknown(fields, &allowed, &path, warnings);
        if let Some(by) = object(fields, "by") {
            unknown(by, &["x", "y"], &format!("{path}.by"), warnings);
        }
    }
}

fn inspect(element: &Element, path: &str, warnings: &mut BTreeSet<String>) {
    let attributes = &element.attributes;
    let mut allowed = Vec::new();
    effects(attributes, path, warnings);
    if element.kind == ElementKind::Group
        && let Some(nested) = object(attributes, "position")
    {
        let allowed = &["x", "y", "width", "height"];
        unknown(nested, allowed, &format!("{path}.position"), warnings);
    }
    match element.kind {
        ElementKind::Checkbox | ElementKind::Field | ElementKind::Comment => {
            allowed.extend([
                "checked", "kind", "name", "title", "code", "id", "author", "initials", "date",
            ]);
            warnings.insert(format!("{path} retains child text without an editable presentation control, field or comment"));
        }
        ElementKind::Math => {
            allowed.extend(["source", "format", "display", "size"]);
            match crate::math::convert(
                element,
                crate::math::Options {
                    presentation: true,
                    ..Default::default()
                },
            ) {
                Ok(equation) => warnings.extend(equation.warnings),
                Err(error) => {
                    warnings.insert(error.to_string());
                }
            }
        }

        ElementKind::PageNumber => {
            allowed.push("kind");
            allowed.extend(crate::layout::fields::RESOLVED);
        }
        ElementKind::Slide => {
            allowed.extend(["title", "layout", "background", "duration", "advance_after"])
        }
        ElementKind::Box | ElementKind::Shape => {
            allowed.extend([
                "animate",
                "name",
                "slot",
                "wrap",
                "position",
                "fill",
                "border",
                "opacity",
                "shadow",
                "text",
                "paragraph",
                "list",
                "margin",
                "vertical_alignment",
            ]);
            if element.kind == ElementKind::Shape {
                allowed.extend([
                    "kind",
                    "outline",
                    "rotation",
                    "flip_horizontal",
                    "flip_vertical",
                ]);
                allowed.extend(crate::drawings::presets::ADJUSTING);
                warnings.extend(
                    crate::drawings::presets::idle_arguments(attributes, "shape")
                        .into_iter()
                        .map(|warning| format!("{path}.{warning}")),
                );
                for (name, fields) in crate::drawings::presets::ADJUSTING_FIELDS {
                    if let Some(nested) = object(attributes, name) {
                        unknown(nested, fields, &format!("{path}.{name}"), warnings);
                    }
                }
            }
            allowed.extend_from_slice(RUN);
            allowed.extend_from_slice(PARAGRAPH);
            if attributes.contains_key("fit")
                && !element.children.iter().any(|child| matches!(child, Content::Element(image) if image.kind == ElementKind::Image))
            {
                warnings.insert(format!(
                    "{path}.fit applies to image boxes, not text; use text.fit for text fitting"
                ));
            }
            allowed.push("fit");
            for (name, fields) in [
                ("position", &["x", "y", "width", "height"][..]),
                ("border", &["color", "width", "style", "opacity"][..]),
                (
                    "shadow",
                    &["color", "blur", "distance", "angle", "opacity"][..],
                ),
            ] {
                if let Some(nested) = object(attributes, name) {
                    unknown(nested, fields, &format!("{path}.{name}"), warnings);
                }
            }
            if let Some(nested) = object(attributes, "text") {
                let mut fields = RUN.to_vec();
                fields.extend_from_slice(PARAGRAPH);
                fields.extend(["fit", "margin", "vertical_alignment", "paragraph", "list"]);
                fields.extend([SCALE, LINE_SPACING_REDUCTION]);
                if has_idle_scale(nested) {
                    warnings.insert(idle_scale(path));
                }
                unknown(nested, &fields, &format!("{path}.text"), warnings);
                formatting(nested, &format!("{path}.text"), false, warnings);
            }
        }
        ElementKind::Group => {
            allowed.extend([
                "name",
                "animate",
                "rotation",
                "position",
                "alignment",
                "wrap",
            ]);
            if crate::drawings::ungrouped(&element.children).is_empty() {
                warnings.insert(format!("{path} is empty and is omitted"));
            }
        }
        ElementKind::Line => {
            allowed.extend([
                "animate", "name", "from", "to", "route", "border", "opacity", "cap", "arrow",
                "wrap",
            ]);
            for name in ["from", "to"] {
                if let Some(fields) = object(attributes, name) {
                    let mut known = vec!["x", "y", "shape", "side", "site"];
                    if fields.contains_key("shape") {
                        known.push("facing");
                    }
                    unknown(fields, &known, &format!("{path}.{name}"), warnings);
                }
            }
        }
        ElementKind::Chart => allowed.extend_from_slice(crate::charts::support::warnings(
            attributes, path, false, false, warnings,
        )),
        ElementKind::Table => allowed.extend([
            "style",
            "width",
            "alignment",
            "cell",
            "borders",
            "style_id",
            "powerpoint_style_id",
        ]),
        // A slide has no second page upon which a header row could repeat.
        ElementKind::Row => allowed.extend(["height", "repeat_header"]),
        ElementKind::Cell => allowed.extend([
            "colspan",
            "rowspan",
            "style",
            "width",
            "fill",
            "opacity",
            "alignment",
            "vertical_alignment",
            "margin",
            "borders",
            "text_direction",
            "no_wrap",
        ]),
        ElementKind::Image => {
            allowed.extend([
                "position",
                "wrap",
                "src",
                "name",
                "description",
                "alt",
                "title",
                "link",
                "crop",
                "content",
                "rotation",
                "flip_horizontal",
                "flip_vertical",
                "effects",
                "opacity",
                "border",
                "kind",
                "outline",
                "corner_radius",
            ]);
            warnings.extend(
                crate::drawings::presets::idle_arguments(attributes, "image")
                    .into_iter()
                    .map(|warning| format!("{path}.{warning}")),
            );
            for name in ["width", "height"] {
                if attributes.contains_key(name) {
                    allowed.push(name);
                    warnings.insert(unused_size(path, name));
                }
            }
            for (name, fields) in [
                ("crop", &["left", "top", "right", "bottom"][..]),
                (
                    "content",
                    &["scale", "width", "height", "x", "y", "rotation"][..],
                ),
                (
                    "effects",
                    &["brightness", "contrast", "grayscale", "transparency"][..],
                ),
                ("border", &["color", "width", "style", "opacity"][..]),
            ] {
                if let Some(nested) = object(attributes, name) {
                    unknown(nested, fields, &format!("{path}.{name}"), warnings);
                }
            }
        }
        _ => {
            allowed.extend_from_slice(RUN);
            if element.is_block() {
                allowed.extend_from_slice(PARAGRAPH);
            }
            if matches!(
                element.kind,
                ElementKind::List | ElementKind::OrderedList | ElementKind::ListItem
            ) {
                allowed.extend_from_slice(LIST);
            }
            match element.kind {
                ElementKind::Heading => {
                    allowed.extend(["level", "contents"]);
                    // A Markdown heading records its source syntax, which has no
                    // output to affect; only an authored custom marker is unsupported.
                    if matches!(text(attributes, "marker").as_str(), "#" | "setext") {
                        allowed.push("marker");
                    }
                }
                ElementKind::Strike => allowed.push("kind"),
                ElementKind::Link => allowed.extend(["url", "title", "tooltip"]),
                ElementKind::Code | ElementKind::Raw => allowed.push("preserve_space"),
                _ => {}
            }
        }
    }
    unknown(attributes, &allowed, path, warnings);
    let is_list = matches!(
        element.kind,
        ElementKind::List | ElementKind::OrderedList | ElementKind::ListItem
    );
    formatting(attributes, path, is_list, warnings);
    content(&element.children, path, warnings);
}
