use super::{
    attributes::{ALIGNMENTS, normalize_length_map},
    values::*,
};
use crate::{
    diagnostics::{Diagnostic, Span},
    model::Value,
};

pub(super) fn normalize(name: &str, value: Value, span: Span) -> Result<Value, Diagnostic> {
    match name {
        "width" | "height" | "corner_radius" => normalize_measure(value, span, name),
        "alignment" => normalize_enum(value, span, name, ALIGNMENTS),
        "spacing" => normalize_length_map(value, span, name),
        "rotation" => Ok(Value::String(
            value.to_text().trim().trim_end_matches("deg").into(),
        )),
        "flip_horizontal" | "flip_vertical" => normalize_boolean(value, span, name),
        "opacity" => Ok(percent_text(value)),
        "position" => super::drawings::place_of("image", value, span),
        "kind" => super::drawings::preset_kind(value, span),
        "outline" => super::drawings::outline(value, span, "image"),
        "wrap" => normalize_enum(value, span, name, &crate::drawings::wrap::WRAPS),
        "placement" => placement(value, span),
        "content" => content(value, span),
        "crop" | "effects" | "border" => {
            // Extra fields are retained as metadata, without inferred output effects.
            let Value::Object(fields) = value else {
                return Ok(value);
            };
            fields
                .into_iter()
                .map(|(field, value)| {
                    let value = match (name, field.as_str()) {
                        ("crop", "top" | "right" | "bottom" | "left")
                        | ("effects", "brightness" | "contrast" | "transparency")
                        | ("border", "opacity") => percent_text(value),
                        ("effects", "grayscale") => normalize_boolean(value, span, &field)?,
                        ("border", "width") => normalize_measure(value, span, &field)?,
                        ("border", "color") => normalize_color(value, span, &field)?,
                        ("border", "style") => normalize_enum(
                            value,
                            span,
                            &field,
                            &["single", "solid", "dashed", "dotted", "none"],
                        )?,
                        _ => value,
                    };
                    Ok((field, value))
                })
                .collect::<Result<_, Diagnostic>>()
                .map(Value::Object)
        }
        _ => Ok(value),
    }
}
/// The fields place an independent content within the frame of its directive.
fn content(value: Value, span: Span) -> Result<Value, Diagnostic> {
    require_object(value, span, "content")?
        .into_iter()
        .map(|(name, value)| {
            let value = match name.as_str() {
                "scale" | "width" | "height" | "x" | "y" => percent_text(value),
                "rotation" => rotation(value),
                _ => return Ok((name, value)),
            };
            let number = value
                .to_text()
                .parse::<f64>()
                .ok()
                .filter(|number| number.is_finite());
            let sizes = matches!(name.as_str(), "scale" | "width" | "height");
            if number.is_none_or(|number| sizes && number <= 0.0) {
                let kind = if sizes {
                    "a positive number"
                } else {
                    "a number"
                };
                return Err(Diagnostic::new(
                    span,
                    format!("content.{name} must be {kind}"),
                ));
            }
            Ok((name, value))
        })
        .collect::<Result<_, Diagnostic>>()
        .map(Value::Object)
}
fn rotation(value: Value) -> Value {
    Value::String(value.to_text().trim().trim_end_matches("deg").trim().into())
}
fn percent_text(value: Value) -> Value {
    Value::String(value.to_text().trim().trim_end_matches('%').trim().into())
}
fn placement(value: Value, span: Span) -> Result<Value, Diagnostic> {
    require_object(value, span, "placement")?
        .into_iter()
        .map(|(name, value)| {
            let value = match name.as_str() {
                "width" | "height" | "x" | "y" => normalize_measure(value, span, &name)?,
                "margin" => normalize_length_map(value, span, &name)?,
                "align" => normalize_enum(value, span, &name, ALIGNMENTS)?,
                "type" => normalize_enum(value, span, &name, &["inline", "anchor", "floating"])?,
                "float" => normalize_enum(value, span, &name, &["none", "top", "bottom"])?,
                "wrap" => normalize_enum(
                    value,
                    span,
                    &name,
                    &[
                        "inline",
                        "square",
                        "tight",
                        "through",
                        "top_bottom",
                        "behind",
                        "in_front",
                    ],
                )?,
                "anchor" => normalize_enum(
                    value,
                    span,
                    &name,
                    &["page", "margin", "paragraph", "character"],
                )?,
                "allow_overlap" | "behind_text" | "layout_in_cell" | "locked" => {
                    normalize_boolean(value, span, &name)?
                }
                "relative_height" => normalize_integer(value, span, &name, 0)?,
                "horizontal" | "vertical" => axis(value, span, &name)?,
                _ => value,
            };
            Ok((name, value))
        })
        .collect::<Result<_, Diagnostic>>()
        .map(Value::Object)
}
fn axis(value: Value, span: Span, axis_name: &str) -> Result<Value, Diagnostic> {
    require_object(value, span, axis_name)?
        .into_iter()
        .map(|(name, value)| {
            let value = match name.as_str() {
                "offset" => normalize_measure(value, span, &name)?,
                "alignment" => normalize_enum(
                    value,
                    span,
                    &name,
                    &[
                        "left", "center", "right", "top", "bottom", "inside", "outside",
                    ],
                )?,
                "relative_to" => normalize_enum(
                    value,
                    span,
                    &name,
                    if axis_name == "horizontal" {
                        &["margin", "page", "column", "character"]
                    } else {
                        &["margin", "page", "paragraph", "line"]
                    },
                )?,
                _ => value,
            };
            Ok((name, value))
        })
        .collect::<Result<_, Diagnostic>>()
        .map(Value::Object)
}
