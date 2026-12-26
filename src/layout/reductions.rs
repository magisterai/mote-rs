//! The sizes of the texts that are drawn smaller than they state, and the places of
//! superscripts and subscripts.
use super::{LayoutError, TextStyle};
use crate::measurement::{FontScripts, TextMeasurer};

/// Halves of a point that PowerPoint rounds down. It rounds up the other halves
/// below thirty, and all of them have been measured for text of up to a hundred
/// points.
const HALVES_ROUNDED_DOWN: [f64; 7] = [4.5, 6.5, 11.5, 14.5, 15.5, 20.5, 28.5];

/// The steps of a point in which Word measures the letters of a font.
const WORD_UNITS: f64 = 300.0 / 72.0;

/// Reduces the size of a superscript or a subscript, once, and moves its baseline.
pub(super) fn reduce_script(
    style: &mut TextStyle,
    slide: bool,
    measurer: &mut TextMeasurer<'_>,
) -> Result<(), LayoutError> {
    if style.stated_size.is_some() || !style.is_script() {
        return Ok(());
    }
    let stated = style.measurement.size_points;
    let (size, rise) = if slide {
        of_slide(stated, style.superscript)
    } else {
        let font = measurer
            .measure(&style.measurement, "", false)?
            .measurement
            .extents
            .scripts;
        of_document(stated, style.superscript, &font)
    };
    style.measurement.size_points = size;
    style.stated_size = Some(stated);
    style.rise = rise;
    Ok(())
}

/// Reduces the size of a text in small capitals to four fifths, which Word rounds to
/// half a point. PowerPoint does not reduce those of a script any further.
pub(super) fn reduce_capitals(style: &mut TextStyle, slide: bool) {
    let size = style.measurement.size_points;
    style.stated_size.get_or_insert(size);
    style.measurement.size_points = match slide {
        true if style.is_script() => size,
        true => size * 0.8,
        false => half_points(size * 0.8),
    };
}

fn half_points(value: f64) -> f64 {
    (value * 2.0 + 1e-6).round() / 2.0
}

/// PowerPoint draws a script at two thirds of its size. It raises one by three
/// tenths of the size and lowers one by a quarter less a point, in whole points.
fn of_slide(full_size: f64, superscript: bool) -> (f64, f64) {
    let rise = if superscript {
        whole_points(full_size * 0.3)
    } else {
        1.0 - whole_points(full_size * 0.25)
    };
    (full_size * 2.0 / 3.0, rise)
}

fn whole_points(value: f64) -> f64 {
    if HALVES_ROUNDED_DOWN
        .iter()
        .any(|half| (value - half).abs() < 1e-6)
    {
        value.floor()
    } else {
        (value + 1e-6).round()
    }
}

/// Word draws a script at the size and in the place that its font states, but
/// keeps its letters within the reach of the full letters. Both are rounded to
/// half a point.
fn of_document(full_size: f64, superscript: bool, font: &FontScripts) -> (f64, f64) {
    let size = half_points(full_size * font.size);
    let reach = |part: f64, size: f64| (part * (size * WORD_UNITS).round()).round() / WORD_UNITS;
    let rise = if superscript {
        let room =
            reach(font.ascent, full_size) + reach(font.gap, full_size) - reach(font.ascent, size);
        half_points((full_size * font.rise).min(room))
    } else {
        let room = reach(font.descent, full_size) - reach(font.descent, size);
        -half_points((full_size * font.depth).min(room))
    };
    (size, rise)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slide_moves_a_script_in_whole_points() {
        // The sizes, the rises and the drops that PowerPoint gives them.
        for (size, rise, drop) in [
            (8.0, 2.0, 1.0),
            (15.0, 4.0, 3.0),
            (18.0, 5.0, 3.0),
            (24.0, 7.0, 5.0),
            (25.0, 8.0, 5.0),
            (26.0, 8.0, 5.0),
            (40.0, 12.0, 9.0),
            (54.0, 16.0, 13.0),
            (95.0, 28.0, 23.0),
        ] {
            assert_eq!(of_slide(size, true).1, rise, "superscript at {size}");
            assert_eq!(of_slide(size, false).1, -drop, "subscript at {size}");
        }
        assert_eq!(of_slide(24.0, true).0, 16.0);
    }

    #[test]
    fn word_places_a_script_as_its_font_states_and_within_its_reach() {
        let aptos = FontScripts {
            size: 1229.0 / 2048.0,
            rise: 717.0 / 2048.0,
            depth: 154.0 / 2048.0,
            ascent: 1923.0 / 2048.0,
            descent: 577.0 / 2048.0,
            gap: 0.0,
        };
        assert_eq!(of_document(12.0, true, &aptos), (7.0, 4.0));
        assert_eq!(of_document(12.0, false, &aptos), (7.0, -1.0));
        assert_eq!(of_document(36.0, true, &aptos), (21.5, 12.5));
        // Calibri states a rise of 17 points, which would pass the full letters.
        let calibri = FontScripts {
            size: 1331.0 / 2048.0,
            rise: 976.0 / 2048.0,
            depth: 286.0 / 2048.0,
            ascent: 1950.0 / 2048.0,
            descent: 550.0 / 2048.0,
            gap: 0.0,
        };
        assert_eq!(of_document(36.0, true, &calibri), (23.5, 12.0));
        assert_eq!(of_document(36.0, false, &calibri), (23.5, -3.5));
    }
}
