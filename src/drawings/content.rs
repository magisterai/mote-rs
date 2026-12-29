//! The place of an independent content within the frame of its directive.
use crate::{
    model::Properties,
    properties::{number, object},
};

/// The content is scaled about the centre of the frame, moved, and then turned
/// about its own centre. The frame stays, and cuts off what lies beyond it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ContentPlacement {
    /// The width and the height, as multiples of those of the unplaced content.
    scale: [f64; 2],
    /// The way of the centre, in fractions of the width and height of the frame.
    offset: [f64; 2],
    /// The degrees of the clockwise turn, at the precision of DrawingML.
    pub rotation: f64,
}

/// A picture that DrawingML can hold. A turned content has no counterpart
/// there, so the picture as a whole is turned, and its outline traces the frame.
pub(crate) struct FramedPicture {
    /// The size of the picture before it is turned about the centre of the frame.
    pub size: [f64; 2],
    /// The parts of the source beyond the left, top, right and bottom edges. A
    /// negative part is a gap.
    edges: [f64; 4],
    /// The size of the content.
    extent: [f64; 2],
    /// The corners of the frame.
    outline: [[f64; 2]; 4],
    turned: bool,
}

impl ContentPlacement {
    /// Returns nothing if the content fills its frame as it does by itself.
    pub fn resolve(attributes: &Properties) -> Option<Self> {
        let content = object(attributes, "content")?;
        let percentage = |name: &str| number(content, name).map(|value| value / 100.0);
        let scale = percentage("scale").unwrap_or(1.0);
        let placement = Self {
            scale: ["width", "height"].map(|name| percentage(name).unwrap_or(scale)),
            offset: ["x", "y"].map(|name| percentage(name).unwrap_or(0.0)),
            rotation: super::rotation(content),
        };
        let fills = placement.scale == [1.0; 2]
            && placement.offset == [0.0; 2]
            && placement.rotation == 0.0;
        (!fills && placement.scale.iter().all(|scale| *scale > 0.0)).then_some(placement)
    }

    /// Returns the bounds of the content before it is turned. The unplaced
    /// content has the centre of the frame, and may be larger than the frame.
    pub fn bounds(&self, frame: [f64; 4], unplaced: [f64; 2]) -> [f64; 4] {
        let size = [0, 1].map(|axis| unplaced[axis] * self.scale[axis]);
        let start = [0, 1].map(|axis| {
            frame[axis] + frame[axis + 2] * (0.5 + self.offset[axis]) - size[axis] / 2.0
        });
        [start[0], start[1], size[0], size[1]]
    }

    /// Describes the picture that shows the content in a frame. DrawingML flips
    /// a picture together with its outline, which therefore is flipped beforehand.
    pub fn framed(&self, frame: [f64; 2], unplaced: [f64; 2], flips: [bool; 2]) -> FramedPicture {
        let (sine, cosine) = self.rotation.to_radians().sin_cos();
        let unturned = |[across, down]: [f64; 2]| {
            [across * cosine + down * sine, down * cosine - across * sine]
        };
        let size = super::turned_size(frame, self.rotation);
        let [left, top, width, height] = self.bounds(
            [-frame[0] / 2.0, -frame[1] / 2.0, frame[0], frame[1]],
            unplaced,
        );
        let center = unturned([left + width / 2.0, top + height / 2.0]);
        let mut edges = [0.0; 4];
        for (axis, extent) in [width, height].into_iter().enumerate() {
            let before = (extent - size[axis]) / 2.0 - center[axis];
            let after = (extent - size[axis]) / 2.0 + center[axis];
            let (first, last) = if flips[axis] {
                (after, before)
            } else {
                (before, after)
            };
            edges[axis] = first / extent;
            edges[axis + 2] = last / extent;
        }
        let corner = |[horizontal, vertical]: [f64; 2]| {
            let mut point = unturned([horizontal * frame[0] / 2.0, vertical * frame[1] / 2.0]);
            for axis in [0, 1] {
                if flips[axis] {
                    point[axis] = -point[axis];
                }
                point[axis] += size[axis] / 2.0;
            }
            point
        };
        FramedPicture {
            size,
            edges,
            extent: [width, height],
            outline: [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(corner),
            turned: self.rotation != 0.0,
        }
    }
}

impl FramedPicture {
    /// The parts of the source beyond the edges of the picture, of which the stated
    /// parts are cropped beforehand.
    pub fn edges(&self, cropped: [f64; 4]) -> [f64; 4] {
        std::array::from_fn(|edge| {
            let axis = edge % 2;
            cropped[edge] + self.edges[edge] * (1.0 - cropped[axis] - cropped[axis + 2])
        })
    }

    /// Writes the part of the source that the picture shows, of which the stated
    /// parts are cropped beforehand: left, top, right and bottom.
    pub fn source_rectangle(&self, cropped: [f64; 4]) -> String {
        let remaining = [0, 1].map(|axis| 1.0 - cropped[axis] - cropped[axis + 2]);
        let mut edges = self.edges;
        // Office fits the source to the box about the path that it fills.
        if cropped != [0.0; 4] {
            let visible = self.visible();
            let visible = if visible.is_empty() {
                self.outline.to_vec()
            } else {
                visible
            };
            for axis in [0, 1] {
                let along = || visible.iter().map(|point| point[axis] / self.extent[axis]);
                edges[axis] = self.edges[axis] + along().fold(f64::INFINITY, f64::min);
                edges[axis + 2] = 1.0 - self.edges[axis] - along().fold(0.0, f64::max);
            }
        }
        let fields: String = ["l", "t", "r", "b"]
            .into_iter()
            .enumerate()
            .map(|(edge, name)| {
                let part = cropped[edge] + edges[edge] * remaining[edge % 2];
                format!(r#" {name}="{}""#, (part * 100_000.0).round() as i64)
            })
            .collect();
        format!("<a:srcRect{fields}/>")
    }

    /// Writes the outline of the picture, whose size is in drawing units. The source
    /// goes on where it is cropped, so that the outline of a cropped picture ends the
    /// picture there, and draws the border by a path of its own.
    pub fn geometry(&self, cropped: [f64; 4]) -> String {
        let visible = self.visible();
        let paths = if cropped != [0.0; 4] && visible != self.outline {
            self.path(r#" stroke="0""#, &visible) + &self.path(r#" fill="none""#, &self.outline)
        } else if self.turned {
            self.path("", &self.outline)
        } else {
            return r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#.into();
        };
        format!(
            r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst>{paths}</a:pathLst></a:custGeom>"#
        )
    }

    fn path(&self, attributes: &str, points: &[[f64; 2]]) -> String {
        if points.is_empty() {
            return String::new();
        }
        let units = |length: f64| length.round() as i64;
        let lines: String = points
            .iter()
            .enumerate()
            .map(|(index, [x, y])| {
                let command = if index == 0 { "moveTo" } else { "lnTo" };
                let (x, y) = (units(*x), units(*y));
                format!(r#"<a:{command}><a:pt x="{x}" y="{y}"/></a:{command}>"#)
            })
            .collect();
        let [width, height] = self.size.map(units);
        format!(r#"<a:path w="{width}" h="{height}"{attributes}>{lines}<a:close/></a:path>"#)
    }

    /// Cuts the outline of the frame at the edges of the content.
    fn visible(&self) -> Vec<[f64; 2]> {
        let mut points = self.outline.to_vec();
        for (axis, extent) in self.extent.into_iter().enumerate() {
            let start = -self.edges[axis] * extent;
            for (bound, inward) in [(start, 1.0), (start + extent, -1.0)] {
                let within = |point: &[f64; 2]| (point[axis] - bound) * inward;
                let mut kept = Vec::new();
                for (index, point) in points.iter().enumerate() {
                    let next = &points[(index + 1) % points.len()];
                    let (here, there) = (within(point), within(next));
                    if here >= 0.0 {
                        kept.push(*point);
                    }
                    if here * there < 0.0 {
                        let share = here / (here - there);
                        kept.push(
                            [0, 1].map(|axis| point[axis] + share * (next[axis] - point[axis])),
                        );
                    }
                }
                points = kept;
            }
        }
        points
    }
}
