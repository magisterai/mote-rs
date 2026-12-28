//! The attribute contracts of pages without a body, and of boxes.
use super::{drawings, values::*};
use crate::{
    diagnostics::{Diagnostic, Span},
    model::{Content, ElementKind, Properties, Value},
};

pub(super) fn background(value: Value, span: Span) -> Result<Value, Diagnostic> {
    if let Value::Object(mut fields) = value {
        if fields.contains_key("gradient") {
            normalize_gradient(&mut fields, span, "background")?;
        }
        for name in ["color", "src", "fit"] {
            if let Some(value) = fields.remove(name) {
                let value = match name {
                    "color" => normalize_color(value, span, name)?,
                    "src" => Value::String(normalize_identifier(value, span, name)?),
                    _ => normalize_enum(
                        value,
                        span,
                        "background fit",
                        &["stretch", "cover", "contain"],
                    )?,
                };
                fields.insert(name.into(), value);
            }
        }
        Ok(Value::Object(fields))
    } else {
        normalize_color(value, span, "background")
    }
}
/// Admits a time or a duration: a finite number of seconds, not negative.
pub(super) fn seconds(value: Value, span: Span, name: &str) -> Result<Value, Diagnostic> {
    match value {
        Value::Number(number) if number.is_finite() && number >= 0.0 => Ok(value),
        _ => Err(Diagnostic::new(
            span,
            format!("{name} must be a number of seconds, not negative"),
        )),
    }
}

/// Normalizes the `animate` argument of an object to a list of effects. One
/// effect may be given alone, without the list about it.
pub(super) fn animation(value: Value, span: Span) -> Result<Value, Diagnostic> {
    use crate::presentation::animation::{EASING_NAMES, EDGE_NAMES, EFFECT_NAMES};
    let entries = match value {
        Value::Array(entries) => entries,
        Value::Object(fields) if fields.contains_key("effect") => vec![Value::Object(fields)],
        // A table written as a sequence arrives with its positions as names.
        Value::Object(fields) => fields.into_values().collect(),
        _ => return Err(Diagnostic::new(span, "animate must be a list of effects")),
    };
    entries
        .into_iter()
        .map(|entry| {
            let mut fields = require_object(entry, span, "animate effect")?;
            let effect = normalize_enum(
                fields.remove("effect").unwrap_or(Value::Nil),
                span,
                "animate effect",
                &EFFECT_NAMES,
            )?;
            let mut normalized = Properties::new();
            for (name, value) in fields {
                let value = match (name.as_str(), effect.to_text().as_str()) {
                    ("start", _) => seconds(value, span, "animate start")?,
                    ("duration", "appear" | "disappear") => value,
                    ("duration", _) => seconds(value, span, "animate duration")?,
                    ("easing", _) => normalize_enum(value, span, "animate easing", &EASING_NAMES)?,
                    ("from", "wipe_in" | "wipe_out") => {
                        normalize_enum(value, span, "animate from", &EDGE_NAMES)?
                    }
                    ("by", "move") => displacement(value, span)?,
                    ("by", "rotate") => finite(value, span, "animate rotate by")?,
                    ("to", "scale") => match finite(value, span, "animate scale to")? {
                        Value::Number(factor) if factor > 0.0 => Value::Number(factor),
                        _ => {
                            return Err(Diagnostic::new(
                                span,
                                "animate scale to must be a positive number",
                            ));
                        }
                    },
                    // An argument the effect does not take is retained, and
                    // the output reports it.
                    _ => value,
                };
                normalized.insert(name, value);
            }
            let required = match effect.to_text().as_str() {
                "move" | "rotate" => Some("by"),
                "scale" => Some("to"),
                _ => None,
            };
            if let Some(name) = required
                && !normalized.contains_key(name)
            {
                return Err(Diagnostic::new(
                    span,
                    format!("animate {} requires {name}", effect.to_text()),
                ));
            }
            normalized.insert("effect".into(), effect);
            Ok(Value::Object(normalized))
        })
        .collect::<Result<_, _>>()
        .map(Value::Array)
}

fn finite(value: Value, span: Span, name: &str) -> Result<Value, Diagnostic> {
    match value {
        Value::Number(number) if number.is_finite() => Ok(value),
        _ => Err(Diagnostic::new(span, format!("{name} must be a number"))),
    }
}

/// Normalizes a displacement: horizontal and vertical lengths of either sign,
/// where an omitted one is zero.
pub(super) fn displacement(value: Value, span: Span) -> Result<Value, Diagnostic> {
    let fields = require_object(value, span, "displacement")?;
    for name in ["x", "y"] {
        if let Some(value) = fields.get(name)
            && crate::drawings::length_in_drawing_units(Some(value)).is_none()
        {
            return Err(Diagnostic::new(
                span,
                format!("displacement {name} must be a length"),
            ));
        }
    }
    Ok(Value::Object(fields))
}

pub(super) fn normalize(
    kind: ElementKind,
    name: &str,
    value: Value,
    span: Span,
) -> Result<Value, Diagnostic> {
    if kind == ElementKind::Slide {
        return match name {
            "title" => normalize_identifier(value, span, name).map(Value::String),
            "background" => background(value, span),
            "duration" => seconds(value, span, name),
            "advance_after" => seconds(value, span, name),
            "layout" => {
                let name = normalize_identifier(value, span, name)?;
                if name.trim().is_empty() {
                    return Err(Diagnostic::new(span, "layout must not be empty"));
                }
                Ok(Value::String(name.trim().into()))
            }
            _ => Ok(value),
        };
    }
    match name {
        "slot" => {
            let name = normalize_identifier(value, span, name)?;
            Ok(Value::String(name.trim().into()))
        }
        "kind" => {
            let kind = normalize_enum(
                value,
                span,
                "layout slot kind",
                &["content", "any", "text", "image", "table", "chart"],
            )?;
            Ok(if kind.to_text() == "any" {
                Value::String("content".into())
            } else {
                kind
            })
        }
        "required" | "remove" => normalize_boolean(value, span, name),
        "position" => drawings::position(value, span, "box.position"),
        "fit" => normalize_enum(value, span, name, &["contain", "cover", "stretch"]),
        "rotation" | "flip_horizontal" | "flip_vertical" => Ok(value),
        _ => drawings::normalize(ElementKind::Shape, name, value, span),
    }
}

pub(super) fn validate_children(
    kind: ElementKind,
    children: &[Content],
    span: Span,
) -> Result<(), Diagnostic> {
    let positioned = |child: &Content| matches!(child, Content::Element(element) if matches!(element.kind, ElementKind::Box | ElementKind::Shape | ElementKind::Line | ElementKind::Group));
    if kind == ElementKind::Group {
        if !children.iter().all(positioned) {
            return Err(Diagnostic::new(
                span,
                "group accepts only boxes, shapes, lines and groups; text belongs in a box or a shape",
            ));
        }
        // A layout assigns its slots among the objects of the slide itself.
        if children.iter().any(|child| matches!(child, Content::Element(element) if element.kind == ElementKind::Box && !crate::properties::text(&element.attributes, "slot").is_empty())) {
            return Err(Diagnostic::new(
                span,
                "group cannot contain a box assigned to a layout slot",
            ));
        }
    } else if kind != ElementKind::Slide
        && children.iter().any(|child| matches!(child, Content::Element(element) if (element.is_block() || element.kind.is_table_part()) && !matches!(element.kind, ElementKind::Image | ElementKind::Table | ElementKind::Chart | ElementKind::Math | ElementKind::Paragraph | ElementKind::Heading | ElementKind::List | ElementKind::OrderedList | ElementKind::ListItem | ElementKind::Blockquote | ElementKind::Raw | ElementKind::DefinitionList | ElementKind::Term | ElementKind::Definition | ElementKind::Divider | ElementKind::Contents)))
    {
        return Err(Diagnostic::new(span, "box accepts text flow, images, tables and charts"));
    }
    Ok(())
}
