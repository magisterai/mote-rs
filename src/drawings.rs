//! Drawing text defaults shared by editable and native output.
pub(crate) mod content;
pub(crate) mod curves;
pub(crate) mod drawingml;
pub(crate) mod gradient;
pub(crate) mod outline;
pub(crate) mod paragraphs;
pub(crate) mod pictures;
pub(crate) mod presets;
pub(crate) mod sites;
use crate::{
    model::{Content, Element, ElementKind, Properties, Unit, Value},
    properties::object,
};

/// Returns the content with each group replaced by the objects it holds, in
/// their order, however deeply the groups are nested.
pub(crate) fn ungrouped(content: &[Content]) -> Vec<Content> {
    let mut output = Vec::new();
    for node in content {
        match node {
            Content::Element(element) if element.kind == ElementKind::Group => {
                output.extend(ungrouped(&element.children));
            }
            _ => output.push(node.clone()),
        }
    }
    output
}

/// How the text of a page and an object with a place pass each other.
pub(crate) const WRAPS: [&str; 2] = ["in_front", "behind"];

/// Reports whether an object lies behind the text of its page, and not in front
/// of it.
pub(crate) fn lies_behind(element: &Element) -> bool {
    crate::properties::text(&element.attributes, "wrap") == "behind"
}

/// Reports whether a document sets an object in the text: a shape or a group
/// whose position states no place. An object that states a place is fixed on
/// its page.
pub(crate) fn flows(element: &Element) -> bool {
    matches!(element.kind, ElementKind::Shape | ElementKind::Group)
        && object(&element.attributes, "position")
            .is_none_or(|position| !position.contains_key("x") && !position.contains_key("y"))
}

/// The place on its page that a picture states, in points.
pub(crate) fn picture_place(attributes: &Properties) -> Option<[f64; 2]> {
    let position = object(attributes, "position")?;
    let coordinate = |name| {
        position
            .get(name)
            .and_then(|value| length_in_drawing_units(Some(value)))
            .map(|units| units as f64 / 12700.0)
    };
    Some([coordinate("x")?, coordinate("y")?])
}

/// Returns the width of the border of a picture in drawing units.
pub(crate) fn border_width(attributes: &Properties) -> i64 {
    object(attributes, "border")
        .filter(|border| crate::properties::text(border, "style") != "none")
        .map_or(0, |border| {
            length_in_drawing_units(border.get("width")).unwrap_or(12700)
        })
}

/// Returns the corner of a group within its container, in drawing units.
pub(crate) fn group_corner(element: &Element) -> [i64; 2] {
    let offset = object(&element.attributes, "position");
    ["x", "y"].map(|name| {
        length_in_drawing_units(offset.and_then(|offset| offset.get(name))).unwrap_or(0)
    })
}

/// Returns the width and height of the frame of a group, in drawing units:
/// those its position states, or else the reach of its objects to the right
/// of and below its corner.
pub(crate) fn group_size(element: &Element) -> [i64; 2] {
    let position = object(&element.attributes, "position");
    let reach = element
        .children
        .iter()
        .filter_map(|child| match child {
            Content::Element(child) => Some(reach(child)),
            Content::Text(_) => None,
        })
        .fold([0, 0], |first, second| {
            [first[0].max(second[0]), first[1].max(second[1])]
        });
    let stated = |name| length_in_drawing_units(position.and_then(|position| position.get(name)));
    [
        stated("width").unwrap_or(reach[0]),
        stated("height").unwrap_or(reach[1]),
    ]
}

/// Returns the right and bottom edges of an object within its container.
fn reach(element: &Element) -> [i64; 2] {
    match element.kind {
        ElementKind::Group => {
            let (corner, size) = (group_corner(element), group_size(element));
            [corner[0] + size[0], corner[1] + size[1]]
        }
        _ => crate::presentation::extent(element)
            .map_or([0, 0], |[_, _, right, bottom]| [right, bottom]),
    }
}

/// Returns the rotation of an object in degrees, at the precision of DrawingML.
pub(crate) fn rotation(attributes: &Properties) -> f64 {
    let degrees = crate::properties::number(attributes, "rotation").unwrap_or(0.0);
    (degrees * 60000.0).round() / 60000.0
}

/// Returns the size of the smallest upright rectangle about a frame that is
/// turned about its centre: the room that the frame takes in the text.
pub(crate) fn turned_size([width, height]: [f64; 2], degrees: f64) -> [f64; 2] {
    let (sine, cosine) = degrees.to_radians().sin_cos();
    let (sine, cosine) = (sine.abs(), cosine.abs());
    [
        width * cosine + height * sine,
        width * sine + height * cosine,
    ]
}

/// Returns the edges of the smallest upright rectangle about a shape or a group
/// as it is turned, from the corner of its frame, in points: left, top, right
/// and bottom. A part that is turned may reach beyond the frame of its group.
pub(crate) fn room(element: &Element) -> [f64; 4] {
    let mut corners = Vec::new();
    collect_corners(element, &mut corners);
    let edge = |axis: usize, choose: fn(f64, f64) -> f64, start| {
        corners
            .iter()
            .map(|corner| corner[axis])
            .fold(start, choose)
    };
    [
        edge(0, f64::min, f64::INFINITY),
        edge(1, f64::min, f64::INFINITY),
        edge(0, f64::max, f64::NEG_INFINITY),
        edge(1, f64::max, f64::NEG_INFINITY),
    ]
}

/// Adds the corners of the frame of an object, and those of its parts, from the
/// corner of the frame and as the object is turned about the centre of it.
fn collect_corners(element: &Element, corners: &mut Vec<[f64; 2]>) {
    let points = |units: [i64; 2]| units.map(|value| value as f64 / 12700.0);
    let first = corners.len();
    let [width, height] = if element.kind == ElementKind::Group {
        points(group_size(element))
    } else {
        let [left, top, right, bottom] = crate::presentation::extent(element).unwrap_or_default();
        points([right - left, bottom - top])
    };
    corners.extend([[0.0, 0.0], [width, 0.0], [0.0, height], [width, height]]);
    if element.kind == ElementKind::Group {
        for child in &element.children {
            let Content::Element(child) = child else {
                continue;
            };
            let part = corners.len();
            collect_corners(child, corners);
            let [x, y] = points(match child.kind {
                ElementKind::Group => group_corner(child),
                _ => {
                    crate::presentation::extent(child).map_or([0, 0], |[left, top, ..]| [left, top])
                }
            });
            for corner in &mut corners[part..] {
                *corner = [corner[0] + x, corner[1] + y];
            }
        }
    }
    // A line has no rotation of its own.
    if element.kind == ElementKind::Line {
        return;
    }
    let degrees = rotation(&element.attributes);
    if degrees != 0.0 {
        let (sine, cosine) = degrees.to_radians().sin_cos();
        for corner in &mut corners[first..] {
            let [x, y] = [corner[0] - width / 2.0, corner[1] - height / 2.0];
            *corner = [
                width / 2.0 + x * cosine - y * sine,
                height / 2.0 + x * sine + y * cosine,
            ];
        }
    }
}

/// Writes the effect extent of a drawing that stands in the text, whose room
/// has the stated edges in points from the corner of its frame. Word gives the
/// drawing the room of its extent and its effect extent together, and cuts off
/// what lies above or below. It exchanges the width and the height of a frame
/// that is turned by at least 45 and less than 135 degrees, or by the opposite
/// angle, before it adds the effect extent, which may then be negative.
pub(crate) fn effect_extent(size: [i64; 2], degrees: f64, room: [f64; 4]) -> String {
    let size = size.map(|length| length as f64 / 12700.0);
    let frame = if (45.0..135.0).contains(&degrees.rem_euclid(180.0)) {
        [size[1], size[0]]
    } else {
        size
    };
    let units = |points: f64| (points * 12700.0).round() as i64;
    let before = |axis: usize| units((size[axis] - frame[axis]) / 2.0 - room[axis]);
    let after = |axis: usize| units(room[axis + 2] - (size[axis] + frame[axis]) / 2.0);
    format!(
        r#"<wp:effectExtent l="{}" t="{}" r="{}" b="{}"/>"#,
        before(0),
        before(1),
        after(0),
        after(1)
    )
}

pub(crate) fn text_properties(attributes: &Properties) -> Properties {
    let mut merged = attributes.clone();
    merged.remove("text");
    // The opacity and the shadow of a frame are none of its text.
    for name in crate::text_effects::ATTRIBUTES {
        merged.remove(name);
    }
    if let Some(text) = object(attributes, "text") {
        merged.extend(text.clone());
    }
    for (name, value) in [
        ("font", Value::String("Aptos".into())),
        (
            "size",
            Value::Length {
                value: 18.0,
                unit: Unit::Point,
            },
        ),
        ("color", Value::Color("#000000".into())),
    ] {
        merged.entry(name.into()).or_insert(value);
    }
    merged
}

pub(crate) fn paragraph_properties(text: &Properties) -> Properties {
    let mut paragraph = object(text, "paragraph").cloned().unwrap_or_default();
    for name in [
        "alignment",
        "spacing",
        "spacing_before",
        "spacing_after",
        "line_spacing",
        "indent",
    ] {
        if let Some(value) = text.get(name) {
            paragraph
                .entry(name.into())
                .or_insert_with(|| value.clone());
        }
    }
    for name in ["spacing_before", "spacing_after"] {
        paragraph.entry(name.into()).or_insert(Value::Length {
            value: 0.0,
            unit: Unit::Point,
        });
    }
    paragraph
}

/// The percentage of its size at which a text that shrinks is drawn, and the one by which its
/// line spacing is less. PowerPoint stores both.
pub(crate) const SCALE: &str = "scale";
pub(crate) const LINE_SPACING_REDUCTION: &str = "line_spacing_reduction";

/// Whether a text states how much it shrinks, although it does not.
pub(crate) fn has_idle_scale(text: &Properties) -> bool {
    let is_stated = [SCALE, LINE_SPACING_REDUCTION].map(|name| text.contains_key(name));
    is_stated.contains(&true) && crate::properties::text(text, "fit") != "shrink"
}

pub(crate) fn idle_scale(path: &str) -> String {
    format!("{path}.text states a scale, which has no effect without fit = \"shrink\"")
}

pub(crate) const TEXT_ATTRIBUTES: &[&str] = &[
    "alignment",
    "background",
    "bold",
    "color",
    "double_strike",
    "fit",
    "font",
    "highlight",
    "indent",
    "italic",
    "line_spacing",
    "list",
    "margin",
    "paragraph",
    "size",
    "small_caps",
    "spacing",
    "spacing_after",
    "spacing_before",
    "strike",
    "style",
    "underline",
    "vertical_alignment",
];

/// Extract text values without importing a shape's fill, border or placement.
pub(crate) fn text_attributes(attributes: &Properties) -> Properties {
    let mut text: Properties = attributes
        .iter()
        .filter(|(name, _)| TEXT_ATTRIBUTES.contains(&name.as_str()))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    if let Some(nested) = object(attributes, "text") {
        text.extend(nested.clone());
    }
    text
}

pub(crate) fn length_in_drawing_units(value: Option<&Value>) -> Option<i64> {
    let text = value.map(Value::to_text).unwrap_or_default();
    let (number, units) = ["twip", "pt", "in", "cm", "mm"]
        .into_iter()
        .find_map(|unit| text.strip_suffix(unit).map(|number| (number, unit)))
        .unwrap_or((&text, ""));
    let number: f64 = number.trim().parse().ok()?;
    let converted = match units {
        "twip" => number * 635.0,
        "pt" => number * 12700.0,
        "in" => number * 914400.0,
        "cm" => number * 914400.0 / 2.54,
        "mm" => number * 914400.0 / 25.4,
        _ => number,
    };
    (converted.is_finite() && converted >= i64::MIN as f64 && converted < i64::MAX as f64)
        .then(|| converted.round() as i64)
}
