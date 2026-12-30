use super::modern::Modern;
use crate::model::{Properties, Value};
use std::collections::BTreeSet;
fn unknown(properties: &Properties, allowed: &[&str], path: &str, warnings: &mut BTreeSet<String>) {
    for name in properties
        .keys()
        .filter(|name| !allowed.contains(&name.as_str()))
    {
        warnings.insert(format!(
            "{path}.{name} is retained without a chart output effect"
        ));
    }
}

pub(crate) fn warnings(
    attributes: &Properties,
    path: &str,
    flattened: bool,
    native: bool,
    warnings: &mut BTreeSet<String>,
) -> &'static [&'static str] {
    const ALLOWED: &[&str] = &[
        "kind",
        "data",
        "title",
        "width",
        "height",
        "legend",
        "axis",
        "colors",
        "background",
        "border",
        "plot_area",
        "gridlines",
        "data_labels",
        "text",
        "gap_width",
        "overlap",
        "split",
        "totals",
        "bins",
        "bin_width",
        "smooth",
        "markers",
        "name",
    ];
    if let Some(data) = crate::properties::object(attributes, "data") {
        warnings.extend(crate::charts::data_warnings(data, path));
        warnings.extend(crate::charts::mixture_warnings(attributes, path));
    }
    if flattened {
        warnings.insert(format!(
            "{path} chart geometry is omitted from flattened native stories"
        ));
    }
    for (name, fields) in [
        ("legend", &["enabled", "position"][..]),
        ("border", &["enabled", "color", "width"][..]),
        ("gridlines", &["major", "minor", "color", "width"][..]),
        (
            "data_labels",
            &[
                "enabled",
                "value",
                "category",
                "series",
                "percent",
                "percentage",
                "position",
            ][..],
        ),
        ("plot_area", &["background", "fill", "color", "border"][..]),
        ("axis", &["category", "value", "secondary"][..]),
        ("text", &["size"][..]),
    ] {
        if let Some(properties) = crate::properties::object(attributes, name) {
            unknown(properties, fields, &format!("{path}.{name}"), warnings);
        }
    }
    if let Some(plot) = crate::properties::object(attributes, "plot_area")
        && let Some(border) = crate::properties::object(plot, "border")
    {
        unknown(
            border,
            &["enabled", "color", "width"],
            &format!("{path}.plot_area.border"),
            warnings,
        );
    }
    if let Some(axis) = crate::properties::object(attributes, "axis") {
        let kind = crate::properties::text(attributes, "kind");
        for name in ["category", "value", "secondary"] {
            if let Some(properties) = crate::properties::object(axis, name) {
                unknown(
                    properties,
                    if name != "category" || matches!(kind.as_str(), "scatter" | "bubble") {
                        &["title", "name", "visible", "minimum", "maximum", "step"]
                    } else {
                        &["title", "name", "visible"]
                    },
                    &format!("{path}.axis.{name}"),
                    warnings,
                );
            }
        }
        if axis.contains_key("secondary") && !super::mixed::has_two_axes(attributes) {
            warnings.insert(format!(
                "{path}.axis.secondary has no effect unless some series of a column, line or area chart, and not all, have axis = \"secondary\""
            ));
        }
        if kind.contains("percent_stacked") || super::is_circular(&kind) {
            for name in ["minimum", "maximum", "step"] {
                if crate::properties::object(axis, "value")
                    .is_some_and(|value| value.contains_key(name))
                {
                    warnings.insert(format!(
                        "{path}.axis.value.{name} has no effect on {kind} charts"
                    ));
                }
            }
        }
    }
    if crate::properties::text(attributes, "kind").contains("radar") {
        for name in ["category", "value"] {
            let axis = crate::properties::object(attributes, "axis")
                .and_then(|axis| crate::properties::object(axis, name));
            if axis.is_some_and(|axis| axis.contains_key("title") || axis.contains_key("name")) {
                warnings.insert(format!(
                    "{path}.axis.{name}.title has no effect on radar charts"
                ));
            }
        }
    }
    let kind = crate::properties::text(attributes, "kind");
    let is_divided = matches!(kind.as_str(), "pie_of_pie" | "bar_of_pie");
    if attributes.contains_key("split") && !is_divided {
        warnings.insert(format!(
            "{path}.split has an effect only on a pie_of_pie or a bar_of_pie"
        ));
    }
    let has_lines =
        kind == "scatter" || super::is_line(&kind) || super::mixed::has_lines(attributes);
    for name in ["smooth", "markers"] {
        if attributes.contains_key(name) && !has_lines {
            warnings.insert(format!(
                "{path}.{name} has no effect on a chart without lines"
            ));
        }
    }
    if matches!(kind.as_str(), "scatter" | "bubble") {
        let labels =
            crate::charts::appearance::DataLabels::from_value(attributes.get("data_labels"));
        if !matches!(labels.position.as_str(), "" | "ctr" | "l" | "r" | "t" | "b") {
            warnings.insert(format!(
                "{path}.data_labels.position of a {kind} chart is center, left, right, top or bottom; the labels stand to the right"
            ));
        }
        let data = crate::properties::object(attributes, "data");
        if data.is_some_and(|data| data.contains_key("categories") || data.contains_key("labels")) {
            warnings.insert(format!(
                "{path}.data.categories have no effect on {kind} charts"
            ));
        }
    }
    modern_limits(attributes, path, warnings);
    if native {
        kind_limits(attributes, path, warnings);
    }
    ALLOWED
}

/// The arguments that the kinds of chart since Office 2016 alone take, and those that they ignore.
fn modern_limits(attributes: &Properties, path: &str, warnings: &mut BTreeSet<String>) {
    let kind = crate::properties::text(attributes, "kind");
    for (names, owner) in [
        (&["totals"][..], "waterfall"),
        (&["bins", "bin_width"][..], "histogram"),
    ] {
        for name in names {
            if attributes.contains_key(*name) && kind != owner {
                warnings.insert(format!("{path}.{name} has an effect only on a {owner}"));
            }
        }
    }
    let Some(modern) = Modern::named(&kind) else {
        return;
    };
    let mut ignored = |name: &str| {
        warnings.insert(format!("{path}.{name} has no effect on {kind} charts"));
    };
    if attributes.contains_key("bins") && attributes.contains_key("bin_width") {
        ignored("bins beside bin_width");
    }
    let has_values = !modern.is_tree() && modern != Modern::Funnel;
    for (name, is_known) in [
        ("overlap", false),
        ("gap_width", !modern.is_tree()),
        ("gridlines", has_values),
        ("axis", !modern.is_tree()),
        ("data_labels", modern != Modern::BoxWhisker),
    ] {
        if attributes.contains_key(name) && !is_known {
            ignored(name);
        }
    }
    let member = |table: &str, name: &str| {
        crate::properties::object(attributes, table)
            .and_then(|table| table.get(name).cloned())
            .filter(|value| !matches!(value, Value::Boolean(false)))
    };
    for name in ["position", "percent", "percentage"] {
        if member("data_labels", name).is_some() {
            ignored(&format!("data_labels.{name}"));
        }
    }
    if has_values && member("gridlines", "minor").is_some() {
        ignored("gridlines.minor");
    }
    if modern == Modern::Funnel && member("axis", "value").is_some() {
        ignored("axis.value");
    }
    if matches!(modern, Modern::Funnel | Modern::BoxWhisker)
        && let Some(Value::Object(axis)) = member("axis", "category")
        && (axis.contains_key("title") || axis.contains_key("name"))
    {
        ignored("axis.category.title");
    }
    let data = crate::properties::object(attributes, "data");
    let names = data.and_then(|data| data.get("categories").or(data.get("labels")));
    if names.is_some() && matches!(modern, Modern::Histogram | Modern::BoxWhisker) {
        ignored("data.categories");
    }
    let series = data.and_then(|data| data.get("series"));
    if let Some(Value::Array(series)) = series
        && series.len() > 1
        && modern != Modern::BoxWhisker
    {
        warnings.insert(format!(
            "{path}.data.series: a {kind} chart shows only the first of its series"
        ));
    }
    if let (Some(Value::Array(totals)), Some(Value::Array(names))) =
        (attributes.get("totals"), names)
    {
        for total in totals {
            if !names.iter().any(|name| name.to_text() == total.to_text()) {
                warnings.insert(format!(
                    "{path}.totals names {:?}, which is not a category",
                    total.to_text()
                ));
            }
        }
    }
}

fn kind_limits(attributes: &Properties, path: &str, warnings: &mut BTreeSet<String>) {
    let kind = crate::properties::text(attributes, "kind");
    let kind = kind.as_str();
    let labels = crate::charts::appearance::DataLabels::from_value(attributes.get("data_labels"));
    if matches!(kind, "area" | "stacked_area" | "percent_stacked_area") && labels.enabled {
        warnings.insert(format!(
            "{path}.data_labels are omitted from native area charts"
        ));
    }
    if super::is_circular(kind) {
        if labels.enabled && !labels.position.is_empty() {
            warnings.insert(format!("{path}.data_labels.position uses automatic radial placement in native {kind} charts"));
        }
        for name in ["axis", "gridlines"] {
            if attributes.contains_key(name) {
                warnings.insert(format!(
                    "{path}.{name} has no effect on native {kind} charts"
                ));
            }
        }
    }
    if super::is_line(kind) && labels.enabled && !labels.position.is_empty() {
        warnings.insert(format!(
            "{path}.data_labels.position uses automatic placement around native line markers"
        ));
    }
    if matches!(
        kind,
        "area"
            | "stacked_area"
            | "percent_stacked_area"
            | "pie"
            | "doughnut"
            | "scatter"
            | "bubble"
            | "filled_radar"
    ) || super::is_line(kind)
    {
        for name in ["gap_width", "overlap"] {
            if attributes.contains_key(name) {
                warnings.insert(format!(
                    "{path}.{name} has no effect on native {kind} charts"
                ));
            }
        }
    }
}

pub(crate) fn native_warnings(attributes: &Properties) -> Vec<String> {
    let mut warnings = BTreeSet::new();
    kind_limits(attributes, "chart", &mut warnings);
    warnings.into_iter().collect()
}
