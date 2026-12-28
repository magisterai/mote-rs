//! The shadow of a shape. Office blurs the painted shape by a Gaussian whose
//! deviation is a third of the stated blur. The painters fill areas of one
//! opacity; the shadow is therefore a pile of outlines, each of which passes
//! through the points at which the blur has reached the opacity laid down so far.
use crate::layout::{PaintedPath, PathPaint, PathStroke};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) struct Shadow {
    pub paint: PathPaint,
    /// The way from the shape to its shadow.
    pub offset: [f64; 2],
    pub blur: f64,
}

impl Shadow {
    /// Returns the shadow of an area with a border of the stated stroke, or of
    /// the border alone where the shape has no fill.
    pub fn paths(
        &self,
        contours: &[(Vec<[f64; 2]>, bool)],
        filled: bool,
        border: Option<&PathStroke>,
    ) -> Vec<PaintedPath> {
        let moved: Vec<(Vec<[f64; 2]>, bool)> = contours
            .iter()
            .map(|(points, closed)| {
                let points = points
                    .iter()
                    .map(|point| [0, 1].map(|axis| point[axis] + self.offset[axis]));
                (distinct(points), *closed)
            })
            .collect();
        let areas: Vec<Vec<[f64; 2]>> = moved.iter().map(|(points, _)| points.clone()).collect();
        let outward: Vec<f64> = (0..areas.len())
            .map(|index| outward(&areas, index))
            .collect();
        let border_width = border.map_or(0.0, |stroke| stroke.width);
        self.layers()
            .into_iter()
            .flat_map(|Layer { share, alpha }| {
                let paint = PathPaint {
                    alpha,
                    ..self.paint.clone()
                };
                if filled {
                    let mut contours = areas.iter().zip(&outward).filter_map(|(points, sign)| {
                        self.contour(points, *sign, share, border_width / 2.0)
                    });
                    let points = contours.next();
                    let further = contours.collect();
                    return points
                        .map(|points| PaintedPath {
                            points,
                            further,
                            closed: true,
                            fill: Some(paint),
                            stroke: None,
                        })
                        .into_iter()
                        .collect::<Vec<_>>();
                }
                let width = self.line_width(border_width, share);
                let Some(border) = border.filter(|_| width > 0.0) else {
                    return Vec::new();
                };
                moved
                    .iter()
                    .map(|(points, closed)| PaintedPath {
                        points: points.clone(),
                        further: Vec::new(),
                        closed: *closed,
                        fill: None,
                        stroke: Some(PathStroke {
                            paint: paint.clone(),
                            width,
                            ..border.clone()
                        }),
                    })
                    .collect()
            })
            .collect()
    }

    /// Returns the width at which a blurred line has the stated share of its
    /// opacity, or zero for a share that a line so thin has nowhere.
    fn line_width(&self, width: f64, share: f64) -> f64 {
        if self.blur == 0.0 {
            return width;
        }
        let half = width / 2.0 / self.deviation();
        let blurred_line = |distance: f64| {
            blurred(distance - half, 0.0, true) - blurred(distance + half, 0.0, true)
        };
        let (mut near, mut far) = (0.0, half + 6.0);
        if blurred_line(near) <= share {
            return 0.0;
        }
        for _ in 0..24 {
            let middle = (near + far) / 2.0;
            if blurred_line(middle) > share {
                near = middle;
            } else {
                far = middle;
            }
        }
        (near + far) * self.deviation()
    }

    fn deviation(&self) -> f64 {
        self.blur / 3.0
    }

    /// Returns the layers from the outermost to the innermost.
    fn layers(&self) -> Vec<Layer> {
        if self.blur == 0.0 {
            return vec![Layer {
                share: 0.5,
                alpha: self.paint.alpha,
            }];
        }
        let count = (self.blur * 3.0).ceil().clamp(8.0, 40.0) as usize;
        let opacity = f64::from(self.paint.alpha) / 255.0;
        let mut reached = 0.0;
        (1..=count)
            .map(|layer| {
                let wanted = opacity * layer as f64 / count as f64;
                let alpha = ((wanted - reached) / (1.0 - reached) * 255.0).round();
                let alpha = alpha.clamp(1.0, 255.0);
                reached += (1.0 - reached) * alpha / 255.0;
                Layer {
                    share: (layer as f64 - 0.5) / count as f64,
                    alpha: alpha as u8,
                }
            })
            .collect()
    }

    /// Returns the points about a contour at which the blur has the stated share
    /// of its opacity. The left side of the contour lies outside the area if the
    /// sign is positive. Nothing remains of a contour that is too narrow.
    fn contour(
        &self,
        points: &[[f64; 2]],
        sign: f64,
        share: f64,
        border: f64,
    ) -> Option<Vec<[f64; 2]>> {
        if points.len() < 3 {
            return None;
        }
        let count = points.len();
        let edge = self.deviation() * reach(share, 0.0, true) + border;
        let mut moved = Vec::with_capacity(count);
        for (index, point) in points.iter().enumerate() {
            let before = Edge::between(points[(index + count - 1) % count], *point);
            let after = Edge::between(*point, points[(index + 1) % count]);
            let cosine =
                before.direction[0] * after.direction[0] + before.direction[1] * after.direction[1];
            let turn = cosine.clamp(-1.0, 1.0).acos();
            // The edges meet on the bisector of their normals.
            let at = |distance: f64, along: f64| {
                [0, 1].map(|axis| {
                    let normals = before.normal(axis) + after.normal(axis);
                    let normals = normals / (1.0 + cosine).max(0.1);
                    point[axis] + normals * distance * sign + along * after.direction[axis]
                })
            };
            if turn < 0.2 || self.blur == 0.0 {
                moved.push(at(edge, 0.0));
                continue;
            }
            // The corner alters the blur of its edges as far as a few deviations.
            let crossed =
                before.direction[0] * after.direction[1] - before.direction[1] * after.direction[0];
            let corner = self.deviation() * reach(share, turn, crossed * sign > 0.0) + border;
            let beside = |edge_beside: &Edge, way: f64| {
                let along = way * (2.5 * self.deviation()).min(edge_beside.length / 2.0);
                [0, 1].map(|axis| {
                    point[axis]
                        + edge_beside.normal(axis) * edge * sign
                        + along * edge_beside.direction[axis]
                })
            };
            moved.extend([beside(&before, -1.0), at(corner, 0.0), beside(&after, 1.0)]);
        }
        (area(&moved) * area(points) > 0.0).then_some(moved)
    }
}

struct Layer {
    /// The share of the opacity of the shadow that lies within the layer.
    share: f64,
    /// The opacity of the layer itself, from 0 to 255.
    alpha: u8,
}

struct Edge {
    direction: [f64; 2],
    length: f64,
}

impl Edge {
    fn between(from: [f64; 2], to: [f64; 2]) -> Self {
        let [across, down] = [to[0] - from[0], to[1] - from[1]];
        let length = across.hypot(down);
        Self {
            direction: [across / length, down / length],
            length,
        }
    }

    /// The direction to the left of the edge.
    fn normal(&self, axis: usize) -> f64 {
        [self.direction[1], -self.direction[0]][axis]
    }
}

/// Returns how far beyond both edges of a corner, in deviations, a Gaussian blur
/// of the corner has the stated share of its opacity. The edges turn by `turn`,
/// which is zero for a straight edge.
fn reach(share: f64, turn: f64, convex: bool) -> f64 {
    let (mut near, mut far) = (-6.0, 6.0);
    for _ in 0..24 {
        let middle = (near + far) / 2.0;
        if blurred(middle, turn, convex) > share {
            near = middle;
        } else {
            far = middle;
        }
    }
    (near + far) / 2.0
}

/// Returns the share of a blurred corner at a distance beyond both of its edges,
/// by the formula of Craig for the normal distribution of one and two variables.
fn blurred(distance: f64, turn: f64, convex: bool) -> f64 {
    const STEPS: usize = 12;
    let integral = |end: f64| {
        let density = |angle: f64| (-(distance / angle.cos()).powi(2) / 2.0).exp();
        let step = end / STEPS as f64;
        (0..STEPS)
            .map(|index| density((index as f64 + 0.5) * step) * step)
            .sum::<f64>()
            / PI
    };
    // The share beyond one edge, and that between it and the bisector.
    let tail = integral(FRAC_PI_2);
    let wedge = integral(turn / 2.0);
    let one = if distance < 0.0 { 1.0 - tail } else { tail };
    let both = one - wedge;
    if convex { both } else { 2.0 * one - both }
}

/// Returns the points of a contour without those that repeat the one before.
fn distinct(points: impl Iterator<Item = [f64; 2]>) -> Vec<[f64; 2]> {
    let apart = |first: [f64; 2], second: [f64; 2]| {
        (first[0] - second[0]).hypot(first[1] - second[1]) > 1e-6
    };
    let mut kept: Vec<[f64; 2]> = Vec::new();
    for point in points {
        if kept.last().is_none_or(|last| apart(*last, point)) {
            kept.push(point);
        }
    }
    while kept.len() > 1 && !apart(kept[0], kept[kept.len() - 1]) {
        kept.pop();
    }
    kept
}

/// Returns twice the area of a contour, positive where it runs clockwise.
fn area(points: &[[f64; 2]]) -> f64 {
    (0..points.len())
        .map(|index| {
            let (point, next) = (points[index], points[(index + 1) % points.len()]);
            point[0] * next[1] - next[0] * point[1]
        })
        .sum()
}

fn encloses(points: &[[f64; 2]], [x, y]: [f64; 2]) -> bool {
    let crossings = (0..points.len())
        .filter(|index| {
            let (point, next) = (points[*index], points[(index + 1) % points.len()]);
            (point[1] > y) != (next[1] > y)
                && x < point[0] + (next[0] - point[0]) * (y - point[1]) / (next[1] - point[1])
        })
        .count();
    crossings % 2 == 1
}

/// Returns the sign by which the left side of a contour lies outside the area:
/// a contour that is enclosed by another bounds a hole.
fn outward(contours: &[Vec<[f64; 2]>], index: usize) -> f64 {
    let first = contours[index].first().copied().unwrap_or_default();
    let holders = contours
        .iter()
        .enumerate()
        .filter(|(other, points)| *other != index && encloses(points, first))
        .count();
    let runs = if area(&contours[index]) < 0.0 {
        -1.0
    } else {
        1.0
    };
    if holders % 2 == 1 { -runs } else { runs }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_straight_edge_is_blurred_by_the_normal_distribution() {
        for (distance, share) in [
            (0.0, 0.5),
            (1.0, 0.158655),
            (-1.0, 0.841345),
            (2.0, 0.02275),
        ] {
            assert!((blurred(distance, 0.0, true) - share).abs() < 1e-4);
            assert!((reach(share, 0.0, true) - distance).abs() < 1e-3);
        }
    }

    #[test]
    fn a_blurred_line_is_the_fainter_the_thinner_it_is() {
        let shadow = Shadow {
            paint: PathPaint {
                color: "000000".into(),
                alpha: 255,
                gradient: None,
            },
            offset: [0.0; 2],
            blur: 3.0,
        };
        // A line of two deviations has at most the share within one of them.
        assert_eq!(shadow.line_width(2.0, 0.69), 0.0);
        assert!(shadow.line_width(2.0, 0.67) > 0.0);
        // A wide line is blurred at its edges alone.
        assert!((shadow.line_width(40.0, 0.5) - 40.0).abs() < 1e-3);
    }

    #[test]
    fn a_right_angle_is_blurred_in_both_directions() {
        // The blur of a quadrant is the product of the blurs of its two edges.
        for distance in [-1.0_f64, 0.0, 0.7] {
            let edge = blurred(distance, 0.0, true);
            let convex = edge * edge;
            let concave = 2.0 * edge - convex;
            assert!((blurred(distance, FRAC_PI_2, true) - convex).abs() < 1e-3);
            assert!((blurred(distance, FRAC_PI_2, false) - concave).abs() < 1e-3);
        }
    }
}
