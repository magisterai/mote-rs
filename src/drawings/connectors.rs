//! The course of a line: the preset of DrawingML that it takes, with its frame and
//! adjustments, from which native output draws it too.
use super::presets;
use crate::{
    model::Properties,
    properties::{number, object, text},
};

/// How far a line leads away from a shape before it turns back, as PowerPoint
/// sets it.
const CLEARANCE: i64 = 228600;
/// An adjustment is a share of the frame, which for this reason has an extent
/// even where the ends of the line lie side by side.
const LEAST_EXTENT: i64 = 127;
const STRAIGHT: &str = "line";

pub(crate) struct Connector {
    preset: String,
    adjustments: Vec<(&'static str, i64)>,
    /// The corner and the size of the frame before it is turned, in drawing units.
    corner: [i64; 2],
    size: [i64; 2],
    flips: [bool; 2],
    /// Whether the line begins upward or downward, for which its frame is turned
    /// by a quarter.
    upright: bool,
}

/// The presets of a route that turns, without the number of its pieces.
fn family(attributes: &Properties) -> Option<&'static str> {
    match text(attributes, "route").as_str() {
        "elbow" => Some("bentConnector"),
        "curved" => Some("curvedConnector"),
        _ => None,
    }
}

/// Whether a line turns on its way, for which the shapes at its ends state in what
/// direction it leaves them.
pub(crate) fn is_routed(attributes: &Properties) -> bool {
    family(attributes).is_some()
}

impl Connector {
    pub fn of(attributes: &Properties) -> Self {
        let [start, end] = ends(attributes);
        let way = [end[0] - start[0], end[1] - start[1]];
        let Some(family) = family(attributes) else {
            return Self {
                preset: STRAIGHT.into(),
                adjustments: Vec::new(),
                corner: [0, 1].map(|axis| start[axis].min(end[axis])),
                size: way.map(i64::abs),
                flips: way.map(|length| length < 0),
                upright: false,
            };
        };
        let facings = facings(attributes, way);
        let upright = facings[0] % 2 == 1;
        let turns = turns(
            seen_from(facings[0], way),
            (facings[1] - facings[0]).rem_euclid(4),
        );
        // The frame has the direction in which the line begins as its horizontal,
        // which the frame of a line that begins downward turns by a quarter.
        let along = if upright { [way[1], -way[0]] } else { way };
        let reversed = facings[0] >= 2;
        let mut size = along.map(i64::abs);
        for axis in [0, 1] {
            if turns.len() > axis {
                size[axis] = size[axis].max(LEAST_EXTENT);
            }
        }
        let flips = [0, 1].map(|axis| {
            if along[axis] == 0 {
                reversed
            } else {
                along[axis] < 0
            }
        });
        let adjustments = ["adj1", "adj2", "adj3"]
            .into_iter()
            .zip(&turns)
            .enumerate()
            .map(|(index, (name, turn))| {
                let axis = index % 2;
                let sign = if flips[axis] == reversed { 1.0 } else { -1.0 };
                let share = *turn * sign * 100_000.0 / size[axis] as f64;
                (name, share.round() as i64)
            })
            .collect();
        let middle = [0, 1].map(|axis| start[axis] + end[axis]);
        Self {
            preset: format!("{family}{}", turns.len() + 2),
            adjustments,
            corner: [0, 1].map(|axis| (middle[axis] - size[axis]).div_euclid(2)),
            size,
            flips,
            upright,
        }
    }

    /// The left, top, right and bottom edges of the frame before it is turned.
    pub fn frame(&self) -> [i64; 4] {
        let ([left, top], [width, height]) = (self.corner, self.size);
        [left, top, left + width, top + height]
    }

    /// The edges of the smallest rectangle about the line, which a route may lead
    /// beyond its ends.
    pub fn reach(&self) -> [i64; 4] {
        if self.preset == STRAIGHT {
            return self.frame();
        }
        let points = self.points();
        let along = |axis: usize| points.iter().map(move |point| point[axis] * 12700.0);
        let least = |axis| along(axis).fold(f64::INFINITY, f64::min).round() as i64;
        let most = |axis| along(axis).fold(f64::NEG_INFINITY, f64::max).round() as i64;
        [least(0), least(1), most(0), most(1)]
    }

    pub fn markup(&self) -> String {
        let flag = |name: &str, holds: bool| {
            if holds {
                format!(" {name}=\"1\"")
            } else {
                String::new()
            }
        };
        let rotation = if self.upright { " rot=\"5400000\"" } else { "" };
        let ([left, top], [width, height]) = (self.corner, self.size);
        format!(
            "<a:xfrm{rotation}{}{}><a:off x=\"{left}\" y=\"{top}\"/><a:ext cx=\"{width}\" cy=\"{height}\"/></a:xfrm>{}",
            flag("flipH", self.flips[0]),
            flag("flipV", self.flips[1]),
            super::drawingml::preset_geometry(&self.preset, &self.adjustments)
        )
    }

    /// The points of the line from its start to its end, in points of the page.
    pub fn points(&self) -> Vec<[f64; 2]> {
        if self.preset == STRAIGHT {
            let [left, top, right, bottom] = self.frame().map(|length| length as f64 / 12700.0);
            let ends = [[left, right], [top, bottom]];
            return [false, true]
                .map(|is_end| {
                    [0, 1].map(|axis| ends[axis][usize::from(is_end != self.flips[axis])])
                })
                .to_vec();
        }
        let [width, height] = self.size.map(|length| length as f64 / 12700.0);
        let corner = self.corner.map(|length| length as f64 / 12700.0);
        let geometry = presets::of_preset(&self.preset, width, height, &self.adjustments);
        let mut points: Vec<[f64; 2]> = Vec::new();
        for point in geometry
            .paths
            .into_iter()
            .flat_map(|path| path.contours)
            .flat_map(|contour| contour.points)
        {
            let mut from_centre = [point[0] - width / 2.0, point[1] - height / 2.0];
            for axis in [0, 1] {
                if self.flips[axis] {
                    from_centre[axis] = -from_centre[axis];
                }
            }
            if self.upright {
                from_centre = [-from_centre[1], from_centre[0]];
            }
            let point = [
                corner[0] + width / 2.0 + from_centre[0],
                corner[1] + height / 2.0 + from_centre[1],
            ];
            let repeats = points.last().is_some_and(|last| {
                (last[0] - point[0]).abs() < 0.001 && (last[1] - point[1]).abs() < 0.001
            });
            if !repeats {
                points.push(point);
            }
        }
        points
    }
}

/// The start and the end of a line, in drawing units.
fn ends(attributes: &Properties) -> [[i64; 2]; 2] {
    ["from", "to"].map(|name| {
        let fields = object(attributes, name);
        ["x", "y"].map(|field| {
            super::length_in_drawing_units(fields.and_then(|fields| fields.get(field))).unwrap_or(0)
        })
    })
}

/// The directions in which the start and the end face away from what they join, in
/// quarters of a turn clockwise from the right. An end that joins no shape faces
/// the other end.
fn facings(attributes: &Properties, way: [i64; 2]) -> [i64; 2] {
    let stated = ["from", "to"].map(|name| {
        let end = object(attributes, name).filter(|end| end.contains_key("shape"))?;
        Some(((number(end, "facing")? / 90.0).round() as i64).rem_euclid(4))
    });
    // The free end faces back where the other one faces it, and else beside it.
    let beside = |facing: i64, way: [i64; 2]| {
        if seen_from(facing, way)[0] > 0 {
            (facing + 2) % 4
        } else {
            facing
        }
    };
    match stated {
        [Some(start), Some(end)] => [start, end],
        [Some(start), None] => [start, beside(start, way)],
        [None, Some(end)] => [beside(end, way.map(|length| -length)), end],
        [None, None] => {
            let start = match (way[0].abs() >= way[1].abs(), way) {
                (true, [across, _]) => i64::from(across < 0) * 2,
                (false, [_, down]) => 1 + i64::from(down < 0) * 2,
            };
            [start, (start + 2) % 4]
        }
    }
}

/// Turns a way so that the stated direction leads to the right.
fn seen_from(facing: i64, [across, down]: [i64; 2]) -> [i64; 2] {
    match facing {
        0 => [across, down],
        1 => [down, -across],
        2 => [-across, -down],
        _ => [-down, across],
    }
}

/// The places at which a line turns that begins to the right: across, down and
/// across again. `facing` is the direction in which its end faces, seen likewise.
fn turns([across, down]: [i64; 2], facing: i64) -> Vec<f64> {
    let half = |length: i64| length as f64 / 2.0;
    let clearance = CLEARANCE as f64;
    let ahead = across > 0;
    // The end faces up or down: the line comes to it from that side.
    let side = if facing == 1 { 1 } else { -1 };
    let comes_from_side = down * side < 0;
    match facing {
        0 => vec![across.max(0) as f64 + clearance],
        2 if ahead => vec![half(across)],
        2 => vec![clearance, half(down), across as f64 - clearance],
        _ if ahead && comes_from_side => Vec::new(),
        _ => vec![
            if ahead { half(across) } else { clearance },
            if comes_from_side {
                half(down)
            } else {
                (down.max(0) * i64::from(side > 0) + down.min(0) * i64::from(side < 0)) as f64
                    + clearance * side as f64
            },
        ],
    }
}
