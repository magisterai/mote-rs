use super::*;
use crate::layout::memory;
use crate::model::{Content, ElementKind};
pub(super) struct Constraint {
    pub column: usize,
    pub span: usize,
    pub explicit: f64,
    pub minimum: f64,
    pub preferred: f64,
    /// The width of the longest line, which a column of no stated width takes beside
    /// columns that state theirs.
    pub widest: f64,
    /// The width of the longest word, below which Word narrows no column.
    pub longest: f64,
}
/// The widths that the content of a cell asks for.
#[derive(Default, Clone, Copy)]
pub(crate) struct Intrinsic {
    pub preferred: f64,
    pub minimum: f64,
    pub widest: f64,
    pub longest: f64,
}
/// The widths that some content asks for, or those that the last layout found for the same.
pub(super) fn intrinsic(
    content: &[Content],
    attributes: &Properties,
    available: f64,
    styles: &LayoutStyleResolver<'_>,
    measurer: &mut TextMeasurer<'_>,
    images: &ImageCatalog,
    numbers: &super::super::blocks::BlockNumbers,
) -> Result<Intrinsic, LayoutError> {
    let laid = memory::Laid::Cell(content, attributes);
    let key = memory::key(laid, available, styles, images, |_| ());
    if let Some(intrinsic) = key.and_then(|key| measurer.memory.intrinsic(key)) {
        return Ok(intrinsic);
    }
    let intrinsic = measure(
        content, attributes, available, styles, measurer, images, numbers,
    )?;
    if let Some(key) = key {
        measurer.memory.keep_intrinsic(key, intrinsic);
    }
    Ok(intrinsic)
}
fn measure(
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
        mut widest,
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
            widest = widest.max(nested.outer_width() + inset);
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
                                let word =
                                    super::super::wrapping::slice(&group, 0, text.trim_end().len());
                                let word = super::super::wrapping::measure(&word, measurer, false)?
                                    + inset;
                                minimum = minimum.max(word);
                                longest = longest.max(word);
                            }
                        }
                        preferred = preferred.max(line_width + inset);
                        widest = widest.max(line_width + inset);
                    }
                }
                Block::Chart(chart) => {
                    preferred = preferred.max(chart.width + inset).max(floor);
                    widest = widest.max(chart.width + inset);
                    minimum = minimum.max(floor);
                }
                Block::Image(image) => {
                    preferred = preferred.max(image.width + inset).max(floor);
                    widest = widest.max(image.width + inset);
                    if image.has_stated_size {
                        longest = longest.max(image.width + inset);
                    }
                    minimum = minimum.max(floor);
                }
                Block::Drawing(drawing) => {
                    if let Some(flow) = &drawing.flow {
                        preferred = preferred.max(flow.width + inset);
                        minimum = minimum.max(flow.width + inset);
                        widest = widest.max(flow.width + inset);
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
        widest,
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
    let stated: Vec<_> = cells
        .iter()
        .filter(|cell| cell.explicit > 0.0)
        .map(|cell| (cell.column, cell.span, cell.explicit))
        .collect();
    let mut explicit = tables::stated_column_widths(count, &stated);
    let mut minimum = vec![default; count];
    let mut preferred = minimum.clone();
    let has_explicit = !stated.is_empty();
    for cell in cells {
        for column in cell.column..(cell.column + cell.span).min(count) {
            minimum[column] = minimum[column].max(cell.minimum / cell.span as f64);
            preferred[column] = preferred[column].max(cell.preferred / cell.span as f64);
        }
    }
    // Word gives a table the width that it states, even beyond the margins, and one of a
    // fixed layout the sum of the widths of its columns.
    let maximum = if requested > 0.0 {
        requested
    } else if !fits_words && !explicit.contains(&0.0) {
        f64::INFINITY
    } else {
        available
    };
    let available = available.max(requested);
    if has_explicit {
        if fits_words && explicit.contains(&0.0) {
            return fit_automatic(explicit, cells, requested, available);
        }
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
    if fits_words {
        return fit_automatic(explicit, cells, requested, available);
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
        // Word rounds each to a whole twip.
        let grown = widths.iter().map(|width| width * target / total);
        return grown.map(|width| (width * 20.0).round() / 20.0).collect();
    }
    let share = (total - target) / (total - least);
    widths
        .iter()
        .zip(&longest)
        .map(|(width, longest)| width - (width - longest) * share)
        .collect()
}
/// Gives the columns of no stated width what the others leave of the table, as Word
/// does: the lines of each if there is room for them, and a share of any room beyond
/// that in proportion to those lines, or else no less than the longest word of each.
/// Only then do the columns of a stated width give way.
fn fit_automatic(
    stated: Vec<f64>,
    cells: &[Constraint],
    requested: f64,
    available: f64,
) -> Vec<f64> {
    let is_automatic = |column: usize| stated[column] <= 0.0;
    let mut widest = stated.clone();
    for cell in cells {
        let columns = cell.column..(cell.column + cell.span).min(stated.len());
        for column in columns.filter(|column| is_automatic(*column)) {
            widest[column] = widest[column].max(cell.widest / cell.span as f64);
        }
    }
    let longest = longest_words(&widest, cells);
    let mut widths: Vec<_> = widest
        .iter()
        .zip(&longest)
        .map(|(widest, longest)| widest.max(*longest))
        .collect();
    let total: f64 = widths.iter().sum();
    let target = if requested > 0.0 { requested } else { total }.min(available);
    let sum = |widths: &[f64]| -> f64 {
        let columns = widths.iter().enumerate();
        columns
            .filter(|(column, _)| is_automatic(*column))
            .map(|(_, width)| width)
            .sum()
    };
    let (natural, least) = (sum(&widths), sum(&longest));
    let room = target - (total - natural);
    for (column, width) in widths.iter_mut().enumerate() {
        if !is_automatic(column) {
            continue;
        }
        *width = if room >= natural {
            *width * room / natural
        } else if room > least {
            longest[column] + (*width - longest[column]) * (room - least) / (natural - least)
        } else {
            longest[column]
        };
    }
    if room >= least {
        widths
    } else {
        fit_words(widths, cells, requested, available)
    }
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
