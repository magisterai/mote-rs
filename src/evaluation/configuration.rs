//! Document-wide properties and normalized page geometry.

use super::{expressions::evaluate_named_arguments, values::*};
use crate::diagnostics::{Diagnostic, Span};
use crate::model::{ColumnConfiguration, Properties, Value};
use crate::syntax::Call;

pub(super) fn evaluate(
    call: &Call,
    span: Span,
    document: &mut super::EvaluationState<'_>,
) -> Result<(), Diagnostic> {
    if !call.bodies.is_empty()
        || call
            .arguments
            .iter()
            .any(|argument| argument.name.is_none())
    {
        return Err(Diagnostic::new(
            span,
            "document accepts named arguments and no content body",
        ));
    }
    let arguments = evaluate_named_arguments(&call.arguments, document)?;
    if call.name == "metadata" {
        apply_metadata(arguments, document);
        return Ok(());
    }
    apply(arguments, document)
}

pub(super) fn apply(
    arguments: std::collections::BTreeMap<String, super::expressions::EvaluatedArgument>,
    document: &mut super::EvaluationState<'_>,
) -> Result<(), Diagnostic> {
    for (name, mut argument) in arguments {
        let location = argument.span;
        reject_flat_property(&name, location)?;
        match name.as_str() {
            "page" | "margin" => {
                let fields = normalize_geometry(&name, argument.value.clone(), location)?;
                if name == "page" {
                    document.page.extend(fields);
                } else {
                    document.margin.extend(fields);
                }
            }
            "columns" => {
                apply_columns(&mut document.columns, argument.value.clone(), location)?;
            }
            "body" => argument.value = normalize_boolean(argument.value, location, "body")?,
            "default_tab" => {
                argument.value = normalize_measure(argument.value, location, "default_tab")?;
                let is_zero = match argument.value {
                    Value::Length { value, .. } | Value::Number(value) => value == 0.0,
                    _ => false,
                };
                if is_zero {
                    return Err(Diagnostic::new(location, "default_tab must be positive"));
                }
            }
            "background" => {
                argument.value = super::presentation::background(argument.value, location)?;
                document.background_source_name = document.source_name().map(ToOwned::to_owned);
            }
            _ => {}
        }
        if name.starts_with("default_") || name == "language" {
            document
                .defaults
                .insert(name.clone(), argument.value.clone());
        }
        document.properties.insert(name, argument.value);
    }
    Ok(())
}

pub(super) fn reject_flat_property(name: &str, span: Span) -> Result<(), Diagnostic> {
    let replacement = if name == "orientation" {
        Some(("page", "orientation"))
    } else {
        ["page_", "margin_", "column_"]
            .iter()
            .find_map(|prefix| {
                name.strip_prefix(prefix).map(|field| {
                    (
                        if *prefix == "column_" {
                            "columns"
                        } else {
                            prefix.trim_end_matches('_')
                        },
                        field,
                    )
                })
            })
            .filter(|_| name != "page_numbering")
    };
    if let Some((group, field)) = replacement {
        return Err(Diagnostic::new(
            span,
            format!("{name} is not supported; use {group} = {{ {field} = ... }}"),
        ));
    }
    Ok(())
}

pub(super) fn apply_columns(
    columns: &mut ColumnConfiguration,
    value: Value,
    span: Span,
) -> Result<(), Diagnostic> {
    for (name, value) in require_object(value, span, "columns")? {
        let property = format!("columns.{name}");
        let normalized = match name.as_str() {
            "count" => {
                columns.count = Some(column_count(&value, span)?);
                value
            }
            "gap" => normalize_measure(value, span, &property)?,
            "separator" => normalize_boolean(value, span, &property)?,
            "widths" => column_widths(value, span)?,
            _ => value,
        };
        columns.properties.insert(name, normalized);
    }
    if columns.count.is_none()
        && let Some(Value::Array(widths)) = columns.properties.get("widths")
    {
        columns.count = i64::try_from(widths.len()).ok();
    }
    Ok(())
}

fn column_widths(value: Value, span: Span) -> Result<Value, Diagnostic> {
    match value {
        Value::Array(widths) if !widths.is_empty() => widths
            .into_iter()
            .map(|width| normalize_measure(width, span, "columns.widths"))
            .collect::<Result<_, _>>()
            .map(Value::Array),
        _ => Err(Diagnostic::new(
            span,
            "columns.widths must be a list of lengths, one for each column",
        )),
    }
}

fn column_count(value: &Value, span: Span) -> Result<i64, Diagnostic> {
    let count = match value {
        Value::String(text) => text.parse::<i64>().ok(),
        Value::Number(number)
            if number.is_finite()
                && number.fract() == 0.0
                && *number >= 1.0
                && *number < i64::MAX as f64 =>
        {
            Some(*number as i64)
        }
        _ => None,
    };
    count.filter(|count| *count > 0).ok_or_else(|| {
        Diagnostic::new(
            span,
            "columns.count must be a positive integer within the signed 64-bit range",
        )
    })
}

pub(super) fn normalize_geometry(
    group: &str,
    value: Value,
    span: Span,
) -> Result<Properties, Diagnostic> {
    require_object(value, span, group)?
        .into_iter()
        .map(|(name, value)| {
            let property = format!("{group}.{name}");
            let value = if group == "margin" || matches!(name.as_str(), "width" | "height") {
                normalize_measure(value, span, &property)?
            } else if name == "orientation" {
                normalize_enum(value, span, &property, &["portrait", "landscape"])?
            } else {
                value
            };
            Ok((name, value))
        })
        .collect()
}

pub(super) fn apply_metadata(
    arguments: std::collections::BTreeMap<String, super::expressions::EvaluatedArgument>,
    document: &mut super::EvaluationState<'_>,
) {
    document.metadata.extend(
        arguments
            .into_iter()
            .map(|(name, argument)| (name, argument.value)),
    );
}
