//! The line at a distance from a contour, along which its border is drawn.

/// Returns the contour at the distance `distance` on the side of `contour` that
/// lies outside the area of all contours by the even-odd rule. A corner stays
/// sharp, and the stroke along the line rounds its outer edge, as Office does.
pub(crate) fn outward(
    contour: &[[f64; 2]],
    contours: &[Vec<[f64; 2]>],
    distance: f64,
) -> Vec<[f64; 2]> {
    let mut points: Vec<[f64; 2]> = Vec::new();
    for point in contour {
        if points.last().is_none_or(|last| apart(*last, *point)) {
            points.push(*point);
        }
    }
    while points.len() > 1 && !apart(points[0], points[points.len() - 1]) {
        points.pop();
    }
    if points.len() < 3 {
        return contour.to_vec();
    }
    // The right side of a direction lies outside a contour that runs
    // anticlockwise on a page whose ordinates run downward.
    let hole = contours
        .iter()
        .filter(|other| other.as_slice() != contour && encloses(other, points[0]))
        .count()
        % 2
        == 1;
    let side = if (area(&points) < 0.0) == hole {
        1.0
    } else {
        -1.0
    };
    let normal = |from: [f64; 2], to: [f64; 2]| {
        let [across, down] = [to[0] - from[0], to[1] - from[1]];
        let length = across.hypot(down);
        [side * down / length, side * -across / length]
    };
    let mut output = Vec::with_capacity(points.len());
    for (index, point) in points.iter().enumerate() {
        let before = points[(index + points.len() - 1) % points.len()];
        let after = points[(index + 1) % points.len()];
        let (first, second) = (normal(before, *point), normal(*point, after));
        // The two lines at the distance meet where the corner is bisected; a very
        // sharp corner is held near its point.
        let cosine = first[0] * second[0] + first[1] * second[1];
        let share = distance / (1.0 + cosine).max(0.1);
        output.push([0, 1].map(|axis| point[axis] + share * (first[axis] + second[axis])));
    }
    output
}

fn apart(first: [f64; 2], second: [f64; 2]) -> bool {
    (first[0] - second[0]).hypot(first[1] - second[1]) > 1e-6
}

/// Twice the area, positive for a contour that runs clockwise on the page.
fn area(points: &[[f64; 2]]) -> f64 {
    let next = points.iter().cycle().skip(1);
    points
        .iter()
        .zip(next)
        .map(|(first, second)| first[0] * second[1] - second[0] * first[1])
        .sum()
}

fn encloses(contour: &[[f64; 2]], [x, y]: [f64; 2]) -> bool {
    let next = contour.iter().cycle().skip(1);
    contour
        .iter()
        .zip(next)
        .filter(|(first, second)| {
            (first[1] > y) != (second[1] > y)
                && x < first[0] + (y - first[1]) / (second[1] - first[1]) * (second[0] - first[0])
        })
        .count()
        % 2
        == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reach(points: &[[f64; 2]]) -> [f64; 4] {
        let edge = |axis: usize, choose: fn(f64, f64) -> f64, start| {
            points.iter().map(|point| point[axis]).fold(start, choose)
        };
        [
            edge(0, f64::min, f64::INFINITY),
            edge(1, f64::min, f64::INFINITY),
            edge(0, f64::max, f64::NEG_INFINITY),
            edge(1, f64::max, f64::NEG_INFINITY),
        ]
        .map(|value| (value * 1000.0).round() / 1000.0)
    }

    #[test]
    fn a_border_lies_outside_whichever_way_the_contour_runs() {
        let mut square = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        for _ in 0..2 {
            let border = outward(&square, std::slice::from_ref(&square), 2.0);
            assert_eq!(reach(&border), [-2.0, -2.0, 12.0, 12.0]);
            assert_eq!(border.len(), 4);
            square.reverse();
        }
    }

    #[test]
    fn the_border_of_a_hole_lies_within_the_hole() {
        let square = |from: f64, to: f64| vec![[from, from], [to, from], [to, to], [from, to]];
        let contours = [square(0.0, 30.0), square(10.0, 20.0)];
        let border = |index: usize| reach(&outward(&contours[index], &contours, 2.0));
        assert_eq!(border(0), [-2.0, -2.0, 32.0, 32.0]);
        assert_eq!(border(1), [12.0, 12.0, 18.0, 18.0]);
    }
}
