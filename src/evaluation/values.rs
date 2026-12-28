//! Shared validation for attribute values and typed helpers.

use crate::diagnostics::{Diagnostic, Span};
use crate::model::{Properties, Unit, Value};

pub(super) fn numeric_value(value: &Value) -> Option<f64> {
    let number = match value {
        Value::Number(number) => *number,
        Value::String(text) => text.parse::<f64>().ok()?,
        _ => return None,
    };
    number.is_finite().then_some(number)
}

pub(super) fn normalize_integer(
    value: Value,
    span: Span,
    property: &str,
    minimum: u32,
) -> Result<Value, Diagnostic> {
    let number = match &value {
        Value::Number(number) => Some(*number),
        Value::String(text) => text.parse::<i64>().ok().map(|number| number as f64),
        _ => None,
    };
    match number {
        Some(number)
            if number.is_finite()
                && number >= f64::from(minimum)
                && number < i64::MAX as f64
                && number.fract() == 0.0 =>
        {
            Ok(Value::Number(number))
        }
        _ => Err(Diagnostic::new(
            span,
            format!(
                "{property} must be a {} integer",
                if minimum == 0 {
                    "non-negative"
                } else {
                    "positive"
                }
            ),
        )),
    }
}

pub(super) fn normalize_boolean(
    value: Value,
    span: Span,
    property: &str,
) -> Result<Value, Diagnostic> {
    match value {
        Value::Boolean(_) => Ok(value),
        Value::String(text) => match text.as_str() {
            "true" | "True" | "TRUE" | "t" | "T" | "1" => Ok(Value::Boolean(true)),
            "false" | "False" | "FALSE" | "f" | "F" | "0" => Ok(Value::Boolean(false)),
            _ => Err(Diagnostic::new(
                span,
                format!("{property} must be a boolean"),
            )),
        },
        _ => Err(Diagnostic::new(
            span,
            format!("{property} must be a boolean"),
        )),
    }
}

/// A length in which a bare number would count the smallest units of an Office
/// file, thousands of which make a point. None but zero can be meant.
pub(super) fn normalize_measure(
    value: Value,
    span: Span,
    property: &str,
) -> Result<Value, Diagnostic> {
    require_unit(&value, span, property)?;
    normalize_length(value, span, property)
}

/// Normalizes a length of either sign.
pub(super) fn signed_measure(
    value: Value,
    span: Span,
    property: &str,
) -> Result<Value, Diagnostic> {
    let magnitude = match &value {
        Value::Length { value, unit } if *value < 0.0 => Value::Length {
            value: -value,
            unit: *unit,
        },
        Value::Number(number) if *number < 0.0 => Value::Number(-number),
        Value::String(text) if text.trim_start().starts_with('-') => {
            Value::String(text.trim_start()[1..].into())
        }
        _ => return normalize_measure(value, span, property),
    };
    match normalize_measure(magnitude, span, property)? {
        Value::Length { value, unit } => Ok(Value::Length {
            value: -value,
            unit,
        }),
        _ => unreachable!("a measure is a length"),
    }
}

/// The places of the tab stops of a paragraph, in any of their forms.
pub(super) fn validate_tabs(value: &Value, span: Span) -> Result<(), Diagnostic> {
    match value {
        Value::Object(fields) => ["position", "pos", "left", "center", "right", "decimal"]
            .iter()
            .filter_map(|name| Some((name, fields.get(*name)?)))
            .try_for_each(|(name, value)| require_unit(value, span, &format!("tabs.{name}"))),
        Value::Array(stops) => stops.iter().try_for_each(|stop| validate_tabs(stop, span)),
        _ => Ok(()),
    }
}

fn require_unit(value: &Value, span: Span, property: &str) -> Result<(), Diagnostic> {
    let Some(number) = numeric_value(value).filter(|number| *number != 0.0) else {
        return Ok(());
    };
    let example = if matches!(property, "line_spacing" | "spacing.line") {
        format!(
            "pt(14); a multiple is spacing = {{ line = {{ rule = \"multiple\", value = {number} }} }}"
        )
    } else {
        format!("pt({number}) or inch({number})")
    };
    Err(Diagnostic::new(
        span,
        format!("{property} needs a unit, as in {example}"),
    ))
}

pub(super) fn normalize_length(
    value: Value,
    span: Span,
    property: &str,
) -> Result<Value, Diagnostic> {
    if let Value::Length {
        value: magnitude, ..
    } = &value
    {
        if *magnitude >= 0.0 && magnitude.is_finite() {
            return Ok(value);
        }
    } else if let Some(magnitude) = numeric_value(&value) {
        if magnitude >= 0.0 {
            return Ok(value);
        }
    } else if let Value::String(text) = &value {
        for unit in [
            Unit::Twip,
            Unit::Point,
            Unit::Inch,
            Unit::Centimetre,
            Unit::Millimetre,
        ] {
            if let Some(magnitude) = text
                .strip_suffix(unit.as_text())
                .and_then(|text| text.trim().parse::<f64>().ok())
                .filter(|number| *number >= 0.0 && number.is_finite())
            {
                return Ok(Value::Length {
                    value: magnitude,
                    unit,
                });
            }
        }
    }
    Err(Diagnostic::new(
        span,
        format!("{property} must be a non-negative length"),
    ))
}

pub(super) fn normalize_color(
    value: Value,
    span: Span,
    property: &str,
) -> Result<Value, Diagnostic> {
    let text = match &value {
        Value::String(text) | Value::Color(text) => text.trim(),
        _ => {
            return Err(Diagnostic::new(
                span,
                format!("{property} must be a hex color"),
            ));
        }
    };
    let Some(digits) = text
        .starts_with('#')
        .then(|| crate::properties::hex_color(text))
        .flatten()
    else {
        return Err(Diagnostic::new(
            span,
            format!("{property} must be a hex color like #fff or #ffffff"),
        ));
    };
    Ok(Value::Color(format!("#{}", digits.to_ascii_lowercase())))
}

/// A color, or several from one edge of an area to another or from its middle.
pub(super) fn normalize_fill(
    value: Value,
    span: Span,
    property: &str,
) -> Result<Value, Diagnostic> {
    let Value::Object(mut fields) = value else {
        return normalize_color(value, span, property);
    };
    let known = ["gradient", "angle", "kind"];
    if let Some(name) = fields.keys().find(|name| !known.contains(&name.as_str())) {
        return Err(Diagnostic::new(span, format!("unknown {property}.{name}")));
    }
    normalize_gradient(&mut fields, span, property)?;
    Ok(Value::Object(fields))
}

/// Gives each color of a gradient its place: those that state none stand at equal
/// distances between their neighbors.
pub(super) fn normalize_gradient(
    fields: &mut Properties,
    span: Span,
    property: &str,
) -> Result<(), Diagnostic> {
    let invalid = |message: &str| Diagnostic::new(span, format!("{property}.{message}"));
    let stops = match fields.remove("gradient") {
        Some(Value::Array(stops)) => stops,
        // A table written as a sequence may arrive with its positions as names.
        Some(Value::Object(stops)) => stops.into_values().collect(),
        _ => return Err(invalid("gradient must be a list of colors")),
    };
    if stops.len() < 2 {
        return Err(invalid("gradient needs two colors or more"));
    }
    let count = stops.len();
    let mut places: Vec<Option<f64>> = Vec::new();
    let mut colors = Vec::new();
    for stop in stops {
        let (color, place) = match stop {
            Value::Object(mut stop) => (stop.remove("color"), stop.remove("position")),
            color => (Some(color), None),
        };
        let color = color.ok_or_else(|| invalid("gradient needs a color at each position"))?;
        colors.push(normalize_color(
            color,
            span,
            &format!("{property}.gradient"),
        )?);
        let place = place.map(|place| {
            let place = place.to_text().parse::<f64>().ok();
            place
                .filter(|place| (0.0..=100.0).contains(place))
                .ok_or_else(|| invalid("gradient position must be a number from 0 to 100"))
        });
        places.push(place.transpose()?);
    }
    places[0].get_or_insert(0.0);
    places[count - 1].get_or_insert(100.0);
    let mut stated = 0;
    for index in 1..count {
        let Some(end) = places[index] else { continue };
        let start = places[stated].expect("the first place is stated");
        if end < start {
            return Err(invalid("gradient positions must ascend"));
        }
        let count = (index - stated) as f64;
        let between = places[stated + 1..index].iter_mut();
        for (offset, place) in between.enumerate() {
            *place = Some(start + (end - start) * (offset + 1) as f64 / count);
        }
        stated = index;
    }
    let stops = colors.into_iter().zip(places).map(|(color, place)| {
        let place = Value::Number(place.expect("every place is known"));
        Value::Object(Properties::from([
            ("color".into(), color),
            ("position".into(), place),
        ]))
    });
    fields.insert("gradient".into(), Value::Array(stops.collect()));
    if let Some(kind) = fields.remove("kind") {
        let name = format!("{property}.kind");
        let kind = normalize_enum(kind, span, &name, &["linear", "radial"])?;
        fields.insert("kind".into(), kind);
    }
    if let Some(angle) = fields.get("angle")
        && !matches!(angle, Value::Number(angle) if angle.is_finite())
    {
        return Err(invalid("angle must be a number of degrees"));
    }
    Ok(())
}

pub(super) fn require_string(
    value: Value,
    span: Span,
    property: &str,
) -> Result<Value, Diagnostic> {
    match value {
        Value::String(_) => Ok(value),
        _ => Err(Diagnostic::new(
            span,
            format!("{property} must be a string"),
        )),
    }
}

pub(super) fn normalize_identifier(
    value: Value,
    span: Span,
    property: &str,
) -> Result<String, Diagnostic> {
    match value {
        Value::String(text) => Ok(text),
        Value::Number(number) if number.is_finite() => Ok(number.to_string()),
        _ => Err(Diagnostic::new(
            span,
            format!("{property} must be a string or number"),
        )),
    }
}

pub(super) fn normalize_enum(
    value: Value,
    span: Span,
    property: &str,
    choices: &[&str],
) -> Result<Value, Diagnostic> {
    if matches!(&value, Value::String(text) if choices.contains(&text.as_str())) {
        return Ok(value);
    }
    Err(Diagnostic::new(
        span,
        format!("{property} must be one of {}", choices.join(", ")),
    ))
}

pub(super) fn require_object(
    value: Value,
    span: Span,
    property: &str,
) -> Result<Properties, Diagnostic> {
    match value {
        Value::Object(fields) => Ok(fields),
        _ => Err(Diagnostic::new(
            span,
            format!("{property} must be a property object"),
        )),
    }
}
