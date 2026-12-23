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
    outline: Option<[[f64; 2]; 4]>,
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
            outline: (self.rotation != 0.0)
                .then(|| [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(corner)),
        }
    }
}

impl FramedPicture {
    /// Writes the part of the source that the picture shows, of which the stated
    /// parts are cropped beforehand: left, top, right and bottom.
    pub fn source_rectangle(&self, cropped: [f64; 4]) -> String {
        let remaining = [0, 1].map(|axis| 1.0 - cropped[axis] - cropped[axis + 2]);
        let fields: String = ["l", "t", "r", "b"]
            .into_iter()
            .enumerate()
            .map(|(edge, name)| {
                let part = cropped[edge] + self.edges[edge] * remaining[edge % 2];
                format!(r#" {name}="{}""#, (part * 100_000.0).round() as i64)
            })
            .collect();
        format!("<a:srcRect{fields}/>")
    }

    /// Writes the outline of the picture, whose size is in drawing units.
    pub fn geometry(&self) -> String {
        let Some(outline) = &self.outline else {
            return r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#.into();
        };
        let units = |length: f64| length.round() as i64;
        let point = |[x, y]: [f64; 2]| format!(r#"<a:pt x="{}" y="{}"/>"#, units(x), units(y));
        let lines: String = outline[1..]
            .iter()
            .map(|corner| format!("<a:lnTo>{}</a:lnTo>", point(*corner)))
            .collect();
        format!(
            r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="{}" h="{}"><a:moveTo>{}</a:moveTo>{lines}<a:close/></a:path></a:pathLst></a:custGeom>"#,
            units(self.size[0]),
            units(self.size[1]),
            point(outline[0])
        )
    }
}
