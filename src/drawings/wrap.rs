//! How an object and the text of its document pass each other.
use super::{group_corner, group_size, rotation};
use crate::{
    layout::drawings::geometry,
    model::{Content, Element, ElementKind, Properties},
    properties::{object, text},
};

/// The places of an object that takes no room in the text.
pub(crate) const LAYERS: [&str; 2] = ["in_front", "behind"];
/// Those, and the ways in which the text gives way to an object.
pub(crate) const WRAPS: [&str; 5] = ["in_front", "behind", "square", "tight", "top_and_bottom"];
/// The distance in points between an object and the text beside it, which is that of Word.
pub(crate) const DISTANCE: f64 = 9.0;

/// How the text gives way to an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Around {
    /// It runs beside the rectangle about the object.
    Square,
    /// It runs along the outline of the object.
    Tight,
    /// It stops above the object and goes on below it.
    TopAndBottom,
}

pub(crate) fn around(attributes: &Properties) -> Option<Around> {
    Some(match text(attributes, "wrap").as_str() {
        "square" => Around::Square,
        "tight" => Around::Tight,
        "top_and_bottom" => Around::TopAndBottom,
        _ => return None,
    })
}

/// The places from which the position of an object is measured.
pub(crate) const ANCHORS: [&str; 2] = ["page", "paragraph"];

/// Where an object stands that takes no room as a block of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standing {
    /// At a place of its page.
    Page,
    /// At a side of its column, level with the block after it, and it moves with that.
    Side(&'static str),
    /// At a distance from the left edge of its column and the top of the block after it, with
    /// which it moves.
    Paragraph,
}

impl Standing {
    /// None for a block of the text.
    pub fn of(element: &Element) -> Option<Self> {
        let attributes = &element.attributes;
        let position = object(attributes, "position");
        let states = |name: &str| position.is_some_and(|position| position.contains_key(name));
        if states("x") || states("y") {
            let is_kept = position.is_some_and(|position| text(position, "anchor") == "paragraph");
            return Some(if is_kept { Self::Paragraph } else { Self::Page });
        }
        around(attributes).map(|_| Self::Side(side(element)))
    }
    pub fn moves_with_text(self) -> bool {
        self != Self::Page
    }
}

/// Whether an object moves with the block after it and takes no room as a block itself.
pub(crate) fn floats(element: &Element) -> bool {
    Standing::of(element).is_some_and(Standing::moves_with_text)
}

/// The side of its column at which an object without a place stands. The alignment of a shape is
/// that of its text.
fn side(element: &Element) -> &'static str {
    let alignment = match element.kind {
        ElementKind::Shape => String::new(),
        ElementKind::Image => crate::media::image_alignment(&element.attributes),
        _ => text(&element.attributes, "alignment"),
    };
    match alignment.as_str() {
        "center" => "center",
        "right" => "right",
        _ => "left",
    }
}

/// The outline of an object, as Word takes it: a polygon which is as wide at each height as the
/// object. The space between the parts of an object is a part of it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Silhouette {
    corners: Vec<[f64; 2]>,
}

/// The number of heights at which the width of an object is taken.
const ROWS: usize = 48;

type Contours = Vec<Vec<[f64; 2]>>;

impl Silhouette {
    /// The outline of a shape or a group from the corner of its frame, before it is turned.
    pub fn upright(element: &Element) -> Self {
        let mut element = element.clone();
        element.attributes.remove("rotation");
        let mut contours = Vec::new();
        collect(&element, &mut contours);
        Self::about(&contours)
    }
    /// The same of a picture with a frame of the stated size, which may be cut.
    pub fn upright_picture([width, height]: [f64; 2], mut contours: Contours) -> Self {
        if contours.is_empty() {
            let corners = [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]];
            contours.push(corners.to_vec());
        }
        Self::about(&contours)
    }
    fn about(contours: &[Vec<[f64; 2]>]) -> Self {
        let heights = contours.iter().flatten().map(|[_, height]| *height);
        let [top, bottom] = heights.fold([f64::INFINITY, f64::NEG_INFINITY], |ends, height| {
            [ends[0].min(height), ends[1].max(height)]
        });
        let heights = (0..=ROWS).map(|row| top + (bottom - top) * row as f64 / ROWS as f64);
        let rows: Vec<_> = heights
            .filter_map(|height| Some((height, reach(contours, height, height)?)))
            .collect();
        let right = rows.iter().map(|(height, [_, right])| [*right, *height]);
        let left = rows
            .iter()
            .rev()
            .map(|(height, [left, _])| [*left, *height]);
        Self {
            corners: right.chain(left).collect(),
        }
    }
    /// The outline once the object is turned about the centre of its frame, from a corner that is
    /// stated from that of the frame.
    pub fn turned(mut self, size: [f64; 2], degrees: f64, corner: [f64; 2]) -> Self {
        turn(std::slice::from_mut(&mut self.corners), size, degrees);
        for point in &mut self.corners {
            *point = [point[0] - corner[0], point[1] - corner[1]];
        }
        self
    }
    /// The outline of a drawing as it is turned, from the corner of its room.
    pub fn of_drawing(element: &Element) -> Self {
        let points = |units: [i64; 2]| units.map(|value| value as f64 / 12700.0);
        let size = match element.kind {
            ElementKind::Group => points(group_size(element)),
            _ => {
                let [left, top, right, bottom] = points_of_extent(element);
                [right - left, bottom - top]
            }
        };
        let [left, top, ..] = super::room(element);
        Self::upright(element).turned(size, rotation(&element.attributes), [left, top])
    }
    /// The left and the right end of the object between two heights.
    pub fn between(&self, top: f64, bottom: f64) -> Option<[f64; 2]> {
        reach(std::slice::from_ref(&self.corners), top, bottom)
    }
    pub fn corners(&self) -> &[[f64; 2]] {
        &self.corners
    }
}

/// The corners of the outline of a shape or a group before it is turned, in points from the corner
/// of its frame. The first half leads down its right side, and the other up its left.
pub fn outline(element: &Element) -> Vec<[f64; 2]> {
    Silhouette::upright(element).corners
}

/// How far some closed contours reach to both sides between two heights.
fn reach(contours: &[Vec<[f64; 2]>], top: f64, bottom: f64) -> Option<[f64; 2]> {
    let mut found: Option<[f64; 2]> = None;
    let mut note = |x: f64| {
        let [left, right] = found.unwrap_or([x, x]);
        found = Some([left.min(x), right.max(x)]);
    };
    for contour in contours {
        for (index, start) in contour.iter().enumerate() {
            let end = contour[(index + 1) % contour.len()];
            let (upper, lower) = if start[1] <= end[1] {
                (*start, end)
            } else {
                (end, *start)
            };
            if upper[1] > bottom || lower[1] < top {
                continue;
            }
            let along = |height: f64| {
                let share = (height - upper[1]) / (lower[1] - upper[1]);
                upper[0] + (lower[0] - upper[0]) * share
            };
            if (lower[1] - upper[1]).abs() < f64::EPSILON {
                note(upper[0]);
                note(lower[0]);
            } else {
                note(along(upper[1].max(top)));
                note(along(lower[1].min(bottom)));
            }
        }
    }
    found
}

fn turn(contours: &mut [Vec<[f64; 2]>], [width, height]: [f64; 2], degrees: f64) {
    if degrees == 0.0 {
        return;
    }
    let (sine, cosine) = degrees.to_radians().sin_cos();
    for point in contours.iter_mut().flatten() {
        let [x, y] = [point[0] - width / 2.0, point[1] - height / 2.0];
        *point = [
            width / 2.0 + x * cosine - y * sine,
            height / 2.0 + x * sine + y * cosine,
        ];
    }
}

/// Adds the outlines of an object and of its parts, from the corner of its frame.
fn collect(element: &Element, contours: &mut Contours) {
    let points = |units: [i64; 2]| units.map(|value| value as f64 / 12700.0);
    match element.kind {
        ElementKind::Group => {
            let first = contours.len();
            for child in &element.children {
                let Content::Element(child) = child else {
                    continue;
                };
                let part = contours.len();
                collect(child, contours);
                let corner = match child.kind {
                    ElementKind::Group => group_corner(child),
                    _ => crate::presentation::extent(child)
                        .map_or([0, 0], |[left, top, ..]| [left, top]),
                };
                let [x, y] = points(corner);
                for point in contours[part..].iter_mut().flatten() {
                    *point = [point[0] + x, point[1] + y];
                }
            }
            let degrees = rotation(&element.attributes);
            turn(&mut contours[first..], points(group_size(element)), degrees);
        }
        ElementKind::Line => {
            let course = super::line_course(&element.attributes);
            let [left, top, ..] = points_of_extent(element);
            contours.push(
                course
                    .into_iter()
                    .map(|[x, y]| [x - left, y - top])
                    .collect(),
            );
        }
        _ => {
            let [_, _, width, height] = geometry::rectangle(&element.attributes);
            let bounds = [0.0, 0.0, width, height];
            let paths = geometry::within_frame(&element.attributes).paths;
            let outlines = paths.into_iter().flat_map(|path| path.contours);
            contours.extend(
                outlines.map(|contour| {
                    geometry::transform(contour.points, bounds, &element.attributes)
                }),
            );
        }
    }
}

fn points_of_extent(element: &Element) -> [f64; 4] {
    crate::presentation::extent(element)
        .unwrap_or_default()
        .map(|value| value as f64 / 12700.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawing(source: &str) -> Element {
        let document = crate::compile(source).unwrap();
        let Some(Content::Element(element)) = document.content.first() else {
            panic!("no drawing")
        };
        Element::clone(element)
    }
    fn near(found: Option<[f64; 2]>, expected: [f64; 2]) {
        let found = found.unwrap();
        let differs = |index: usize| (found[index] - expected[index]).abs() > 0.5;
        assert!(!differs(0) && !differs(1), "{found:?} for {expected:?}");
    }

    #[test]
    fn a_circle_is_as_wide_as_the_rows_beside_it_see() {
        let circle = drawing(
            "#shape(position = { width = pt(100), height = pt(100) }, kind = \"ellipse\", fill = \"#ff0000\")",
        );
        let outline = Silhouette::of_drawing(&circle);
        near(outline.between(50.0, 50.0), [0.0, 100.0]);
        // A chord at a tenth of the height is three fifths of the width.
        near(outline.between(0.0, 10.0), [20.0, 80.0]);
        assert!(outline.between(101.0, 120.0).is_none());
    }

    #[test]
    fn the_parts_of_a_group_are_turned_with_it() {
        let group = drawing(
            "#group(rotation = 90)[\n#shape(position = { x = pt(0), y = pt(0), width = pt(100), height = pt(20) })\n#shape(position = { x = pt(80), y = pt(0), width = pt(20), height = pt(60) })\n]",
        );
        let outline = Silhouette::of_drawing(&group);
        // The bar along the top stands on the right, and its foot points to the left below.
        near(outline.between(0.0, 70.0), [39.0, 60.0]);
        near(outline.between(85.0, 95.0), [0.0, 60.0]);
    }

    #[test]
    fn a_picture_that_is_turned_is_a_rhombus_between_its_corners() {
        let room = 100.0 * 2f64.sqrt();
        let corner = [(100.0 - room) / 2.0; 2];
        let upright = Silhouette::upright_picture([100.0; 2], Vec::new());
        let outline = upright.turned([100.0; 2], 45.0, corner);
        near(outline.between(room / 2.0, room / 2.0), [0.0, room]);
        near(
            outline.between(0.0, 10.0),
            [room / 2.0 - 10.0, room / 2.0 + 10.0],
        );
    }
}
