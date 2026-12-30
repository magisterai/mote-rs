//! Chart argument normalization; data interpretation belongs to the chart model.
use super::values::*;
use crate::{
    diagnostics::{Diagnostic, Span},
    model::{Properties, Value},
};

const KINDS: &[&str] = &[
    "column",
    "bar",
    "line",
    "stacked_line",
    "percent_stacked_line",
    "pie",
    "doughnut",
    "stacked_column",
    "stacked_bar",
    "percent_stacked_column",
    "percent_stacked_bar",
    "area",
    "stacked_area",
    "percent_stacked_area",
    "radar",
    "filled_radar",
    "scatter",
    "bubble",
    "stock",
    "pie_of_pie",
    "bar_of_pie",
    "waterfall",
    "funnel",
    "histogram",
    "pareto",
    "box_whisker",
    "treemap",
    "sunburst",
];
const LEGEND_POSITIONS: &[(&str, &str)] =
    &[("right", "r"), ("left", "l"), ("top", "t"), ("bottom", "b")];
const LABEL_POSITIONS: &[(&str, &str)] = &[
    ("center", "ctr"),
    ("inside_base", "inBase"),
    ("inside_end", "inEnd"),
    ("outside_end", "outEnd"),
    ("best_fit", "bestFit"),
    ("left", "l"),
    ("right", "r"),
    ("top", "t"),
    ("bottom", "b"),
    ("ctr", "ctr"),
    ("inBase", "inBase"),
    ("inEnd", "inEnd"),
    ("outEnd", "outEnd"),
    ("bestFit", "bestFit"),
    ("l", "l"),
    ("r", "r"),
    ("t", "t"),
    ("b", "b"),
];

pub(super) fn normalize(name: &str, value: Value, span: Span) -> Result<Value, Diagnostic> {
    match name {
        "kind" => normalize_enum(value, span, name, KINDS),
        "title" => title(value, span),
        "width" | "height" => normalize_measure(value, span, name),
        "legend" => legend(value, span),
        "axis" => axis(value, span),
        "colors" => colors(value, span),
        "background" => normalize_color(value, span, name),
        "border" => border(value, span),
        "plot_area" | "gridlines" | "data_labels" => appearance(name, value, span),
        "gap_width" | "overlap" => integer(value, span, name),
        "split" | "bins" => count(value, span, name),
        "bin_width" => bin_width(value, span),
        "totals" => totals(value, span),
        "smooth" | "markers" => normalize_boolean(value, span, name),
        "text" => text(value, span),
        _ => Ok(value),
    }
}

fn choice(
    value: Value,
    span: Span,
    name: &str,
    choices: &[(&str, &str)],
) -> Result<Value, Diagnostic> {
    choices
        .iter()
        .find(|(input, _)| *input == value.to_text())
        .map(|(_, output)| Value::String((*output).into()))
        .ok_or_else(|| {
            Diagnostic::new(
                span,
                format!(
                    "{name} must be one of {}",
                    choices
                        .iter()
                        .map(|(input, _)| *input)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            )
        })
}

fn integer(value: Value, span: Span, name: &str) -> Result<Value, Diagnostic> {
    let number = match value {
        Value::Number(number)
            if number.is_finite()
                && number.fract() == 0.0
                && number >= i64::MIN as f64
                && number < i64::MAX as f64 =>
        {
            Some(number)
        }
        Value::String(text) => text.parse::<i64>().ok().map(|number| number as f64),
        _ => None,
    };
    number
        .map(Value::Number)
        .ok_or_else(|| Diagnostic::new(span, format!("{name} must be an integer")))
}

fn count(value: Value, span: Span, name: &str) -> Result<Value, Diagnostic> {
    match integer(value, span, name)? {
        Value::Number(count) if count >= 1.0 => Ok(Value::Number(count)),
        _ => Err(Diagnostic::new(
            span,
            format!("{name} must be a positive integer"),
        )),
    }
}

fn bin_width(value: Value, span: Span) -> Result<Value, Diagnostic> {
    let width = match value {
        Value::Number(number) => Some(number),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    };
    width
        .filter(|width: &f64| width.is_finite() && *width > 0.0)
        .map(Value::Number)
        .ok_or_else(|| Diagnostic::new(span, "bin_width must be a positive number"))
}

/// The names of categories, or a single one.
fn totals(value: Value, span: Span) -> Result<Value, Diagnostic> {
    let names = match value {
        Value::Array(names) => names,
        value => vec![value],
    };
    names
        .into_iter()
        .map(|name| normalize_identifier(name, span, "totals").map(Value::String))
        .collect::<Result<_, _>>()
        .map(Value::Array)
}

fn title(value: Value, span: Span) -> Result<Value, Diagnostic> {
    let Value::Object(fields) = value else {
        return normalize_identifier(value, span, "title").map(Value::String);
    };
    title_table(fields, span, "title")
}

fn title_table(mut fields: Properties, span: Span, path: &str) -> Result<Value, Diagnostic> {
    if let Some(value) = fields.remove("text") {
        fields.insert(
            "text".into(),
            Value::String(normalize_identifier(value, span, &format!("{path}.text"))?),
        );
    }
    if let Some(value) = fields.remove("size") {
        fields.insert(
            "size".into(),
            normalize_length(value, span, &format!("{path}.size"))?,
        );
    }
    for name in ["bold", "italic"] {
        if let Some(value) = fields.remove(name) {
            fields.insert(
                name.into(),
                normalize_boolean(value, span, &format!("{path}.{name}"))?,
            );
        }
    }
    if let Some(value) = fields.remove("color") {
        fields.insert(
            "color".into(),
            normalize_color(value, span, &format!("{path}.color"))?,
        );
    }
    Ok(Value::Object(fields))
}

fn text(value: Value, span: Span) -> Result<Value, Diagnostic> {
    require_object(value, span, "text")?
        .into_iter()
        .map(|(name, value)| {
            // An unknown member is retained, and the output reports it.
            if name != "size" {
                return Ok((name, value));
            }
            match normalize_length(value, span, "text.size")? {
                size @ Value::Length { value, .. } if value > 0.0 => Ok((name, size)),
                _ => Err(Diagnostic::new(
                    span,
                    "text.size must be a positive length with a unit",
                )),
            }
        })
        .collect::<Result<Properties, Diagnostic>>()
        .map(Value::Object)
}

fn legend(value: Value, span: Span) -> Result<Value, Diagnostic> {
    match value {
        Value::Boolean(_) => Ok(value),
        Value::Object(mut fields) => {
            if let Some(value) = fields.remove("enabled") {
                fields.insert(
                    "enabled".into(),
                    normalize_boolean(value, span, "legend.enabled")?,
                );
            }
            if let Some(value) = fields.remove("position") {
                fields.insert(
                    "position".into(),
                    choice(value, span, "legend.position", LEGEND_POSITIONS)?,
                );
            }
            Ok(Value::Object(fields))
        }
        Value::String(ref text) if text == "true" || text == "false" => {
            Ok(Value::Boolean(text == "true"))
        }
        _ => Ok(Value::Object(Properties::from([(
            "position".into(),
            choice(value, span, "legend", LEGEND_POSITIONS)?,
        )]))),
    }
}

fn colors(value: Value, span: Span) -> Result<Value, Diagnostic> {
    match value {
        Value::Array(values) => values
            .into_iter()
            .map(|value| normalize_color(value, span, "chart color"))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        Value::Object(fields) => fields
            .into_iter()
            .map(|(name, value)| Ok((name.clone(), normalize_color(value, span, &name)?)))
            .collect::<Result<Properties, Diagnostic>>()
            .map(Value::Object),
        _ => Err(Diagnostic::new(
            span,
            "chart colors must be an array or property table",
        )),
    }
}

fn border(value: Value, span: Span) -> Result<Value, Diagnostic> {
    match value {
        Value::Boolean(_) => Ok(value),
        Value::String(_) | Value::Color(_) => normalize_color(value, span, "border"),
        Value::Object(fields) => fields
            .into_iter()
            .map(|(name, value)| {
                let normalized = match name.as_str() {
                    "enabled" => normalize_boolean(value, span, "border.enabled"),
                    "color" => normalize_color(value, span, "border.color"),
                    "width" => normalize_measure(value, span, "border.width"),
                    _ => Ok(value),
                }?;
                Ok((name, normalized))
            })
            .collect::<Result<Properties, Diagnostic>>()
            .map(Value::Object),
        _ => Err(Diagnostic::new(
            span,
            "border must be a boolean, color or property table",
        )),
    }
}

fn appearance(group: &str, value: Value, span: Span) -> Result<Value, Diagnostic> {
    if matches!(value, Value::Boolean(_)) {
        return Ok(value);
    }
    let fields = require_object(value, span, group)?;
    fields
        .into_iter()
        .map(|(name, value)| {
            let path = format!("{group}.{name}");
            let value = match (group, name.as_str()) {
                ("plot_area", "background" | "fill" | "color") | ("gridlines", "color") => {
                    normalize_color(value, span, &path)
                }
                ("plot_area", "border") => border(value, span),
                ("gridlines", "width") => normalize_measure(value, span, &path),
                ("gridlines", "major" | "minor")
                | (
                    "data_labels",
                    "enabled" | "value" | "category" | "series" | "percent" | "percentage",
                ) => normalize_boolean(value, span, &path),
                ("data_labels", "position") => choice(value, span, &path, LABEL_POSITIONS),
                _ => Ok(value),
            }?;
            Ok((name, value))
        })
        .collect::<Result<Properties, Diagnostic>>()
        .map(Value::Object)
}

fn axis(value: Value, span: Span) -> Result<Value, Diagnostic> {
    let Value::Object(mut fields) = value else {
        return Ok(value);
    };
    for name in ["category", "value", "secondary"] {
        if let Some(Value::Object(axis)) = fields.get_mut(name)
            && let Some(visible) = axis.remove("visible")
        {
            let visible = normalize_boolean(visible, span, &format!("axis.{name}.visible"))?;
            axis.insert("visible".into(), visible);
        }
        if let Some(Value::Object(axis)) = fields.get_mut(name)
            && matches!(axis.get("title"), Some(Value::Object(_)))
            && let Some(Value::Object(title)) = axis.remove("title")
        {
            axis.insert(
                "title".into(),
                title_table(title, span, &format!("axis.{name}.title"))?,
            );
        }
    }
    for name in ["category", "value", "secondary"] {
        if let Some(Value::Object(axis)) = fields.get_mut(name) {
            range(axis, span, &format!("axis.{name}"))?;
        }
    }
    Ok(Value::Object(fields))
}

/// The ends of an axis and its step, each a number or a string that is one.
fn range(axis: &mut Properties, span: Span, path: &str) -> Result<(), Diagnostic> {
    let number = |value: Value| {
        match value {
            Value::Number(number) => Some(number),
            Value::String(text) => text.trim().parse::<f64>().ok(),
            _ => None,
        }
        .filter(|number| number.is_finite())
    };
    let mut bounds = [None, None];
    for (bound, name) in bounds.iter_mut().zip(["minimum", "maximum"]) {
        if let Some(value) = axis.remove(name) {
            let number = number(value).ok_or_else(|| {
                Diagnostic::new(span, format!("{path}.{name} must be a finite number"))
            })?;
            axis.insert(name.into(), Value::Number(number));
            *bound = Some(number);
        }
    }
    if let [Some(minimum), Some(maximum)] = bounds
        && minimum >= maximum
    {
        return Err(Diagnostic::new(
            span,
            format!("{path}.minimum must be less than {path}.maximum"),
        ));
    }
    if let Some(value) = axis.remove("step") {
        let step = number(value).filter(|step| *step > 0.0).ok_or_else(|| {
            Diagnostic::new(
                span,
                format!("{path}.step must be a positive finite number"),
            )
        })?;
        if let [Some(minimum), Some(maximum)] = bounds
            && (maximum - minimum) / step > crate::charts::MAXIMUM_VALUE_INTERVALS + 1e-9
        {
            return Err(Diagnostic::new(
                span,
                format!(
                    "{path}.step must divide the range from {path}.minimum to {path}.maximum into no more than 100 intervals"
                ),
            ));
        }
        axis.insert("step".into(), Value::Number(step));
    }
    Ok(())
}
