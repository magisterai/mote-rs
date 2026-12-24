use super::*;
use crate::model::{Content, ElementKind};
pub(super) struct Constraint {
    pub column: usize,
    pub span: usize,
    pub explicit: f64,
    pub minimum: f64,
    pub preferred: f64,
    /// The width of the longest word, below which Word narrows no column.
    pub longest: f64,
}
/// The widths that the content of a cell asks for.
#[derive(Default)]
pub(super) struct Intrinsic {
    pub preferred: f64,
    pub minimum: f64,
    pub longest: f64,
}
pub(super) fn intrinsic(
    content: &[Content],
    attributes: &Properties,
    available: f64,
    styles: &LayoutStyleResolver<'_>,
    measurer: &mut TextMeasurer<'_>,
    images: &ImageCatalog,
    numbers: &super::super::blocks::BlockNumbers,
) -> Result<Intrinsic, LayoutError> {
    let Intrinsic {
        mut preferred,
        mut minimum,
        mut longest,
    } = Intrinsic::default();
    for node in content {
        let Content::Element(element) = node else {
            continue;
        };
        let (inset, floor) = cells::object_inset(element, attributes, styles);
        if element.kind == ElementKind::Table {
            let nested = prepare(
                element,
                (available - inset).max(1.0),
                styles,
                measurer,
                images,
                &mut numbers.clone(),
            )?;
            preferred = preferred.max(nested.outer_width() + inset).max(floor);
            minimum = minimum.max(nested.outer_width() + inset).max(floor);
            longest = longest.max(nested.least_width + inset);
            continue;
        }
        for block in super::super::blocks::prepare_content(
            std::slice::from_ref(node),
            if element.kind == ElementKind::Image {
                (available - inset).max(1.0)
            } else {
                100000.0
            },
            styles,
            measurer,
            images,
            &mut numbers.clone(),
            true,
        )?
        .blocks
        {
            match block {
                Block::Paragraph(paragraph) => {
                    let style = &paragraph.text.style;
                    let inset = style.indent_left.max(0.0)
                        + style.indent_right.max(0.0)
                        + style.first_line.max(0.0);
                    preferred = preferred.max(style.text.measurement.size_points * 2.0);
                    minimum = minimum.max(style.text.measurement.size_points * 2.0);
                    for line in &paragraph.text.lines {
                        let runs: Vec<_> = line
                            .fragments
                            .iter()
                            .map(|fragment| {
                                let mut run = super::super::TextRun::new(
                                    &fragment.text,
                                    fragment.style.clone(),
                                );
                                if fragment.formula.is_some() {
                                    run.text = "\u{FFFC}".into();
                                    run.fixed_advance = Some(fragment.width);
                                }
                                run
                            })
                            .collect();
                        let mut line_width = 0.0;
                        for group in super::super::wrapping::groups(&runs, true) {
                            let width = super::super::wrapping::measure(&group, measurer, false)?;
                            line_width += width;
                            let text = super::super::wrapping::join(&group);
                            if !text.trim().is_empty() {
                                minimum = minimum.max(width + inset);
                                let word =
                                    super::super::wrapping::slice(&group, 0, text.trim_end().len());
                                longest = longest.max(
                                    super::super::wrapping::measure(&word, measurer, false)?
                                        + inset,
                                );
                            }
                        }
                        preferred = preferred.max(line_width + inset);
                    }
                }
                Block::Image(image) => {
                    preferred = preferred.max(image.width + inset).max(floor);
                    minimum = minimum.max(floor);
                }
                Block::Drawing(drawing) => {
                    if let Some(flow) = &drawing.flow {
                        preferred = preferred.max(flow.width + inset);
                        minimum = minimum.max(flow.width + inset);
                        longest = longest.max(flow.width + inset);
                    }
                }
                _ => {}
            }
        }
    }
    Ok(Intrinsic {
        preferred,
        minimum,
        longest,
    })
}
pub(super) fn resolve(
    count: usize,
    available: f64,
    requested: f64,
    default: f64,
    cells: &[Constraint],
    fits_words: bool,
) -> Vec<f64> {
    let mut explicit = vec![0.0_f64; count];
    let mut minimum = vec![default; count];
    let mut preferred = minimum.clone();
    let mut has_explicit = false;
    for cell in cells {
        for column in cell.column..(cell.column + cell.span).min(count) {
            explicit[column] = explicit[column].max(cell.explicit / cell.span as f64);
            minimum[column] = minimum[column].max(cell.minimum / cell.span as f64);
            preferred[column] = preferred[column].max(cell.preferred / cell.span as f64);
        }
        has_explicit |= cell.explicit > 0.0;
    }
    let maximum = if requested > 0.0 {
        available.min(requested)
    } else {
        available
    };
    if has_explicit {
        for (explicit, preferred) in explicit.iter_mut().zip(preferred) {
            if *explicit <= 0.0 {
                *explicit = preferred;
            }
        }
        if fits_words {
            return fit_words(explicit, cells, requested, available);
        }
        return fit(explicit, maximum);
    }
    if requested > 0.0 {
        let equal = vec![maximum / count as f64; count];
        if fits_words {
            return fit_words(equal, cells, requested, available);
        }
        return equal;
    }
    if preferred.iter().sum::<f64>() <= maximum {
        return preferred;
    }
    let minimum_total: f64 = minimum.iter().sum();
    if minimum_total >= maximum {
        return fit(minimum, maximum);
    }
    let remaining = maximum - minimum_total;
    let demand: f64 = minimum
        .iter()
        .zip(&preferred)
        .map(|(minimum, preferred)| (preferred - minimum).max(0.0))
        .sum();
    if demand > 0.0 {
        for (minimum, preferred) in minimum.iter_mut().zip(preferred) {
            *minimum += ((preferred - *minimum).max(0.0) * remaining / demand)
                .min((preferred - *minimum).max(0.0));
        }
    }
    minimum
}
/// The width of the longest word of each column. A cell of several columns divides
/// what they lack among them in proportion to their widths.
pub(super) fn longest_words(stated: &[f64], cells: &[Constraint]) -> Vec<f64> {
    let count = stated.len();
    let mut longest = vec![0.0_f64; count];
    for cell in cells.iter().filter(|cell| cell.span == 1) {
        longest[cell.column] = longest[cell.column].max(cell.longest);
    }
    for cell in cells.iter().filter(|cell| cell.span > 1) {
        let columns = cell.column..(cell.column + cell.span).min(count);
        let room: f64 = columns
            .clone()
            .map(|column| stated[column].max(longest[column]))
            .sum();
        for column in columns {
            let width = stated[column].max(longest[column]);
            if room > 0.0 && cell.longest > room {
                longest[column] = width * cell.longest / room;
            }
        }
    }
    longest
}
/// Widens the columns that cannot hold their longest words, as Word does unless the
/// layout of the table is fixed. The other columns give what the width of the table
/// does not allow for, each in proportion to what it has beyond its longest word. A
/// table that no column fills grows in proportion to its columns, and one that cannot
/// hold its words grows to the width available before the words are divided.
fn fit_words(stated: Vec<f64>, cells: &[Constraint], requested: f64, available: f64) -> Vec<f64> {
    let longest = longest_words(&stated, cells);
    let widths: Vec<_> = stated
        .iter()
        .zip(&longest)
        .map(|(stated, longest)| stated.max(*longest))
        .collect();
    let least: f64 = longest.iter().sum();
    let total: f64 = widths.iter().sum();
    let target = if requested > 0.0 { requested } else { total }
        .max(least)
        .min(available);
    if least >= target {
        return fit(longest, target);
    }
    if total <= target {
        return widths.iter().map(|width| width * target / total).collect();
    }
    let share = (total - target) / (total - least);
    widths
        .iter()
        .zip(&longest)
        .map(|(width, longest)| width - (width - longest) * share)
        .collect()
}
fn fit(mut widths: Vec<f64>, maximum: f64) -> Vec<f64> {
    let total: f64 = widths.iter().sum();
    if total > maximum && maximum > 0.0 {
        for width in &mut widths {
            *width *= maximum / total;
        }
    }
    widths
}
