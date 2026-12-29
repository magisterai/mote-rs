//! How the letters of a text follow each other.

/// The rule by which the letters of a text follow each other.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Spacing {
    /// Whether the pairs of letters that the font lists are kerned.
    pub kerned: bool,
    /// Whether the width of each letter is a whole number of eighths of a point,
    /// as PowerPoint sets it. A pair is kerned by its exact distance.
    pub eighths: bool,
    /// What follows each letter beside its width, in thousandths of a point.
    pub added: i32,
}
impl Spacing {
    /// What the letters of a text have between them beside their widths, in points.
    pub(crate) fn within(self, text: &str) -> f64 {
        f64::from(self.added) / 1000.0 * text.chars().count() as f64
    }
}
impl From<bool> for Spacing {
    fn from(kerned: bool) -> Self {
        Self {
            kerned,
            ..Self::default()
        }
    }
}

/// Returns a width in font units as a whole number of eighths of a point.
pub(super) fn eighths(width: u16, units_per_em: u16, size_points: f64) -> i64 {
    let eighths = f64::from(width) * size_points * 8.0 / f64::from(units_per_em);
    // A width halfway between two eighths takes the greater one.
    (eighths + 0.5 + 1e-9).floor() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_width_takes_the_nearest_eighth_and_the_greater_of_two() {
        // The letter A of Arial at 8, 10 and 14 points.
        assert_eq!(eighths(1366, 2048, 8.0), 43);
        assert_eq!(eighths(1366, 2048, 10.0), 53);
        assert_eq!(eighths(1366, 2048, 14.0), 75);
        // The letter a of Aptos at 22 points measures 11.6875 points.
        assert_eq!(eighths(1088, 2048, 22.0), 94);
    }
}
