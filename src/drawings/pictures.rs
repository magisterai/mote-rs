//! DrawingML picture effects shared by document and presentation packages.
use crate::{
    model::Properties,
    properties::{boolean, number, object, text},
};

/// Reports whether a picture is cut to an outline or to a kind of shape other
/// than its frame.
pub(crate) fn is_cut(attributes: &Properties) -> bool {
    attributes.contains_key("outline")
        || !matches!(text(attributes, "kind").as_str(), "" | "rectangle")
}

/// A picture that is cut, as DrawingML holds it.
pub(crate) struct Cut {
    pub geometry: String,
    pub source_rectangle: String,
}

impl Cut {
    /// The size of the frame is in drawing units, and `edges` are the parts of the
    /// source beyond its left, top, right and bottom edges.
    ///
    /// Office fits the source to the box about the outline, so that the part which
    /// belongs to that box is stated in place of the part which the frame has.
    pub fn resolve(attributes: &Properties, size: [i64; 2], edges: [f64; 4]) -> Option<Self> {
        if !is_cut(attributes) {
            return None;
        }
        let shown = [0, 1].map(|axis| 1.0 - edges[axis] - edges[axis + 2]);
        let extents = size.map(|length| (length as f64).max(1.0));
        let contours = contours(attributes, extents);
        let fields: String = ["l", "t", "r", "b"]
            .into_iter()
            .enumerate()
            .filter_map(|(edge, name)| {
                let axis = edge % 2;
                let along = contours
                    .iter()
                    .flatten()
                    .map(|point| point[axis] / extents[axis]);
                let beyond = if edge < 2 {
                    along.fold(f64::INFINITY, f64::min)
                } else {
                    1.0 - along.fold(f64::NEG_INFINITY, f64::max)
                };
                let part = ((edges[edge] + beyond * shown[axis]) * 100_000.0).round() as i64;
                (part != 0).then(|| format!(r#" {name}="{part}""#))
            })
            .collect();
        Some(Self {
            geometry: super::drawingml::geometry(attributes, size),
            source_rectangle: if fields.is_empty() {
                fields
            } else {
                format!("<a:srcRect{fields}/>")
            },
        })
    }
}

/// The contours of the area that a cut picture keeps, from the corner of a frame
/// of the stated size.
pub(crate) fn contours(attributes: &Properties, size: [f64; 2]) -> Vec<Vec<[f64; 2]>> {
    crate::layout::drawings::geometry::of_size(attributes, size)
        .paths
        .into_iter()
        .filter(|path| path.brightness.is_some())
        .flat_map(|path| path.contours)
        .map(|contour| contour.points)
        .collect()
}

fn percent(properties: &Properties, name: &str) -> Option<i64> {
    number(properties, name).map(|value| (value * 1000.0).round() as i64)
}
/// Returns the share of its own alpha that a picture keeps: the product of its
/// `opacity` and the complement of its `effects.transparency`.
pub(crate) fn alpha(attributes: &Properties) -> f64 {
    let opacity = number(attributes, "opacity").map_or(1.0, |value| {
        if value <= 1.0 { value } else { value / 100.0 }.clamp(0.0, 1.0)
    });
    let transparency = object(attributes, "effects")
        .and_then(|effects| number(effects, "transparency"))
        .map_or(0.0, |value| value.clamp(0.0, 100.0) / 100.0);
    opacity * (1.0 - transparency)
}
pub(crate) fn effects(attributes: &Properties) -> String {
    let empty = Properties::new();
    let effects = object(attributes, "effects").unwrap_or(&empty);
    let mut output = String::new();
    let mut luminance = String::new();
    for (name, field) in [("brightness", "bright"), ("contrast", "contrast")] {
        if let Some(value) = percent(effects, name) {
            luminance.push_str(&format!(" {field}=\"{value}\""));
        }
    }
    if !luminance.is_empty() {
        output.push_str(&format!("<a:lum{luminance}/>"));
    }
    if boolean(effects, "grayscale") {
        output.push_str("<a:grayscl/>");
    }
    if attributes.contains_key("opacity") || effects.contains_key("transparency") {
        output.push_str(&format!(
            "<a:alphaModFix amt=\"{}\"/>",
            (alpha(attributes) * 100000.0).round() as i64
        ));
    }
    output
}
