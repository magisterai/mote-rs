//! Argument validation, property merging, and directive-specific normalization.

use super::{expressions::EvaluatedArguments, values::*};
use crate::diagnostics::{Diagnostic, Span};
use crate::model::{ElementKind, Properties, Value};
use std::collections::BTreeMap;

pub(super) const ALIGNMENTS: &[&str] = &["left", "center", "right", "justify"];
const NUMBER_FORMATS: &[&str] = &[
    "decimal",
    "lower_alpha",
    "upper_alpha",
    "lower_roman",
    "upper_roman",
];

pub(super) fn normalize_arguments(
    kind: ElementKind,
    arguments: EvaluatedArguments,
    defaults: &Properties,
) -> Result<Properties, Diagnostic> {
    normalize(kind, arguments, defaults, true)
}

pub(super) fn normalize_defaults(
    kind: ElementKind,
    arguments: EvaluatedArguments,
) -> Result<Properties, Diagnostic> {
    normalize(kind, arguments, &Properties::new(), false)
}

fn normalize(
    kind: ElementKind,
    mut arguments: EvaluatedArguments,
    defaults: &Properties,
    validate_outer: bool,
) -> Result<Properties, Diagnostic> {
    if validate_outer {
        for (name, argument) in &arguments.named {
            validate_named_argument(kind, name, &argument.value, argument.span)?;
        }
    }
    let properties_argument = arguments.named.remove("properties");
    let mut attributes: BTreeMap<_, _> = arguments
        .named
        .into_iter()
        .map(|(name, argument)| (name, (argument.value, argument.span)))
        .collect();
    if let Some(argument) = properties_argument {
        for (name, value) in require_object(argument.value, argument.span, "properties")? {
            if name == "properties" {
                continue;
            }
            let location = argument.fields.get(&name).copied().unwrap_or(argument.span);
            attributes.insert(name, (value, location));
        }
    }
    if let Some(argument) = arguments.positional.into_iter().next() {
        let (primary, valid, message) = match kind {
            ElementKind::Math => (
                "source",
                matches!(argument.value, Value::String(_) | Value::Number(_)),
                "math source must be a string or number",
            ),
            ElementKind::Heading => (
                "level",
                matches!(argument.value, Value::Number(_)),
                "positional heading level must be a number",
            ),
            ElementKind::Link => (
                "url",
                matches!(argument.value, Value::String(_)),
                "link URL must be a string",
            ),
            ElementKind::Image => (
                "src",
                matches!(argument.value, Value::String(_)),
                "image source must be a string",
            ),
            ElementKind::Field | ElementKind::Bookmark | ElementKind::Label => (
                "name",
                matches!(argument.value, Value::String(_)),
                "positional name or target must be a string",
            ),
            ElementKind::Reference => (
                "target",
                matches!(argument.value, Value::String(_)),
                "positional name or target must be a string",
            ),
            _ => ("", true, ""),
        };
        if !valid {
            return Err(Diagnostic::new(argument.span, message));
        }
        if !primary.is_empty() {
            attributes.insert(primary.into(), (argument.value, argument.span));
        }
    }
    // A layout-slot removal must remain property-free despite ambient box defaults.
    let removal = kind == ElementKind::Box
        && attributes.get("remove").is_some_and(|(value, span)| {
            normalize_boolean(value.clone(), *span, "remove").ok() == Some(Value::Boolean(true))
        });
    for (name, default) in defaults.iter().filter(|_| !removal) {
        if let Some((explicit, _)) = attributes.get_mut(name) {
            if let (Value::Object(base), Value::Object(overlay)) = (default, &*explicit) {
                let mut merged = base.clone();
                crate::properties::merge(&mut merged, overlay);
                *explicit = Value::Object(merged);
            }
        } else {
            attributes.insert(name.clone(), (default.clone(), Span { start: 0, end: 0 }));
        }
    }
    attributes
        .into_iter()
        .map(|(name, (value, span))| {
            Ok((name.clone(), normalize_attribute(kind, &name, value, span)?))
        })
        .collect()
}

#[derive(Clone, Copy)]
enum ArgumentType {
    String,
    Date,
    NumberOrString,
    NumberOrStringOrObject,
    Length,
    Color,
    Boolean,
    Object,
    Collection,
    StringOrObject,
    BooleanOrObject,
    BooleanOrStringOrObject,
    BooleanOrColorOrObject,
    ColorOrObject,
}

impl ArgumentType {
    fn accepts(self, value: &Value) -> bool {
        match self {
            Self::ColorOrObject => {
                matches!(value, Value::String(_) | Value::Color(_) | Value::Object(_))
            }
            Self::BooleanOrObject => matches!(value, Value::Boolean(_) | Value::Object(_)),
            Self::BooleanOrStringOrObject => matches!(
                value,
                Value::Boolean(_) | Value::String(_) | Value::Object(_)
            ),
            Self::BooleanOrColorOrObject => matches!(
                value,
                Value::Boolean(_) | Value::String(_) | Value::Color(_) | Value::Object(_)
            ),
            Self::StringOrObject => matches!(value, Value::String(_) | Value::Object(_)),
            Self::Date => matches!(value, Value::String(_) | Value::Date(_)),
            Self::String => matches!(value, Value::String(_)),
            Self::NumberOrString => matches!(value, Value::Number(_) | Value::String(_)),
            Self::NumberOrStringOrObject => {
                matches!(
                    value,
                    Value::Number(_) | Value::String(_) | Value::Object(_)
                )
            }
            Self::Length => matches!(
                value,
                Value::Number(_) | Value::String(_) | Value::Length { .. }
            ),
            Self::Color => matches!(value, Value::String(_) | Value::Color(_)),
            Self::Boolean => matches!(value, Value::Boolean(_) | Value::String(_)),
            Self::Object => matches!(value, Value::Object(_)),
            Self::Collection => matches!(value, Value::Object(_) | Value::Array(_)),
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::ColorOrObject => "color or object",
            Self::BooleanOrObject => "boolean or object",
            Self::BooleanOrStringOrObject => "boolean, string or object",
            Self::BooleanOrColorOrObject => "boolean, color or object",
            Self::StringOrObject => "string or object",
            Self::String => "string",
            Self::Date => "date or string",
            Self::NumberOrString => "number or string",
            Self::NumberOrStringOrObject => "number, string or object",
            Self::Length => "length",
            Self::Color => "color",
            Self::Boolean => "boolean",
            Self::Object => "object",
            Self::Collection => "collection",
        }
    }
}

fn validate_named_argument(
    kind: ElementKind,
    name: &str,
    value: &Value,
    span: Span,
) -> Result<(), Diagnostic> {
    use ElementKind::*;
    let constraint = if name == "properties" {
        Some(ArgumentType::Object)
    } else {
        match kind {
            Slide => match name {
                "title" => Some(ArgumentType::NumberOrString),
                "layout" => Some(ArgumentType::String),
                "background" => Some(ArgumentType::ColorOrObject),
                "duration" | "advance_after" => Some(ArgumentType::NumberOrString),
                _ => None,
            },
            Box => match name {
                "animate" => Some(ArgumentType::Collection),
                "name" | "slot" | "opacity" => Some(ArgumentType::NumberOrString),
                "kind" | "style" | "alignment" | "vertical_alignment" | "fit" => {
                    Some(ArgumentType::String)
                }
                "position" | "border" | "margin" | "text" | "shadow" => Some(ArgumentType::Object),
                "fill" => Some(ArgumentType::ColorOrObject),
                "required" | "remove" => Some(ArgumentType::Boolean),
                _ => None,
            },
            Checkbox => match name {
                "checked" => Some(ArgumentType::Boolean),
                "kind" => Some(ArgumentType::String),
                "name" | "title" => Some(ArgumentType::NumberOrString),
                _ => None,
            },
            Field => match name {
                "name" | "code" => Some(ArgumentType::String),
                _ => None,
            },
            Comment => match name {
                "id" => Some(ArgumentType::NumberOrString),
                "author" | "initials" => Some(ArgumentType::String),
                "date" => Some(ArgumentType::Date),
                _ => None,
            },
            Math => match name {
                "source" => Some(ArgumentType::NumberOrString),
                "format" => Some(ArgumentType::String),
                "display" => Some(ArgumentType::Boolean),
                "size" => Some(ArgumentType::Length),
                _ => None,
            },
            Chart => match name {
                "kind" | "style" => Some(ArgumentType::String),
                "title" => Some(ArgumentType::NumberOrStringOrObject),
                "gap_width" | "overlap" | "split" | "bins" | "bin_width" => {
                    Some(ArgumentType::NumberOrString)
                }
                "smooth" | "markers" => Some(ArgumentType::Boolean),
                "data" | "axis" | "text" => Some(ArgumentType::Object),
                "width" | "height" => Some(ArgumentType::Length),
                "legend" => Some(ArgumentType::BooleanOrStringOrObject),
                "colors" | "totals" => Some(ArgumentType::Collection),
                "background" => Some(ArgumentType::Color),
                "border" => Some(ArgumentType::BooleanOrColorOrObject),
                "plot_area" | "gridlines" | "data_labels" => Some(ArgumentType::BooleanOrObject),
                _ => None,
            },
            Shape => match name {
                "animate" => Some(ArgumentType::Collection),
                "name" | "rotation" | "opacity" | "point" => Some(ArgumentType::NumberOrString),
                "kind" | "outline" | "alignment" | "vertical_alignment" | "wrap" => {
                    Some(ArgumentType::String)
                }
                "position" | "border" | "margin" | "text" | "shadow" | "tail" | "angles"
                | "head" => Some(ArgumentType::Object),
                "fill" => Some(ArgumentType::ColorOrObject),
                "corner_radius" | "thickness" => Some(ArgumentType::Length),
                "flip_horizontal" | "flip_vertical" => Some(ArgumentType::Boolean),
                _ => None,
            },
            Group => match name {
                "name" | "rotation" => Some(ArgumentType::NumberOrString),
                "animate" => Some(ArgumentType::Collection),
                "position" => Some(ArgumentType::Object),
                "alignment" | "wrap" => Some(ArgumentType::String),
                _ => None,
            },
            Line => match name {
                "animate" => Some(ArgumentType::Collection),
                "name" | "opacity" => Some(ArgumentType::NumberOrString),
                "from" | "to" | "border" => Some(ArgumentType::Object),
                "arrow" => Some(ArgumentType::StringOrObject),
                "route" | "cap" | "wrap" => Some(ArgumentType::String),
                _ => None,
            },
            Footnote | Endnote => match name {
                "id" => Some(ArgumentType::NumberOrString),
                _ => None,
            },
            Figure | Caption => match name {
                "kind" | "style" | "alignment" | "position" => Some(ArgumentType::String),
                "numbering" | "placement" => Some(ArgumentType::Object),
                _ => None,
            },
            Bookmark | Label => match name {
                "name" | "kind" | "title" => Some(ArgumentType::String),
                "number" if kind == Label => Some(ArgumentType::NumberOrString),
                _ => None,
            },
            Reference => match name {
                "target" => Some(ArgumentType::StringOrObject),
                "kind" | "display" | "fallback" => Some(ArgumentType::String),
                _ => None,
            },
            PageNumber => match name {
                "kind" | "format" => Some(ArgumentType::String),
                _ => None,
            },
            Paragraph => match name {
                "style" | "alignment" => Some(ArgumentType::String),
                "spacing_before" | "spacing_after" | "line_spacing" => Some(ArgumentType::Length),
                "spacing" | "indent" | "border" => Some(ArgumentType::Object),
                "fill" => Some(ArgumentType::Color),
                "tabs" => Some(ArgumentType::Collection),
                "keep_with_next" | "keep_together" | "page_break_before" | "widow_control" => {
                    Some(ArgumentType::Boolean)
                }
                "outline_level" => Some(ArgumentType::NumberOrString),
                _ => None,
            },
            Contents => match name {
                "levels" => Some(ArgumentType::NumberOrString),
                "keep_together" => Some(ArgumentType::Boolean),
                _ => None,
            },
            Heading => match name {
                "contents" => Some(ArgumentType::Boolean),
                "level" => Some(ArgumentType::NumberOrString),
                "style" | "alignment" => Some(ArgumentType::String),
                "spacing_before" | "spacing_after" => Some(ArgumentType::Length),
                "spacing" | "indent" | "numbering" => Some(ArgumentType::Object),
                "keep_with_next" | "page_break_before" | "widow_control" => {
                    Some(ArgumentType::Boolean)
                }
                _ => None,
            },
            Span => match name {
                "style" | "font" => Some(ArgumentType::String),
                "size" => Some(ArgumentType::Length),
                "color" | "highlight" => Some(ArgumentType::Color),
                "bold" | "italic" | "underline" | "small_caps" | "strike" | "double_strike" => {
                    Some(ArgumentType::Boolean)
                }
                "capitalization" => Some(ArgumentType::String),
                "letter_spacing" => Some(ArgumentType::Length),
                "opacity" => Some(ArgumentType::NumberOrString),
                "shadow" => Some(ArgumentType::Object),
                _ => None,
            },
            Underline | Strike | Highlight | SmallCaps | Subscript | Superscript => match name {
                "style" | "font" => Some(ArgumentType::String),
                "size" => Some(ArgumentType::Length),
                "color" => Some(ArgumentType::Color),
                "fill" if kind == Highlight => Some(ArgumentType::Color),
                "kind" if kind == Strike => Some(ArgumentType::String),
                _ => None,
            },
            Code | Raw => match name {
                "style" | "language" => Some(ArgumentType::String),
                "preserve_space" => Some(ArgumentType::Boolean),
                _ => None,
            },
            List | OrderedList => match name {
                "opening" | "ending" if kind == OrderedList => Some(ArgumentType::String),
                "id" | "start" | "level" => Some(ArgumentType::NumberOrString),
                "style" | "marker" | "format" => Some(ArgumentType::String),
                "restart" | "tight" => Some(ArgumentType::Boolean),
                "indent" | "spacing" => Some(ArgumentType::Object),
                _ => None,
            },
            ListItem => match name {
                "marker" => Some(ArgumentType::String),
                "level" => Some(ArgumentType::NumberOrString),
                "tight" | "checked" => Some(ArgumentType::Boolean),
                "checkbox" | "indent" | "spacing" => Some(ArgumentType::Object),
                _ => None,
            },
            DefinitionList | Definition => match name {
                "style" => Some(ArgumentType::String),
                _ => None,
            },
            Divider => match name {
                "style" => Some(ArgumentType::String),
                "color" => Some(ArgumentType::Color),
                "width" => Some(ArgumentType::Length),
                "spacing" => Some(ArgumentType::Object),
                _ => None,
            },
            Blockquote => match name {
                "style" => Some(ArgumentType::String),
                "border" => Some(ArgumentType::Object),
                "fill" => Some(ArgumentType::Color),
                _ => None,
            },
            Table => match name {
                "style" | "layout" | "alignment" | "wrap" => Some(ArgumentType::String),
                "width" | "indent" | "cell_spacing" => Some(ArgumentType::Length),
                "cell" | "borders" | "position" => Some(ArgumentType::Object),
                _ => None,
            },
            Row => match name {
                "repeat_header" | "cant_split" => Some(ArgumentType::Boolean),
                "height" => Some(ArgumentType::Length),
                "height_rule" => Some(ArgumentType::String),
                _ => None,
            },
            Cell => match name {
                "style" | "alignment" | "vertical_alignment" | "text_direction" => {
                    Some(ArgumentType::String)
                }
                "width" => Some(ArgumentType::Length),
                "colspan" | "rowspan" | "opacity" => Some(ArgumentType::NumberOrString),
                "fill" => Some(ArgumentType::Color),
                "margin" | "borders" => Some(ArgumentType::Object),
                "no_wrap" => Some(ArgumentType::Boolean),
                _ => None,
            },
            Image => match name {
                "src" | "name" | "alt" | "description" | "style" | "title" | "link"
                | "alignment" => Some(ArgumentType::String),
                "width" | "height" | "corner_radius" => Some(ArgumentType::Length),
                "rotation" | "opacity" => Some(ArgumentType::NumberOrString),
                "flip_horizontal" | "flip_vertical" => Some(ArgumentType::Boolean),
                "kind" | "outline" | "wrap" => Some(ArgumentType::String),
                "position" | "placement" | "spacing" | "crop" | "content" | "border"
                | "effects" => Some(ArgumentType::Object),
                _ => None,
            },
            Link => match name {
                "url" | "title" | "tooltip" | "target" => Some(ArgumentType::String),
                _ => None,
            },
            Strong | Emphasis | LineBreak | Tab | Notes => None,
            Break if name == "type" => Some(ArgumentType::String),
            Break | Term => None,
        }
    };
    if let Some(constraint) = constraint
        && !constraint.accepts(value)
    {
        return Err(Diagnostic::new(
            span,
            format!("{name} must have {} type", constraint.description()),
        ));
    }
    Ok(())
}

pub(super) fn normalize_attribute(
    kind: ElementKind,
    name: &str,
    value: Value,
    span: Span,
) -> Result<Value, Diagnostic> {
    use ElementKind::*;
    match kind {
        Checkbox => match name {
            "checked" => normalize_boolean(value, span, name),
            "name" | "title" => Ok(Value::String(value.to_text())),
            "kind" => normalize_enum(value, span, name, &["content_control", "legacy_form_field"]),
            _ => Ok(value),
        },
        Comment if name == "date" => super::helpers::date(value, span),
        Comment | Field => Ok(value),
        Math if name == "size" => normalize_length(value, span, name),
        Math => Ok(value),
        Chart => super::charts::normalize(name, value, span),
        Slide | Box => super::presentation::normalize(kind, name, value, span),
        Shape | Line => super::drawings::normalize(kind, name, value, span),
        Group => match name {
            "name" => normalize_identifier(value, span, name).map(Value::String),
            "animate" => super::presentation::animation(value, span),
            "position" => super::drawings::group_position(value, span),
            "alignment" => normalize_enum(value, span, name, &["left", "center", "right"]),
            "wrap" => normalize_enum(value, span, name, &crate::drawings::wrap::WRAPS),
            "rotation" => value
                .to_text()
                .trim()
                .trim_end_matches("deg")
                .parse::<f64>()
                .ok()
                .filter(|degrees| degrees.is_finite())
                .map(Value::Number)
                .ok_or_else(|| Diagnostic::new(span, "group rotation must be a number of degrees")),
            _ => Ok(value),
        },
        Figure | Caption => match name {
            "alignment" => normalize_enum(value, span, name, ALIGNMENTS),
            "position" if kind == Caption => normalize_enum(value, span, name, &["above", "below"]),
            "numbering" => normalize_numbering(value, span),
            "placement" if kind == Figure => super::images::normalize(name, value, span),
            _ => Ok(value),
        },
        Reference if name == "kind" => {
            normalize_enum(value, span, name, &["title", "number", "page", "text"])
        }
        Reference if name == "display" => normalize_enum(
            value,
            span,
            name,
            &["auto", "title", "number", "page", "text"],
        ),
        PageNumber if name == "kind" => normalize_enum(value, span, name, &["current", "total"]),
        Paragraph | Heading => match name {
            "spacing_before" | "spacing_after" | "line_spacing" => {
                normalize_measure(value, span, name)
            }
            "spacing" => normalize_spacing(value, span),
            "indent" => normalize_length_map(value, span, name),
            "keep_with_next" | "keep_together" | "page_break_before" | "widow_control" => {
                normalize_boolean(value, span, name)
            }
            "fill" => normalize_color(value, span, name),
            "border" => normalize_border_spaces(value, span),
            "tabs" => validate_tabs(&value, span).map(|()| value),
            "outline_level" => normalize_integer(value, span, name, 0),
            "alignment" => normalize_enum(value, span, name, ALIGNMENTS),
            "contents" if kind == Heading => normalize_boolean(value, span, "heading contents"),
            "level" if kind == Heading => normalize_integer(value, span, "heading level", 1),
            "numbering" if kind == Heading => normalize_numbering(value, span),
            _ => Ok(value),
        },
        Contents => match name {
            "levels" => normalize_integer(value, span, "contents levels", 1),
            "keep_together" => normalize_boolean(value, span, "contents keep_together"),
            _ => Ok(value),
        },
        Divider => match name {
            "color" => normalize_color(value, span, name),
            "width" => normalize_measure(value, span, name),
            "spacing" => normalize_length_map(value, span, name),
            _ => Ok(value),
        },
        Image => super::images::normalize(name, value, span),
        Table | Row | Cell => super::tables::normalize(kind, name, value, span),
        Underline | Strike | Highlight | SmallCaps | Subscript | Superscript => match name {
            "color" | "fill" => normalize_color(value, span, name),
            "size" => normalize_length(value, span, name),
            "style" if kind == Underline => normalize_enum(
                value,
                span,
                name,
                &["single", "double", "dotted", "dashed", "wave", "none"],
            ),
            "kind" if kind == Strike => normalize_enum(value, span, name, &["single", "double"]),
            _ => Ok(value),
        },
        Span => match name {
            "color" | "highlight" => normalize_color(value, span, name),
            "size" => normalize_length(value, span, name),
            "bold" | "italic" | "underline" | "small_caps" | "strike" | "double_strike" => {
                normalize_boolean(value, span, name)
            }
            "capitalization" => {
                normalize_enum(value, span, name, &crate::text_effects::CAPITALIZATIONS)
            }
            "letter_spacing" => signed_measure(value, span, name),
            "opacity" => super::drawings::opacity(value, span),
            "shadow" => super::drawings::shadow(value, span),
            _ => Ok(value),
        },
        List | OrderedList | ListItem => match name {
            "id" if kind != ListItem => Ok(Value::String(value.to_text())),
            "start" if kind != ListItem => normalize_integer(value, span, "list start", 1),
            "level" => normalize_integer(value, span, "list level", 1),
            "restart" if kind != ListItem => normalize_boolean(value, span, name),
            "checked" if kind == ListItem => normalize_boolean(value, span, name),
            "tight" => normalize_boolean(value, span, name),
            "indent" => normalize_length_map(value, span, name),
            "spacing" => normalize_spacing(value, span),
            "format" if kind != ListItem => normalize_enum(
                value,
                span,
                "list format",
                &[
                    "bullet",
                    "decimal",
                    "lower_alpha",
                    "upper_alpha",
                    "lower_roman",
                    "upper_roman",
                ],
            ),
            "checkbox" if kind == ListItem => normalize_checkbox(value, span),
            _ => Ok(value),
        },
        Blockquote if name == "fill" => normalize_color(value, span, name),
        Code | Raw if name == "preserve_space" => normalize_boolean(value, span, name),
        Break if name == "type" => {
            normalize_enum(value, span, "break type", &["page", "column", "line"])
        }
        _ => Ok(value),
    }
}

/// Checks the distance from the text of each side of a paragraph border. Word
/// admits a whole number of points from 0 to 31; a bare number is in points.
fn normalize_border_spaces(value: Value, span: Span) -> Result<Value, Diagnostic> {
    let Value::Object(mut sides) = value else {
        return Ok(value);
    };
    for side in sides.values_mut() {
        let Value::Object(fields) = side else {
            continue;
        };
        let Some(space) = fields.get("space") else {
            continue;
        };
        let points = match space {
            Value::Number(points) => Some(*points),
            Value::Length { .. } => crate::drawings::length_in_drawing_units(Some(space))
                .map(|units| units as f64 / 12700.0),
            _ => None,
        };
        match points {
            Some(points) if (0.0..=31.0).contains(&points) => {
                fields.insert("space".into(), Value::Number(points.round()));
            }
            _ => {
                return Err(Diagnostic::new(
                    span,
                    "border space must be a length from 0 to 31 points",
                ));
            }
        }
    }
    Ok(Value::Object(sides))
}

pub(super) fn normalize_length_map(
    value: Value,
    span: Span,
    property: &str,
) -> Result<Value, Diagnostic> {
    require_object(value, span, property)?
        .into_iter()
        .map(|(name, value)| {
            let value = normalize_measure(value, span, &format!("{property}.{name}"))?;
            Ok((name, value))
        })
        .collect::<Result<Properties, Diagnostic>>()
        .map(Value::Object)
}

fn normalize_spacing(value: Value, span: Span) -> Result<Value, Diagnostic> {
    require_object(value, span, "spacing")?
        .into_iter()
        .map(|(name, value)| {
            let value = if matches!(name.as_str(), "line" | "line_spacing") {
                normalize_line_spacing(value, span)?
            } else {
                normalize_measure(value, span, "spacing")?
            };
            Ok((name, value))
        })
        .collect::<Result<Properties, Diagnostic>>()
        .map(Value::Object)
}

fn normalize_line_spacing(value: Value, span: Span) -> Result<Value, Diagnostic> {
    if !matches!(value, Value::Object(_)) {
        return normalize_measure(value, span, "spacing.line");
    }
    let mut fields = require_object(value, span, "spacing.line")?;
    let rule = fields
        .remove("rule")
        .ok_or_else(|| Diagnostic::new(span, "spacing.line.rule is required"))?;
    let rule = normalize_enum(
        rule,
        span,
        "spacing.line.rule",
        &["multiple", "exact", "at_least"],
    )?;
    let value = fields
        .remove("value")
        .ok_or_else(|| Diagnostic::new(span, "spacing.line.value is required"))?;
    let value = if rule == Value::String("multiple".into()) {
        Value::Number(
            numeric_value(&value)
                .filter(|number| *number > 0.0)
                .ok_or_else(|| {
                    Diagnostic::new(
                        span,
                        "spacing.line.value must be a positive number for multiple",
                    )
                })?,
        )
    } else {
        normalize_measure(value, span, "spacing.line.value")?
    };
    fields.insert("rule".into(), rule);
    fields.insert("value".into(), value);
    Ok(Value::Object(fields))
}

fn normalize_numbering(value: Value, span: Span) -> Result<Value, Diagnostic> {
    require_object(value, span, "numbering")?
        .into_iter()
        .map(|(name, value)| {
            let property = format!("numbering.{name}");
            let value = match name.as_str() {
                "enabled" | "restart" => normalize_boolean(value, span, &property)?,
                "start" => normalize_integer(value, span, &property, 1)?,
                "format" => normalize_enum(
                    Value::String(value.to_text()),
                    span,
                    &property,
                    NUMBER_FORMATS,
                )?,
                "id" | "label" | "prefix" | "separator" | "ending" => {
                    Value::String(value.to_text())
                }
                _ => value,
            };
            Ok((name, value))
        })
        .collect::<Result<Properties, Diagnostic>>()
        .map(Value::Object)
}

fn normalize_checkbox(value: Value, span: Span) -> Result<Value, Diagnostic> {
    require_object(value, span, "checkbox")?
        .into_iter()
        .map(|(name, value)| {
            let property = format!("checkbox.{name}");
            let value = match name.as_str() {
                "checked" => normalize_boolean(value, span, &property)?,
                "kind" => normalize_enum(
                    value,
                    span,
                    &property,
                    &["content_control", "legacy_form_field"],
                )?,
                "name" | "title" => Value::String(value.to_text()),
                _ => value,
            };
            Ok((name, value))
        })
        .collect::<Result<Properties, Diagnostic>>()
        .map(Value::Object)
}
