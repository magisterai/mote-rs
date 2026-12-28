//! Signs that the font of a text lacks, which Office takes from another font.
use super::{TextRun, styles};
use crate::measurement::{FontVariant, MeasurementStyle, TextMeasurer};

/// The fonts from which Word takes signs, in the order in which it asks them.
const WORD: [&str; 3] = ["Cambria Math", "Arial", "Segoe UI Symbol"];
/// The same for a slide, whose line the height of Cambria Math must not raise.
const SLIDE: [&str; 3] = ["Arial", "Segoe UI Symbol", "Cambria Math"];

/// Parts the runs about the signs that their fonts lack, and gives these a font that
/// has them. A sign that no font has stays as it is.
pub(super) fn supply(
    runs: &[TextRun],
    slide: bool,
    measurer: &mut TextMeasurer<'_>,
) -> Vec<TextRun> {
    let fonts = if slide { SLIDE } else { WORD };
    let mut output = Vec::new();
    for run in runs {
        let is_text = run.picture.is_none() && run.formula.is_none();
        let missing = if is_text {
            lacking(&run.style.measurement, &run.text, measurer)
        } else {
            Vec::new()
        };
        if missing.is_empty() {
            output.push(run.clone());
            continue;
        }
        let mut part = String::new();
        let mut font = None;
        for letter in run.text.chars() {
            let own = missing
                .contains(&letter)
                .then(|| font_of(letter, fonts, &run.style.measurement, measurer))
                .flatten();
            if own != font && !part.is_empty() {
                output.push(set_in(run, &part, font));
                part.clear();
            }
            font = own;
            part.push(letter);
        }
        output.push(set_in(run, &part, font));
    }
    output
}

fn set_in(run: &TextRun, text: &str, font: Option<&str>) -> TextRun {
    let mut run = run.with_text(text);
    if let Some(font) = font {
        run.style.measurement.font = font.into();
        let (bold, _) = styles::emphasis(run.style.measurement.variant);
        run.style.measurement.variant = FontVariant::from_emphasis(bold, false);
        // Of these fonts, only that of the last signs raises the line.
        if let Some((height, descent)) = styles::builtin_word_line_metrics(font)
            && run.style.word_line_height.is_none_or(|own| own < height)
            && run.style.word_line_descent.is_some()
        {
            run.style.word_line_height = Some(height);
            run.style.word_line_descent = Some(descent);
        }
    }
    run
}

fn lacking(style: &MeasurementStyle, text: &str, measurer: &mut TextMeasurer<'_>) -> Vec<char> {
    if text.is_ascii() {
        return Vec::new();
    }
    measurer
        .measure(style, text, false)
        .map(|measured| measured.measurement.missing_codepoints)
        .unwrap_or_default()
}

fn font_of(
    letter: char,
    fonts: [&'static str; 3],
    style: &MeasurementStyle,
    measurer: &mut TextMeasurer<'_>,
) -> Option<&'static str> {
    fonts.into_iter().find(|font| {
        let style = MeasurementStyle {
            font: (*font).into(),
            variant: FontVariant::Regular,
            ..style.clone()
        };
        measurer
            .measure(&style, letter.encode_utf8(&mut [0; 4]), false)
            .is_ok_and(|measured| {
                measured.font.bytes.is_some() && measured.measurement.missing_codepoints.is_empty()
            })
    })
}
