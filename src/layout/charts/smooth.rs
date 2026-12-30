//! The curves that pass through the points of a line, as Office draws them.
use crate::drawings::curves;

type Point = [f64; 2];

/// The curve through some points, as a line of many. The course at a point is that of the way
/// from the point before it to the one after it, a sixth of which leads to the control point,
/// though never more than half of the way to the next point.
pub(super) fn through(points: &[Point]) -> Vec<Point> {
    let Some((&first, _)) = points.split_first() else {
        return Vec::new();
    };
    let distance = |from: Point, to: Point| (to[0] - from[0]).hypot(to[1] - from[1]);
    let last = points.len() - 1;
    let mut curve = vec![first];
    for index in 0..last {
        let [before, start, end, after] = [
            points[index.saturating_sub(1)],
            points[index],
            points[index + 1],
            points[(index + 2).min(last)],
        ];
        let half = distance(start, end) / 2.0;
        let control = |from: Point, to: Point, at: Point, sign: f64| {
            let length = distance(from, to);
            let share = if length > 0.0 {
                (1.0_f64 / 6.0).min(half / length)
            } else {
                0.0
            };
            [0, 1].map(|axis| at[axis] + sign * share * (to[axis] - from[axis]))
        };
        let controls = [
            start,
            control(before, end, start, 1.0),
            control(start, after, end, -1.0),
            end,
        ];
        let segments = curves::of_cubic(controls);
        for step in 1..=segments {
            let along = step as f64 / segments as f64;
            let back = 1.0 - along;
            let weights = [
                back.powi(3),
                3.0 * back.powi(2) * along,
                3.0 * back * along.powi(2),
                along.powi(3),
            ];
            curve.push([0, 1].map(|axis| {
                let parts = weights.iter().zip(controls);
                parts.map(|(weight, point)| weight * point[axis]).sum()
            }));
        }
    }
    curve
}

#[cfg(test)]
mod tests {
    use super::through;

    #[test]
    fn a_curve_passes_through_its_points_and_swings_between_equal_ones() {
        let points = [[0.0, 0.0], [10.0, 60.0], [20.0, 60.0], [30.0, 0.0]];
        let curve = through(&points);
        assert!(points.iter().all(|point| {
            let mut near = curve.iter();
            near.any(|other| (other[0] - point[0]).hypot(other[1] - point[1]) < 1e-9)
        }));
        let highest = curve.iter().map(|point| point[1]).fold(0.0, f64::max);
        assert!((60.5..67.5).contains(&highest), "{highest}");
        assert_eq!(through(&points[..2]).last(), Some(&[10.0, 60.0]));
    }
}
