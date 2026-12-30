use super::{
    Capitalization, LayoutError, LineOptions, LineSpacing, TextFragment, TextLine, TextRun,
    decorations::{Band, Ruled},
    placement, reductions, slide_lines, wrapping,
};
use crate::measurement::{Spacing, TextMeasurer};

/// Plan relative line geometry without selecting pages or painting glyphs.
pub fn plan_text(
    runs: &[TextRun],
    options: &LineOptions,
    measurer: &mut TextMeasurer<'_>,
) -> Result<Vec<TextLine>, LayoutError> {
    if !options.width.is_finite() || !options.first_indent.is_finite() {
        return Err(LayoutError::InvalidGeometry(
            "line frames and spacing must be finite",
        ));
    }
    let spacing_value = match options.spacing {
        LineSpacing::Multiple(value) | LineSpacing::Exact(value) | LineSpacing::AtLeast(value) => {
            value
        }
    };
    if !spacing_value.is_finite() || spacing_value < 0.0 {
        return Err(LayoutError::InvalidGeometry(
            "line spacing must be finite and non-negative",
        ));
    }
    if runs.iter().any(|run| {
        run.fixed_advance
            .is_some_and(|advance| !advance.is_finite() || advance < 0.0)
    }) {
        return Err(LayoutError::InvalidGeometry(
            "fixed text advance must be finite and non-negative",
        ));
    }
    for style in std::iter::once(&options.base_style).chain(runs.iter().map(|run| &run.style)) {
        measurer.measure(&style.measurement, "", options.layout_kerning)?;
        if style
            .word_line_height
            .is_some_and(|height| !height.is_finite())
        {
            return Err(LayoutError::InvalidGeometry(
                "font line height must be finite",
            ));
        }
    }
    if options
        .base_line_height
        .is_some_and(|height| !height.is_finite())
    {
        return Err(LayoutError::InvalidGeometry(
            "base line height must be finite",
        ));
    }
    let mut base_style = options.base_style.clone();
    if base_style.measurement.size_points <= 0.0 {
        base_style.measurement.size_points = 11.0;
    }
    let slide = options.whole_point_baseline && !options.word_exact_baseline;
    let mut runs = runs.to_vec();
    for run in &mut runs {
        if run.style.measurement.size_points <= 0.0 {
            run.style.measurement.size_points = 11.0;
        }
        typeset(run, measurer, options.word_exact_baseline);
        reductions::reduce_script(&mut run.style, slide, measurer)?;
        if run.style.capitalization == Capitalization::Upper && run.formula.is_none() {
            run.text = crate::casing::convert(&run.text, true);
        }
    }
    let runs = super::signs::supply(&small_caps(&runs, slide), slide, measurer);
    let wrapped = wrapping::wrap(&runs, options, measurer)?;
    let mut lines = Vec::new();
    for (index, wrapped) in wrapped.into_iter().enumerate() {
        let origin = if index == 0 {
            options.first_indent
        } else {
            0.0
        };
        let width = (options.width - origin).max(1.0);
        let frame = placement::LineFrame {
            width,
            origin,
            alignment: options.alignment,
            line_break: wrapped.line_break,
            kerning: options.layout_kerning,
            narrowed: options.word_exact_baseline,
            tab_stops: options.tab_stops.as_deref(),
            tab_origin: options.tab_origin,
            tab_interval: options.tab_interval,
        };
        let (x, width, placed) = placement::place(&wrapped.runs, &frame, measurer)?;
        let mut ordinary_size = base_style.measurement.size_points;
        let natural_height = options.spacing.height(&base_style);
        let mut height = options
            .base_line_height
            .filter(|height| *height > 0.0)
            .unwrap_or(natural_height);
        if !matches!(options.spacing, LineSpacing::Exact(_)) {
            height = height.max(natural_height);
        }
        // Word measures a line by the text that it holds, and by the style of the
        // paragraph only if it holds none.
        let is_marker = |run: &TextRun| options.word_exact_baseline && run.style.list_marker;
        let mut content = wrapped.runs.iter().filter(|run| !is_marker(run));
        let holds_base =
            !options.word_exact_baseline || content.clone().all(|run| run.formula.is_some());
        let (mut ascent, mut descent) = if holds_base {
            (base_style.word_ascent(), base_style.word_descent())
        } else {
            height = 0.0;
            (0.0, 0.0)
        };
        // A space beside words has no part in the height of a line in Word.
        let holds_words = options.word_exact_baseline && !content.all(is_space);
        // The marker of an item in Word raises its line, by which nothing else changes.
        let markers = wrapped.runs.iter().filter(|run| is_marker(run));
        let marker_ascent = markers
            .map(|run| run.style.word_ascent())
            .fold(0.0, f64::max);
        for run in &wrapped.runs {
            if run.picture.is_some() || holds_words && is_space(run) || is_marker(run) {
                continue;
            }
            ordinary_size = ordinary_size.max(run.style.full_size());
            // A shadow is a part of the letters for Word.
            let [above, below] = match &run.style.shadow {
                Some(shadow) if options.word_exact_baseline => shadow.reach(),
                _ => [0.0; 2],
            };
            ascent = ascent.max(run.style.word_ascent() + above);
            descent = descent.max(run.style.word_descent() + below);
            if !matches!(options.spacing, LineSpacing::Exact(_)) {
                height = height.max(options.spacing.height(&run.style));
            }
        }
        let picture_height = wrapped
            .runs
            .iter()
            .filter_map(|run| run.picture.as_ref())
            .map(|picture| picture.height)
            .reduce(f64::max);
        // The highest ascender and the lowest descender may be those of two fonts.
        if let (Some(picture), LineSpacing::Multiple(multiple)) = (picture_height, options.spacing)
        {
            // The spacing beyond a single line is that of the text alone, or of the
            // mark of the paragraph beside a picture alone.
            let multiple = multiple.max(f64::EPSILON);
            let beyond = (multiple - 1.0).max(0.0) / multiple;
            if ascent > 0.0 {
                let text = height.max((ascent + descent) * multiple);
                ascent = ascent.max(picture);
                height = ascent + descent + text * beyond;
            } else {
                ascent = picture;
                height = picture + natural_height * beyond;
                // A picture lower than the mark stands in a line of text.
                if height < natural_height {
                    ascent = picture.max(base_style.word_ascent());
                    descent = base_style.word_descent();
                    height = natural_height;
                }
            }
        } else if options.word_exact_baseline {
            ascent = ascent.max(picture_height.unwrap_or(0.0));
            if matches!(options.spacing, LineSpacing::AtLeast(_)) {
                ascent = ascent.max(marker_ascent);
            }
            height = match options.spacing {
                LineSpacing::Multiple(multiple) => height.max((ascent + descent) * multiple),
                LineSpacing::AtLeast(least) => height.max(least).max(ascent + descent),
                LineSpacing::Exact(points) => points,
            };
        }
        if height <= 0.0 {
            height = base_style.measurement.size_points * 1.18 * 1.15 * 1.02;
        }
        let raise = match options.spacing {
            LineSpacing::Multiple(_) => (marker_ascent - ascent).max(0.0),
            _ => 0.0,
        };
        let trailing_space = match options.spacing {
            LineSpacing::Multiple(_) if picture_height.is_some() => height - ascent - descent,
            LineSpacing::Multiple(multiple) if options.word_exact_baseline && multiple > 1.0 => {
                height - height / multiple
            }
            _ => 0.0,
        };
        ascent += raise;
        height += raise;
        // Word sets an automatic line's baseline below the line gap and
        // ascender of its tallest font. A multiple above one adds its space
        // beneath the descender, a multiple below one shrinks the line about
        // its baseline in proportion, and a minimum adds its space above.
        let (mut baseline, band) = if slide {
            let line = slide_lines::place(&wrapped, &base_style, options, measurer)?;
            height = line.height;
            (line.baseline, line.band)
        } else {
            let baseline = match options.spacing {
                _ if !options.word_exact_baseline => 0.5 * height + 0.3 * ordinary_size,
                LineSpacing::Exact(_) => 0.8 * height,
                LineSpacing::Multiple(multiple) => ascent * multiple.min(1.0),
                LineSpacing::AtLeast(_) => height - descent,
            };
            (
                baseline,
                Band::of_document(options.spacing, [ascent, descent]),
            )
        };
        let formulas: Vec<_> = wrapped
            .runs
            .iter()
            .filter_map(|run| run.formula.as_ref())
            .collect();
        if !formulas.is_empty() {
            // Office measures an equation against the single-spaced line and
            // enlarges it once the equation comes within a clearance of an
            // edge, whatever the line spacing. PowerPoint keeps more room
            // above an equation than Word does.
            let display = formulas.iter().any(|formula| formula.display);
            let (above, below) = if options.word_exact_baseline {
                (0.0866, 0.0334)
            } else {
                (0.13, 0.06)
            };
            let (above, below) = (above * ordinary_size, below * ordinary_size);
            let single = std::iter::once(&base_style)
                .chain(wrapped.runs.iter().map(|run| &run.style))
                .map(|style| LineSpacing::Multiple(1.0).height(style))
                .fold(0.0, f64::max);
            let single_baseline = if options.word_exact_baseline {
                ascent
            } else {
                0.5 * single + 0.3 * ordinary_size
            };
            let extent = |measure: fn(&crate::math::typesetting::Formula) -> f64| {
                formulas
                    .iter()
                    .map(|formula| measure(formula))
                    .fold(0.0, f64::max)
            };
            // Word sets a display equation that stands alone on its line
            // within the line of the math font, which is a little shallower
            // than a line of text. The line rises to keep a clearance above
            // the ink of the equation, and deepens to hold the ink below.
            let alone = options.word_exact_baseline
                && display
                && wrapped
                    .runs
                    .iter()
                    .all(|run| run.formula.is_some() || run.text.trim().is_empty());
            let (raise, growth) = if alone {
                (
                    (0.95 * ordinary_size)
                        .max(extent(|formula| formula.ascent) + 0.145 * ordinary_size)
                        - single_baseline,
                    (0.222 * ordinary_size).max(extent(|formula| formula.descent))
                        - (single - single_baseline),
                )
            } else {
                (
                    (extent(|formula| formula.ascent) + above - single_baseline).max(0.0),
                    (extent(|formula| formula.descent) + below - (single - single_baseline))
                        .max(0.0),
                )
            };
            match options.spacing {
                // PowerPoint keeps an exact height but lifts a line whose
                // equation reaches further below than half its rise above.
                LineSpacing::Exact(_) if !options.word_exact_baseline => {
                    baseline -= (growth - raise / 2.0).max(0.0);
                }
                LineSpacing::Exact(_) => {}
                LineSpacing::AtLeast(_) => {
                    // The minimum absorbs the enlargement until the line
                    // outgrows it.
                    let natural = single + raise + growth;
                    if natural > height {
                        height = natural;
                        baseline = single_baseline + raise;
                    }
                }
                LineSpacing::Multiple(_) => {
                    baseline += raise;
                    height += raise + growth;
                }
            }
        }
        if !height.is_finite() || !baseline.is_finite() {
            return Err(LayoutError::InvalidGeometry("line dimensions overflowed"));
        }
        let line_baseline = baseline;
        let mut fragments: Vec<TextFragment> = Vec::new();
        let mut ruled = Vec::new();
        for placed in placed {
            if let Some(formula) = &placed.run.formula {
                let extents = measurer
                    .measure(&placed.run.style.measurement, "", false)?
                    .measurement
                    .extents;
                ruled.push((extents.rules, extents.descent, baseline));
                fragments.push(TextFragment {
                    text: formula.text(),
                    spacing: Spacing::default(),
                    x: placed.x,
                    baseline,
                    top: baseline - formula.ascent,
                    height: formula.ascent + formula.descent,
                    width: placed.width,
                    advance: placed.advance,
                    font: formula.font.clone(),
                    missing_codepoints: Vec::new(),
                    link: placed.run.link,
                    tooltip: placed.run.tooltip,
                    internal_target: placed.run.internal_target,
                    anchors: placed.run.anchors,
                    current_page_field: None,
                    footnote_number: None,
                    formula: placed.run.formula.clone(),
                    checkbox: None,
                    picture: None,
                    leader: None,
                    style: placed.run.style,
                });
                continue;
            }
            if let Some(picture) = &placed.run.picture {
                let empty = measurer.measure(&placed.run.style.measurement, "", false)?;
                let extents = empty.measurement.extents;
                ruled.push((extents.rules, extents.descent, baseline));
                fragments.push(TextFragment {
                    text: String::new(),
                    spacing: Spacing::default(),
                    x: placed.x,
                    baseline,
                    top: baseline - picture.height,
                    height: picture.height,
                    width: placed.width,
                    advance: placed.advance,
                    font: empty.font,
                    missing_codepoints: Vec::new(),
                    link: None,
                    tooltip: None,
                    internal_target: None,
                    anchors: placed.run.anchors,
                    current_page_field: None,
                    footnote_number: None,
                    formula: None,
                    checkbox: None,
                    picture: placed.run.picture.clone(),
                    leader: None,
                    style: placed.run.style,
                });
                continue;
            }
            if placed.run.fixed_advance.is_some() && placed.run.checkbox.is_none() {
                continue;
            }
            let spacing = wrapping::spacing(&placed.run, options.layout_kerning);
            let measured =
                measurer.measure(&placed.run.style.measurement, &placed.run.text, spacing)?;
            let measurement = measured.measurement;
            let style = &placed.run.style;
            let baseline = baseline - style.rise;
            let extents = measurement.extents;
            ruled.push(if style.superscript {
                // An underline runs on below a superscript as if it were not raised.
                let factor = style.full_size() / style.measurement.size_points;
                (
                    extents.rules.scaled(factor),
                    extents.descent * factor,
                    line_baseline,
                )
            } else {
                (extents.rules, extents.descent, baseline)
            });
            fragments.push(TextFragment {
                link: placed.run.link,
                tooltip: placed.run.tooltip,
                internal_target: placed.run.internal_target,
                anchors: placed.run.anchors,
                current_page_field: placed.run.current_page_field,
                footnote_number: placed.run.footnote_number,
                formula: None,
                checkbox: placed.run.checkbox,
                picture: None,
                leader: placed.run.leader,
                text: measurement.prepared_text,
                x: placed.x,
                baseline,
                top: baseline - measurement.extents.ascent,
                height: measurement.extents.ascent + measurement.extents.descent,
                width: placed.width,
                advance: placed.advance,
                spacing,
                style: placed.run.style,
                font: measured.font,
                missing_codepoints: measurement.missing_codepoints,
            });
        }
        let ruled: Vec<_> = fragments
            .iter()
            .zip(ruled)
            .map(|(fragment, (rules, descent, baseline))| Ruled {
                fragment,
                rules,
                descent,
                baseline,
            })
            .collect();
        let (highlights, decorations) =
            super::decorations::plan(&ruled, line_baseline, band, options);
        lines.push(TextLine {
            x,
            baseline,
            height,
            trailing_space,
            width,
            line_break: wrapped.line_break,
            fragments,
            highlights,
            decorations,
        });
    }
    Ok(lines)
}

/// Replaces an equation by its typeset formula, which wraps as one object, or
/// leaves its source text when no math font is available.
fn typeset(run: &mut TextRun, measurer: &mut TextMeasurer<'_>, word: bool) {
    let Some(element) = &run.math else {
        return;
    };
    if run.formula.is_some() {
        return;
    }
    let attributes = &element.attributes;
    if crate::properties::text(attributes, "format") == "omml" {
        measurer.warn("raw Office Math is shown as its source text in native output");
        return;
    }
    let Some(font) = measurer.math_font() else {
        measurer.warn(
            "no math font (Cambria Math or STIX Two Math) is available; equations are shown as italic source text",
        );
        return;
    };
    let mut upright = run.style.measurement.clone();
    let (bold, _) = super::styles::emphasis(upright.variant);
    upright.variant = crate::measurement::FontVariant::from_emphasis(bold, false);
    let text_font = measurer
        .measure(&upright, "", false)
        .ok()
        .map(|measured| measured.font);
    let Some((formula, warnings)) = crate::math::typesetting::typeset(
        &crate::properties::text(attributes, "source"),
        crate::properties::text(attributes, "display") == "block",
        word,
        run.style.measurement.size_points,
        &font,
        text_font.as_ref(),
    ) else {
        return;
    };
    for warning in warnings {
        measurer.warn(warning);
    }
    run.text = "\u{FFFC}".into();
    run.fixed_advance = Some(formula.width);
    run.formula = Some(std::sync::Arc::new(formula));
}

fn small_caps(runs: &[TextRun], slide: bool) -> Vec<TextRun> {
    let mut output = Vec::new();
    for run in runs {
        if !run.style.small_caps || run.text.is_empty() || run.fixed_advance.is_some() {
            output.push(run.clone());
            continue;
        }
        let mut segment = String::new();
        let mut previous_small = None;
        for character in run.text.chars() {
            let small = unicode_general_category::get_general_category(character)
                == unicode_general_category::GeneralCategory::LowercaseLetter;
            if previous_small.is_some_and(|previous| previous != small) && !segment.is_empty() {
                append_caps(run, &segment, previous_small.unwrap(), slide, &mut output);
                segment.clear();
            }
            let uppercase: Vec<_> = character.to_uppercase().collect();
            segment.push(if small && uppercase.len() == 1 {
                uppercase[0]
            } else {
                character
            });
            previous_small = Some(small);
        }
        if !segment.is_empty() {
            append_caps(run, &segment, previous_small.unwrap(), slide, &mut output);
        }
    }
    output
}

fn append_caps(run: &TextRun, text: &str, small: bool, slide: bool, output: &mut Vec<TextRun>) {
    let mut run = run.with_text(text);
    run.style.small_caps = false;
    if small {
        reductions::reduce_capitals(&mut run.style, slide);
    }
    output.push(run);
}

fn is_space(run: &TextRun) -> bool {
    run.picture.is_none()
        && run.formula.is_none()
        && run.fixed_advance.is_none()
        && run.text.chars().all(|letter| matches!(letter, ' ' | '\t'))
}
