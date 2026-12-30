use super::{Error, Form, Series, boolean, text, text_or};
use crate::model::{Properties, Value};

/// The path of a category: its name, or several from the outermost inward.
fn path(value: &Value) -> Vec<String> {
    match value {
        Value::Array(names) => names.iter().map(Value::to_text).collect(),
        _ => vec![value.to_text()],
    }
}

pub(super) fn resolve(data: Option<&Properties>) -> Result<(Vec<Vec<String>>, Vec<Series>), Error> {
    let Some(data) = data else {
        return Ok((Vec::new(), Vec::new()));
    };
    let mut categories = ["categories", "labels"]
        .into_iter()
        .find_map(|name| {
            array(data.get(name)).map(|values| values.iter().map(path).collect::<Vec<_>>())
        })
        .unwrap_or_default();
    let mut series = if let Some(series) = array(data.get("series")) {
        series
            .iter()
            .enumerate()
            .filter_map(|(index, value)| {
                let Value::Object(fields) = value else {
                    return None;
                };
                array(fields.get("values")).map(|values| {
                    let name = text_or(fields.get("name"), &format!("Series {}", index + 1));
                    Ok::<_, Error>(Series {
                        form: Form::named(&text(fields.get("kind"))),
                        is_smooth: fields.get("smooth").map(|value| boolean(Some(value))),
                        has_markers: fields.get("markers").map(|value| boolean(Some(value))),
                        is_secondary: text(fields.get("axis")) == "secondary",
                        ..resolve_series(name, values, fields)?
                    })
                })
            })
            .collect::<Result<Vec<_>, _>>()?
    } else if let Some(values) = array(data.get("values")) {
        vec![resolve_series(
            text_or(data.get("name"), "Series 1"),
            values,
            data,
        )?]
    } else {
        Vec::new()
    };
    for (index, series) in series.iter_mut().enumerate() {
        series.index = index;
    }
    if categories.is_empty() {
        let count = series
            .iter()
            .map(|series| series.values.len())
            .max()
            .unwrap_or_default();
        categories = (1..=count).map(|index| vec![index.to_string()]).collect();
    }
    Ok((categories, series))
}
/// The stated members of the data that the chart cannot read. Each is passed
/// over or charted as zero, so that without a warning the chart would be drawn
/// empty or flat with no account of the cause.
pub(crate) fn warnings(data: &Properties, path: &str) -> Vec<String> {
    let mut warnings = Vec::new();
    let category_members = ["categories", "labels"].map(|name| (name, stated(data, name)));
    if !category_members
        .iter()
        .any(|(_, value)| matches!(value, Some(Value::Array(_))))
    {
        for (name, _) in category_members.iter().filter(|(_, value)| value.is_some()) {
            warnings.push(format!(
                "{path}.data.{name} is not an array and gives the chart no categories"
            ));
        }
    }
    match stated(data, "series") {
        Some(Value::Array(series)) => {
            for (index, entry) in series.iter().enumerate() {
                let path = format!("{path}.data.series entry {}", index + 1);
                match entry {
                    Value::Object(fields) => {
                        values_warnings(
                            &format!("{path} values"),
                            fields.get("values"),
                            &mut warnings,
                        );
                        for name in ["x", "sizes"] {
                            places_warnings(&path, name, fields, &mut warnings);
                        }
                    }
                    _ => warnings.push(format!(
                        "{path} is not a table with a values array and gives the chart no series"
                    )),
                }
            }
        }
        // A series member that is no array yields to the single-series form.
        series => match stated(data, "values") {
            Some(values) => {
                values_warnings(&format!("{path}.data.values"), Some(values), &mut warnings)
            }
            None if series.is_some() => warnings.push(format!(
                "{path}.data.series is not an array and gives the chart no series"
            )),
            None => {}
        },
    }
    warnings
}

fn stated<'value>(fields: &'value Properties, name: &str) -> Option<&'value Value> {
    fields.get(name).filter(|value| **value != Value::Nil)
}

/// The points of a scatter chart have a place and a value each, and those of a bubble chart a
/// size.
fn places_warnings(path: &str, name: &str, series: &Properties, warnings: &mut Vec<String>) {
    let Some(places) = stated(series, name) else {
        return;
    };
    let path = format!("{path} {name}");
    let Value::Array(places) = places else {
        warnings.push(format!(
            "{path} is not an array; {}",
            if name == "x" {
                "the points stand at 1, 2 and so on"
            } else {
                "all bubbles have one size"
            }
        ));
        return;
    };
    for (index, _) in places
        .iter()
        .enumerate()
        .filter(|(_, place)| number(place).is_none())
    {
        warnings.push(format!(
            "{path} entry {} is not a number and is charted as zero",
            index + 1
        ));
    }
    let count = array(series.get("values")).map_or(0, <[Value]>::len);
    if places.len() != count {
        warnings.push(format!(
            "{path} has {} entries for {count} values; the others are not charted",
            places.len()
        ));
    }
}

fn values_warnings(path: &str, values: Option<&Value>, warnings: &mut Vec<String>) {
    let Some(Value::Array(values)) = values else {
        warnings.push(format!(
            "{path} is not an array and gives the chart no series"
        ));
        return;
    };
    for (index, value) in values.iter().enumerate() {
        if number(value).is_none() {
            warnings.push(format!(
                "{path} entry {} is not a number and is charted as zero",
                index + 1
            ));
        }
    }
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => Some(*number),
        _ => value.to_text().trim().parse().ok(),
    }
}

fn array(value: Option<&Value>) -> Option<&[Value]> {
    match value? {
        Value::Array(values) => Some(values),
        _ => None,
    }
}
/// Points whose places are not stated stand at 1, 2 and so on.
fn resolve_series(name: String, values: &[Value], fields: &Properties) -> Result<Series, Error> {
    let finite = |values: &[Value], member: &str| {
        values
            .iter()
            .enumerate()
            .map(|(index, value)| {
                let number = number(value).unwrap_or_default();
                if number.is_finite() {
                    Ok(number)
                } else {
                    Err(Error::InvalidValue(format!(
                        "chart series {name:?} {member} {} must be finite",
                        index + 1
                    )))
                }
            })
            .collect::<Result<Vec<_>, _>>()
    };
    let values = finite(values, "value")?;
    let sizes = match array(fields.get("sizes")) {
        Some(sizes) => finite(sizes, "size")?,
        None => vec![1.0; values.len()],
    };
    let places = match array(fields.get("x")) {
        Some(places) => finite(places, "x")?,
        None => (1..=values.len()).map(|index| index as f64).collect(),
    };
    Ok(Series {
        name,
        values,
        places,
        sizes,
        ..Series::default()
    })
}

/// Check every chart before output, including charts in stories that may be flattened.
pub(crate) fn validate_document(document: &crate::model::Document) -> Result<(), Error> {
    validate_content(&document.content)?;
    for section in &document.sections {
        validate_content(&section.content)?;
        for story in section.stories() {
            validate_content(&story.content)?;
        }
    }
    Ok(())
}

fn validate_content(content: &[crate::model::Content]) -> Result<(), Error> {
    for node in content {
        if let crate::model::Content::Element(element) = node {
            if element.kind == crate::model::ElementKind::Chart {
                resolve(crate::properties::object(&element.attributes, "data"))?;
            }
            validate_content(&element.children)?;
        }
    }
    Ok(())
}
