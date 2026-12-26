//! The straight pieces that stand for a curve.
use std::f64::consts::PI;

/// The distance in points by which a piece may leave its curve, which does not
/// show on a page that is enlarged several times.
const TOLERANCE: f64 = 0.02;

/// Returns the number of pieces of an arc of the given radius that turns by
/// `turn` radians. A small arc has no fewer than sixty-four to the circle.
pub(crate) fn of_arc(radius: f64, turn: f64) -> usize {
    let piece = 2.0 * (1.0 - TOLERANCE / radius.max(TOLERANCE)).acos();
    let piece = piece.min(PI / 32.0);
    (turn.abs() / piece).ceil().max(2.0) as usize
}

/// Returns the number of pieces of a cubic Bézier curve, by the greatest second
/// difference of its points.
pub(crate) fn of_cubic([start, first, second, end]: [[f64; 2]; 4]) -> usize {
    let bend = |before: [f64; 2], point: [f64; 2], after: [f64; 2]| {
        let [across, down] = [0, 1].map(|axis| before[axis] - 2.0 * point[axis] + after[axis]);
        across.hypot(down)
    };
    let bend = bend(start, first, second).max(bend(first, second, end));
    (0.75 * bend / TOLERANCE).sqrt().ceil().max(24.0) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_leaves_a_large_circle_by_no_more_than_the_tolerance() {
        for radius in [5.0, 50.0, 500.0_f64] {
            let pieces = of_arc(radius, 2.0 * PI);
            let distance = radius * (1.0 - (PI / pieces as f64).cos());
            assert!(distance <= TOLERANCE, "{radius}: {distance}");
            assert!((64..=400).contains(&pieces), "{radius}: {pieces}");
        }
    }

    #[test]
    fn a_large_curve_has_more_pieces_than_a_small_one() {
        let curve = |size: f64| of_cubic([[0.0, 0.0], [0.0, size], [size, size], [size, 0.0]]);
        assert_eq!(curve(10.0), 24);
        assert!(curve(400.0) > 100);
    }
}
