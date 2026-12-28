//! The heights and the baselines of the lines of a slide.
use super::{
    LayoutError, LineBreak, LineOptions, LineSpacing, SLIDE_LINE_HEIGHT, TextStyle,
    decorations::Band, wrapping,
};
use crate::measurement::{MeasurementStyle, TextMeasurer};

/// The part of a line that PowerPoint keeps above the baseline where the spacing is
/// not single.
const SHARE_ABOVE: f64 = 0.75;

pub(super) struct Placement {
    pub height: f64,
    /// The distance of the baseline below the top of the line.
    pub baseline: f64,
    pub band: Band,
}

/// Places a line as PowerPoint does. A single line is six fifths of its largest text
/// high, and so is a highlight whatever the spacing.
pub(super) fn place(
    line: &wrapping::WrappedLine,
    base_style: &TextStyle,
    options: &LineOptions,
    measurer: &mut TextMeasurer<'_>,
) -> Result<Placement, LayoutError> {
    let texts = texts(line, base_style, options);
    let size = line
        .runs
        .iter()
        .map(|run| run.style.measurement.size_points)
        .chain(texts.iter().map(|text| text.size_points))
        .fold(0.0, f64::max);
    let single = SLIDE_LINE_HEIGHT * size;
    let height = match options.spacing {
        LineSpacing::Multiple(multiple) if multiple > 0.0 => single * multiple,
        LineSpacing::Multiple(_) => single,
        // A deck states an exact height in twentieths of a point, of which
        // PowerPoint keeps whole points.
        LineSpacing::Exact(points) => ((points * 20.0).round() / 20.0).round().max(1.0),
        LineSpacing::AtLeast(points) => single.max(points),
    };
    let rise = single * ascent_share(&texts, measurer)?;
    let above = rise.round();
    Ok(Placement {
        height,
        baseline: baseline(rise, single, height),
        band: Band {
            above,
            below: single.round() - above,
        },
    })
}

/// Returns the distance of the baseline below the top of a line, from that of a single
/// line.
///
/// A line lower than a single one loses its space above the text until a quarter of
/// it lies below the baseline. A quarter of a higher one lies there as well, so that
/// the first baseline rises where a spacing is slightly more than single. A font
/// whose descender is deeper than a quarter of a single line keeps the excess.
fn baseline(rise: f64, single: f64, height: f64) -> f64 {
    let lost = single - height;
    let quartered = rise.min(SHARE_ABOVE * single) - SHARE_ABOVE * lost;
    if lost < -1e-6 {
        quartered
    } else {
        quartered.max(rise - lost)
    }
}

/// Returns the texts that give a line its height and its baseline. A script and small
/// capitals count at the size at which they are drawn. A line that ends with a break
/// or with its paragraph also holds the mark of that end, in the font of the marks and
/// at the size that its last text states.
fn texts(
    line: &wrapping::WrappedLine,
    base_style: &TextStyle,
    options: &LineOptions,
) -> Vec<MeasurementStyle> {
    let mut texts: Vec<_> = line
        .runs
        .iter()
        // A bullet of another font leaves the line of a slide as it is.
        .filter(|run| run.formula.is_none() && !run.style.list_marker)
        .map(|run| run.style.measurement.clone())
        .collect();
    if texts.is_empty() || line.line_break != LineBreak::Soft {
        let last = line.runs.iter().rfind(|run| run.formula.is_none());
        let last = last.map_or(base_style, |run| &run.style);
        texts.push(MeasurementStyle {
            font: match &options.mark_font {
                Some(font) if line.line_break != LineBreak::Soft => font.clone(),
                _ => last.measurement.font.clone(),
            },
            size_points: last.full_size(),
            variant: last.measurement.variant,
        });
    }
    texts
}

/// Returns the part of a single line of one text above its baseline.
pub(crate) fn share_above(
    style: &TextStyle,
    measurer: &mut TextMeasurer<'_>,
) -> Result<f64, LayoutError> {
    let mut text = style.measurement.clone();
    text.size_points = style.full_size();
    ascent_share(&[text], measurer)
}

/// Returns the part of a single line above its baseline.
///
/// PowerPoint divides six fifths of the size of each text between the ascender and
/// the descender of its font. The line takes the greatest ascent and the greatest
/// descent, and is then reduced to six fifths of its largest text.
fn ascent_share(
    texts: &[MeasurementStyle],
    measurer: &mut TextMeasurer<'_>,
) -> Result<f64, LayoutError> {
    let (mut ascent, mut descent) = (0.0_f64, 0.0_f64);
    for text in texts {
        let share = measurer
            .measure(text, "", false)?
            .measurement
            .extents
            .ascent_share;
        ascent = ascent.max(text.size_points * share);
        descent = descent.max(text.size_points * (1.0 - share));
    }
    Ok(ascent / (ascent + descent))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spacing_moves_the_baseline_as_powerpoint_moves_it() {
        // The first baselines of text of a hundred points in PowerPoint, by the
        // multiple of the line and the part of the ascender in the font.
        let arial = 1854.0 / 2288.0;
        let courier_new = 1705.0 / 2320.0;
        for (share, multiple, measured) in [
            (arial, 0.5, 45.0),
            (arial, 0.7, 63.0),
            (arial, 0.8, 73.2),
            (arial, 0.9, 85.2),
            (arial, 1.0, 97.2),
            (arial, 1.1, 99.0),
            (arial, 1.5, 135.0),
            (courier_new, 0.7, 61.2),
            (courier_new, 0.9, 79.2),
            (courier_new, 1.0, 88.2),
            (courier_new, 1.2, 106.2),
            (courier_new, 2.0, 178.2),
        ] {
            let placed = baseline(120.0 * share, 120.0, 120.0 * multiple);
            assert!(
                (placed - measured).abs() < 0.1,
                "{multiple} of a line: {placed} is not {measured}"
            );
        }
    }
}
