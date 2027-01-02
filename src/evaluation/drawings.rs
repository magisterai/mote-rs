//! Typed shape geometry, drawing appearance and nested text properties.
use super::{attributes, declarations, images, values::*};
use crate::{
    diagnostics::{Diagnostic, Span},
    drawings::{LINE_SPACING_REDUCTION, SCALE, outline::Outline, wrap},
    model::{Content, Element, ElementKind, Properties, Unit, Value},
    shared::Shared,
};
use std::collections::BTreeMap;

pub(super) fn normalize(
    kind: ElementKind,
    name: &str,
    value: Value,
    span: Span,
) -> Result<Value, Diagnostic> {
    match name {
        "position" if kind == ElementKind::Shape => position(value, span, "shape.position"),
        "from" | "to" if kind == ElementKind::Line => point(value, span, name),
        "name" => normalize_identifier(value, span, name).map(Value::String),
        "animate" => super::presentation::animation(value, span),
        "border" => images::normalize(name, value, span),
        // A line has no room about which a text could run.
        "wrap" if kind == ElementKind::Line => normalize_enum(value, span, name, &wrap::LAYERS),
        "wrap" => normalize_enum(value, span, name, &wrap::WRAPS),
        "opacity" => Ok(percent(value)),
        "corner_radius" | "thickness" if kind == ElementKind::Shape => {
            normalize_measure(value, span, name)
        }
        "tail" if kind == ElementKind::Shape => attributes::normalize_length_map(value, span, name),
        "angles" if kind == ElementKind::Shape => angles(value, span),
        "head" if kind == ElementKind::Shape => head(value, span),
        "point" if kind == ElementKind::Shape => drop_point(value, span),
        "outline" if kind == ElementKind::Shape => outline(value, span, "shape"),
        "arrow" if kind == ElementKind::Line => arrows(value, span),
        "cap" if kind == ElementKind::Line => {
            normalize_enum(value, span, name, &["flat", "round", "square"])
        }
        "route" if kind == ElementKind::Line => {
            normalize_enum(value, span, name, &["straight", "elbow", "curved"])
        }
        _ if kind == ElementKind::Line => Ok(value),
        "kind" => preset_kind(value, span),
        "fill" => normalize_fill(value, span, name),
        "color" => normalize_color(value, span, name),
        "rotation" => Ok(Value::String(
            value.to_text().trim().trim_end_matches("deg").into(),
        )),
        "flip_horizontal" | "flip_vertical" => normalize_boolean(value, span, name),
        "alignment" => normalize_enum(value, span, name, attributes::ALIGNMENTS),
        "vertical_alignment" => vertical_alignment(value, span),
        "margin" => attributes::normalize_length_map(value, span, name),
        "shadow" => shadow(value, span),
        "text" => text_properties(value, span),
        "highlight" => Ok(value),
        _ => attributes::normalize_attribute(ElementKind::Span, name, value, span),
    }
}
/// The outline of a shape, or that to which a picture is cut.
pub(super) fn outline(value: Value, span: Span, directive: &str) -> Result<Value, Diagnostic> {
    match Outline::parse(&value.to_text()) {
        Ok(_) => Ok(value),
        Err(reason) => Err(Diagnostic::new(
            span,
            format!("{directive}.outline: {reason}"),
        )),
    }
}
pub(super) fn preset_kind(value: Value, span: Span) -> Result<Value, Diagnostic> {
    aliases(
        value,
        span,
        "kind",
        &[
            ("rect", "rectangle"),
            ("rounded", "round_rect"),
            ("oval", "ellipse"),
        ],
        &crate::drawings::presets::KINDS
            .iter()
            .map(|(kind, _)| *kind)
            .collect::<Vec<_>>(),
    )
}
fn aliases(
    value: Value,
    span: Span,
    name: &str,
    aliases: &[(&str, &str)],
    allowed: &[&str],
) -> Result<Value, Diagnostic> {
    let value = if let Value::String(text) = &value {
        aliases
            .iter()
            .find(|(alias, _)| text == alias)
            .map(|(_, name)| Value::String((*name).into()))
            .unwrap_or(value)
    } else {
        value
    };
    normalize_enum(value, span, name, allowed)
}
fn vertical_alignment(value: Value, span: Span) -> Result<Value, Diagnostic> {
    aliases(
        value,
        span,
        "vertical_alignment",
        &[("middle", "center")],
        &["top", "center", "bottom"],
    )
}
/// A share in percent, of which text and its shadow have one.
pub(super) fn opacity(value: Value, span: Span) -> Result<Value, Diagnostic> {
    let value = percent(value);
    match value.to_text().parse::<f64>() {
        Ok(percent) if (0.0..=100.0).contains(&percent) => Ok(value),
        _ => Err(Diagnostic::new(
            span,
            "opacity must be a percentage from 0 to 100",
        )),
    }
}
pub(super) fn percent(value: Value) -> Value {
    Value::String(value.to_text().trim().trim_end_matches('%').trim().into())
}
fn percent_within(value: Value, span: Span, name: &str, least: f64) -> Result<Value, Diagnostic> {
    let number = percent(value).to_text().parse::<f64>().ok();
    let number = number.filter(|number| (least..=100.0).contains(number));
    number.map(Value::Number).ok_or_else(|| {
        let message = format!("{name} must be a percentage from {least} to 100");
        Diagnostic::new(span, message)
    })
}
pub(super) fn position(value: Value, span: Span, owner: &str) -> Result<Value, Diagnostic> {
    let mut fields = require_object(value, span, "position")?;
    for name in ["width", "height"] {
        if !fields.contains_key(name) {
            return Err(Diagnostic::new(span, format!("{owner} requires {name}")));
        }
    }
    // A box stands on a slide alone, where an omitted coordinate is zero.
    if owner == "box.position" {
        for name in ["x", "y"] {
            fields.entry(name.into()).or_insert(Value::Length {
                value: 0.0,
                unit: Unit::Inch,
            });
        }
    }
    place(&mut fields, span)?;
    Ok(Value::Object(fields))
}
/// Normalizes the lengths of a position. A position that states neither `x`
/// nor `y` keeps neither, since a document sets such an object in the text; a
/// position that states one of them takes zero for the other. The corner may lie
/// beyond the left and the upper edge of the page or the group.
fn place(fields: &mut Properties, span: Span) -> Result<(), Diagnostic> {
    corner(fields, span)?;
    for name in ["width", "height"] {
        if let Some(value) = fields.remove(name) {
            fields.insert(
                name.into(),
                normalize_measure(value, span, &format!("position.{name}"))?,
            );
        }
    }
    Ok(())
}
fn corner(fields: &mut Properties, span: Span) -> Result<(), Diagnostic> {
    let anchor = fields.remove("anchor");
    if !fields.contains_key("x") && !fields.contains_key("y") {
        return match anchor {
            Some(_) => Err(Diagnostic::new(span, "position.anchor requires x or y")),
            None => Ok(()),
        };
    }
    if let Some(anchor) = anchor {
        let anchor = normalize_enum(anchor, span, "position.anchor", &wrap::ANCHORS)?;
        fields.insert("anchor".into(), anchor);
    }
    for name in ["x", "y"] {
        let value = match fields.remove(name) {
            Some(value) => signed_measure(value, span, &format!("position.{name}"))?,
            None => Value::Length {
                value: 0.0,
                unit: Unit::Inch,
            },
        };
        fields.insert(name.into(), value);
    }
    Ok(())
}
/// Normalizes the position of a group, of which every member is optional.
pub(super) fn group_position(value: Value, span: Span) -> Result<Value, Diagnostic> {
    let mut fields = require_object(value, span, "position")?;
    place(&mut fields, span)?;
    Ok(Value::Object(fields))
}
/// Normalizes the place of a picture or a table, which states its size beside it.
pub(super) fn place_of(owner: &str, value: Value, span: Span) -> Result<Value, Diagnostic> {
    let mut fields = require_object(value, span, "position")?;
    if let Some(name) = fields
        .keys()
        .find(|name| !matches!(name.as_str(), "x" | "y" | "anchor"))
    {
        return Err(Diagnostic::new(
            span,
            format!("{owner}.position takes x, y and anchor alone; state {name} beside it"),
        ));
    }
    corner(&mut fields, span)?;
    Ok(Value::Object(fields))
}
fn point(value: Value, span: Span, name: &str) -> Result<Value, Diagnostic> {
    let mut fields = require_object(value, span, name)?;
    if let Some(shape) = fields.remove("shape") {
        if fields.contains_key("x") || fields.contains_key("y") {
            return Err(Diagnostic::new(
                span,
                format!("line.{name} takes a shape or x and y, not both"),
            ));
        }
        fields.insert(
            "shape".into(),
            Value::String(normalize_identifier(shape, span, &format!("{name}.shape"))?),
        );
        match (fields.remove("side"), fields.remove("site")) {
            (Some(side), None) => {
                fields.insert(
                    "side".into(),
                    normalize_enum(
                        side,
                        span,
                        &format!("{name}.side"),
                        &["top", "bottom", "left", "right"],
                    )?,
                );
            }
            (None, Some(site)) => {
                fields.insert(
                    "site".into(),
                    normalize_integer(site, span, &format!("{name}.site"), 0)?,
                );
            }
            _ => {
                return Err(Diagnostic::new(
                    span,
                    format!("line.{name} requires a side or a site of its shape"),
                ));
            }
        }
        return Ok(Value::Object(fields));
    }
    for coordinate in ["x", "y"] {
        if !fields.contains_key(coordinate) {
            return Err(Diagnostic::new(
                span,
                format!("line.{name} requires {coordinate}"),
            ));
        }
    }
    corner(&mut fields, span)?;
    Ok(Value::Object(fields))
}
fn degrees(value: &Value, span: Span, name: &str) -> Result<f64, Diagnostic> {
    let text = value.to_text();
    let number = text.trim().trim_end_matches("deg").trim().parse::<f64>();
    number
        .ok()
        .filter(|degrees| degrees.is_finite())
        .ok_or_else(|| Diagnostic::new(span, format!("{name} must be a number of degrees")))
}
/// The head of an arrow that runs about a centre: its width across the arc, and
/// the angle from the end of the arc to its point.
fn head(value: Value, span: Span) -> Result<Value, Diagnostic> {
    let mut fields = require_object(value, span, "head")?;
    if let Some(width) = fields.remove("width") {
        fields.insert(
            "width".into(),
            normalize_measure(width, span, "head.width")?,
        );
    }
    if let Some(angle) = fields.remove("angle") {
        let angle = degrees(&angle, span, "head.angle")?;
        if angle < 0.0 {
            return Err(Diagnostic::new(span, "head.angle must not be negative"));
        }
        fields.insert("angle".into(), Value::Number(angle));
    }
    Ok(Value::Object(fields))
}
/// How far the point of a drop reaches, in percent of the way to the corner of its frame.
fn drop_point(value: Value, span: Span) -> Result<Value, Diagnostic> {
    let text = value.to_text();
    let percent = text.trim().trim_end_matches('%').trim().parse::<f64>();
    percent
        .ok()
        .filter(|percent| (0.0..=200.0).contains(percent))
        .map(Value::Number)
        .ok_or_else(|| Diagnostic::new(span, "point must be a percentage from 0 to 200"))
}
fn angles(value: Value, span: Span) -> Result<Value, Diagnostic> {
    let mut fields = require_object(value, span, "angles")?;
    for name in ["start", "end", "from", "to"] {
        if let Some(value) = fields.remove(name) {
            let degrees = degrees(&value, span, &format!("angles.{name}"))?;
            fields.insert(name.into(), Value::Number(degrees));
        }
    }
    // Lua reserves the word `end`.
    for (alias, target) in [("from", "start"), ("to", "end")] {
        if let Some(value) = fields.remove(alias) {
            fields.entry(target.into()).or_insert(value);
        }
    }
    Ok(Value::Object(fields))
}
pub(super) fn shadow(value: Value, span: Span) -> Result<Value, Diagnostic> {
    require_object(value, span, "shadow")?
        .into_iter()
        .map(|(name, value)| {
            let value = match name.as_str() {
                "color" => normalize_color(value, span, &name)?,
                "blur" | "distance" => normalize_measure(value, span, &name)?,
                "opacity" => percent(value),
                "angle" => Value::String(value.to_text().trim().trim_end_matches("deg").into()),
                _ => value,
            };
            Ok((name, value))
        })
        .collect::<Result<Properties, Diagnostic>>()
        .map(Value::Object)
}
fn text_properties(value: Value, span: Span) -> Result<Value, Diagnostic> {
    require_object(value, span, "text")?
        .into_iter()
        .map(|(name, value)| {
            let value = match name.as_str() {
                "fit" => aliases(
                    value,
                    span,
                    "text.fit",
                    &[
                        ("none", "clip"),
                        ("autofit", "shrink"),
                        ("resize", "resize_shape"),
                    ],
                    &["clip", "shrink", "resize_shape"],
                )?,
                SCALE => percent_within(value, span, "text.scale", 1.0)?,
                LINE_SPACING_REDUCTION => {
                    percent_within(value, span, "text.line_spacing_reduction", 0.0)?
                }
                "margin" | "indent" => attributes::normalize_length_map(value, span, &name)?,
                "alignment" => normalize_enum(value, span, &name, attributes::ALIGNMENTS)?,
                "vertical_alignment" => vertical_alignment(value, span)?,
                "font" => Value::String(normalize_identifier(value, span, &name)?),
                "paragraph" => declarations::normalize_style_property("paragraph", value, span)?,
                "list" => text_list(value, span)?,
                "spacing" | "spacing_before" | "spacing_after" | "line_spacing" => {
                    attributes::normalize_attribute(ElementKind::Paragraph, &name, value, span)?
                }
                _ => attributes::normalize_attribute(ElementKind::Span, &name, value, span)?,
            };
            Ok((name, value))
        })
        .collect::<Result<Properties, Diagnostic>>()
        .map(Value::Object)
}
fn text_list(value: Value, span: Span) -> Result<Value, Diagnostic> {
    require_object(value, span, "text.list")?
        .into_iter()
        .map(|(name, value)| {
            let value = if matches!(
                name.as_str(),
                "indent" | "spacing" | "spacing_before" | "spacing_after" | "line_spacing"
            ) {
                attributes::normalize_attribute(ElementKind::Paragraph, &name, value, span)?
            } else {
                value
            };
            Ok((name, value))
        })
        .collect::<Result<Properties, Diagnostic>>()
        .map(Value::Object)
}
fn arrows(value: Value, span: Span) -> Result<Value, Diagnostic> {
    let mut fields = match value {
        Value::String(_) => Properties::from([("end".into(), value)]),
        Value::Object(fields) => fields,
        _ => {
            return Err(Diagnostic::new(
                span,
                "line arrow must be a string or property table",
            ));
        }
    };
    for name in ["start", "end", "from", "to"] {
        if let Some(value) = fields.remove(name) {
            fields.insert(
                name.into(),
                aliases(
                    value,
                    span,
                    name,
                    &[("arrow", "triangle")],
                    &["none", "triangle", "stealth", "diamond", "oval"],
                )?,
            );
        }
    }
    for name in [
        "size",
        "length",
        "start_size",
        "start_length",
        "end_size",
        "end_length",
        "from_size",
        "from_length",
        "to_size",
        "to_length",
    ] {
        if let Some(value) = fields.remove(name) {
            fields.insert(
                name.into(),
                aliases(
                    value,
                    span,
                    name,
                    &[("small", "sm"), ("medium", "med"), ("large", "lg")],
                    &["sm", "med", "lg"],
                )?,
            );
        }
    }
    for (alias, target) in [
        ("from", "start"),
        ("to", "end"),
        ("from_size", "start_size"),
        ("from_length", "start_length"),
        ("to_size", "end_size"),
        ("to_length", "end_length"),
    ] {
        if let Some(value) = fields.remove(alias) {
            fields.entry(target.into()).or_insert(value);
        }
    }
    Ok(Value::Object(fields))
}

/// Places each end of a line that names a shape at a connection site of that
/// shape. A line joins the shapes of its own slide or group, or those that stand
/// beside it between two page breaks, and the name must belong to one shape
/// alone among them, so that an editable connector may record the shape it joins.
pub(super) fn connect(content: &mut [Content]) -> Result<(), Diagnostic> {
    // Most documents have none, and are not to be copied for the search.
    let has_joined =
        |node: &Content| matches!(node, Content::Element(element) if element.holds(&is_joined));
    if !content.iter().any(has_joined) {
        return Ok(());
    }
    let begins = |node: &Content| {
        matches!(node, Content::Element(element)
            if element.kind == ElementKind::Break)
    };
    for beside in content.split_mut(begins) {
        let has_joined = beside
            .iter()
            .any(|node| matches!(node, Content::Element(element) if is_joined(element)));
        if has_joined {
            let mut names = BTreeMap::new();
            count_names(beside, &mut names);
            let mut page = crate::presentation::pages::blank(beside.to_vec());
            join(&mut page, &names, true)?;
            beside.clone_from_slice(&page.children);
        }
    }
    for node in content {
        let Content::Element(element) = node else {
            continue;
        };
        if element.kind == ElementKind::Group {
            let mut names = BTreeMap::new();
            count_names(&element.children, &mut names);
            join(element, &names, false)?;
        } else {
            connect(&mut element.children)?;
        }
    }
    Ok(())
}

/// Whether an end of a line states a shape.
fn is_joined(element: &Element) -> bool {
    let states_shape = |end: &&str| {
        crate::properties::object(&element.attributes, end)
            .is_some_and(|end| end.contains_key("shape"))
    };
    element.kind == ElementKind::Line && ["from", "to"].iter().any(states_shape)
}

fn count_names(content: &[Content], names: &mut BTreeMap<String, usize>) {
    for node in content {
        let Content::Element(element) = node else {
            continue;
        };
        match element.kind {
            ElementKind::Shape => {
                let name = crate::properties::text(&element.attributes, "name");
                if !name.is_empty() {
                    *names.entry(name).or_default() += 1;
                }
            }
            ElementKind::Group => count_names(&element.children, names),
            _ => {}
        }
    }
}

/// Joins the lines of a container to its shapes. Those of a page need a place of
/// their own, since the stack of the page places the others only in output.
fn join(
    container: &mut Element,
    names: &BTreeMap<String, usize>,
    is_page: bool,
) -> Result<(), Diagnostic> {
    let shapes: BTreeMap<String, Shared<Element>> = container
        .children
        .iter()
        .filter_map(|node| match node {
            Content::Element(element) if element.kind == ElementKind::Shape => Some((
                crate::properties::text(&element.attributes, "name"),
                element.clone(),
            )),
            _ => None,
        })
        .collect();
    for node in &mut container.children {
        let Content::Element(element) = node else {
            continue;
        };
        if element.kind == ElementKind::Group {
            join(element, names, false)?;
            continue;
        }
        if element.kind != ElementKind::Line {
            continue;
        }
        let location = element.source_location.clone();
        let is_routed = crate::drawings::connectors::is_routed(&element.attributes);
        for end in ["from", "to"] {
            let Some(Value::Object(endpoint)) = element.attributes.get_mut(end) else {
                continue;
            };
            let name = crate::properties::text(endpoint, "shape");
            if name.is_empty() {
                continue;
            }
            let failure = |message: String| {
                let location = location.as_ref();
                let diagnostic = Diagnostic::new(
                    location.map_or(Span { start: 0, end: 0 }, |location| location.span),
                    message,
                );
                match location {
                    Some(location) => diagnostic.with_source(location.source.clone()),
                    None => diagnostic,
                }
            };
            let shape = match (shapes.get(&name), names.get(&name)) {
                (Some(shape), Some(1)) if is_page && crate::drawings::flows(shape) => {
                    return Err(failure(format!(
                        "line.{end} names shape {name:?}, whose position states no place"
                    )));
                }
                (Some(shape), Some(1)) => &shape.attributes,
                (Some(_), _) => {
                    return Err(failure(format!(
                        "line.{end} names shape {name:?}, which more than one shape bears"
                    )));
                }
                (None, _) => {
                    return Err(failure(format!(
                        "line.{end} names shape {name:?}, which its slide or group does not hold"
                    )));
                }
            };
            let (site, point, facing) = crate::drawings::sites::locate(shape, endpoint)
                .map_err(|message| failure(format!("line.{end}: {message}")))?;
            for (coordinate, value) in ["x", "y"].into_iter().zip(point) {
                endpoint.insert(
                    coordinate.into(),
                    Value::Length {
                        value: (value * 12700.0).round() / 12700.0,
                        unit: Unit::Point,
                    },
                );
            }
            endpoint.insert("site".into(), Value::Number(site as f64));
            if is_routed {
                endpoint.insert("facing".into(), Value::Number(facing));
            }
        }
    }
    Ok(())
}
