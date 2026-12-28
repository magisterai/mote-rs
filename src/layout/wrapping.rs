use super::{Alignment, LayoutError, LineBreak, LineOptions, TextRun};
use crate::measurement::{MeasurementStyle, Spacing, TextMeasurer};
use std::collections::BTreeSet;
use unicode_segmentation::UnicodeSegmentation;

pub(super) struct WrappedLine {
    pub runs: Vec<TextRun>,
    pub line_break: LineBreak,
}

pub(super) fn measure(
    runs: &[TextRun],
    measurer: &mut TextMeasurer<'_>,
    kerning: bool,
) -> Result<f64, LayoutError> {
    Ok(widths(runs, measurer, kerning)?.iter().sum())
}

/// Returns the spacing of a run, which may be kerned with the whole line.
pub(super) fn spacing(run: &TextRun, kerning: bool) -> Spacing {
    Spacing {
        kerned: kerning || run.style.spacing.kerned,
        ..run.style.spacing
    }
}

/// Returns the advance of each run. That of a kerned run includes the pair of its
/// last letter and the first letter of the next run.
pub(super) fn widths<'runs>(
    runs: impl IntoIterator<Item = &'runs TextRun>,
    measurer: &mut TextMeasurer<'_>,
    kerning: bool,
) -> Result<Vec<f64>, LayoutError> {
    let mut widths: Vec<f64> = Vec::new();
    let mut previous: Option<&TextRun> = None;
    for run in runs {
        if let Some(previous) = previous
            && let Some(width) = widths.last_mut()
            && run.style.spacing.kerned
            && previous.style.spacing.kerned
            && previous.style.full_size() == run.style.full_size()
            && previous.fixed_advance.is_none()
            && run.fixed_advance.is_none()
            && previous.style.measurement.font == run.style.measurement.font
            && previous.style.measurement.variant == run.style.measurement.variant
            && let Some(left) = previous.text.chars().next_back()
            && let Some(right) = run.text.chars().next()
        {
            let one_format = previous.style == run.style && previous.link == run.link;
            let stated = MeasurementStyle {
                size_points: run.style.full_size(),
                ..run.style.measurement.clone()
            };
            *width += measurer.pair(&stated, [left, right], one_format)?;
        }
        widths.push(if let Some(advance) = run.fixed_advance {
            advance
        } else {
            measurer
                .measure(&run.style.measurement, &run.text, spacing(run, kerning))?
                .measurement
                .layout_width
        });
        previous = Some(run);
    }
    Ok(widths)
}

pub(super) fn join(runs: &[TextRun]) -> String {
    runs.iter().map(|run| run.text.as_str()).collect()
}

pub(super) fn slice(runs: &[TextRun], start: usize, end: usize) -> Vec<TextRun> {
    let mut position = 0;
    let mut output = Vec::new();
    for run in runs {
        let run_end = position + run.text.len();
        let start = start.max(position);
        let end = end.min(run_end);
        if start < end {
            let mut piece = run.with_text(&run.text[start - position..end - position]);
            if start > position {
                piece.anchors.clear();
                piece.footnote_number = None;
            }
            output.push(piece);
        }
        position = run_end;
    }
    output
}

fn trim(runs: &[TextRun]) -> Vec<TextRun> {
    let mut output = runs.to_vec();
    while let Some(run) = output.first_mut() {
        // A tab at the start of a line leads to a stop, as Office has it.
        if run.preserve_space || run.synthetic_tab {
            break;
        }
        run.text = run.text.trim_start_matches([' ', '\t', '\r']).into();
        if !run.text.is_empty() {
            break;
        }
        output.remove(0);
    }
    while let Some(run) = output.last_mut() {
        if run.preserve_space {
            break;
        }
        run.text = run.text.trim_end_matches([' ', '\t', '\r']).into();
        if !run.text.is_empty() {
            break;
        }
        output.pop();
    }
    output
}

pub(super) fn break_offsets(text: &str, word: bool) -> BTreeSet<usize> {
    let graphemes: BTreeSet<_> = text
        .grapheme_indices(true)
        .map(|(offset, cluster)| offset + cluster.len())
        .collect();
    let mut offsets: BTreeSet<_> = unicode_linebreak::linebreaks(text)
        .map(|(offset, _)| offset)
        .filter(|offset| graphemes.contains(offset))
        .collect();
    numeric_context_breaks(text, &graphemes, &mut offsets);
    if word {
        word_punctuation_breaks(text, &graphemes, &mut offsets);
    }
    offsets
}

/// Word and PowerPoint break a line after a hyphen or a dash, even before a digit, and neither
/// before a dash nor after any other ASCII punctuation mark.
fn word_punctuation_breaks(text: &str, graphemes: &BTreeSet<usize>, offsets: &mut BTreeSet<usize>) {
    let dash = |character| matches!(character, '-' | '\u{2013}' | '\u{2014}');
    let mut previous: Option<char> = None;
    for (offset, character) in text.char_indices() {
        if let Some(previous) = previous
            && !previous.is_whitespace()
            && !character.is_whitespace()
        {
            if dash(previous) && !dash(character) {
                if graphemes.contains(&offset) {
                    offsets.insert(offset);
                }
            } else if previous.is_ascii_punctuation() || dash(character) {
                offsets.remove(&offset);
            }
        }
        previous = Some(character);
    }
}

/// Brackets bind to numeric prefixes/suffixes only in numeric expressions. The
/// pair-table breaker conservatively suppresses those boundaries even outside
/// numeric context; restore the contextual opportunities.
fn numeric_context_breaks(text: &str, graphemes: &BTreeSet<usize>, offsets: &mut BTreeSet<usize>) {
    use unicode_linebreak::{BreakClass, break_property};
    let mut previous = None;
    let mut numeric_sequence = false;
    let mut closed_number = false;
    for (offset, character) in text.char_indices() {
        let class = break_property(character as u32);
        if class == BreakClass::CombiningMark {
            continue;
        }
        // A slash or decimal separator binds to following digits only when it
        // continues a numeric sequence. A path segment such as reports/2026
        // can wrap after the slash; the date 2026/07/24 stays together.
        if class == BreakClass::Numeric
            && matches!(
                previous,
                Some(BreakClass::Symbol | BreakClass::InfixSeparator)
            )
            && !numeric_sequence
            && graphemes.contains(&offset)
        {
            offsets.insert(offset);
        }
        if matches!(class, BreakClass::Prefix | BreakClass::Postfix)
            && matches!(
                previous,
                Some(BreakClass::ClosePunctuation | BreakClass::CloseParenthesis)
            )
            && !closed_number
            && graphemes.contains(&offset)
        {
            offsets.insert(offset);
        }
        if class == BreakClass::OpenPunctuation
            && matches!(previous, Some(BreakClass::Prefix | BreakClass::Postfix))
            && !text[offset + character.len_utf8()..]
                .chars()
                .next()
                .is_some_and(|next| break_property(next as u32) == BreakClass::Numeric)
            && graphemes.contains(&offset)
        {
            offsets.insert(offset);
        }
        closed_number = numeric_sequence
            && matches!(
                class,
                BreakClass::ClosePunctuation | BreakClass::CloseParenthesis
            );
        numeric_sequence = class == BreakClass::Numeric
            || numeric_sequence && matches!(class, BreakClass::Symbol | BreakClass::InfixSeparator);
        previous = Some(class);
    }
}

pub(super) fn groups(runs: &[TextRun], word: bool) -> Vec<Vec<TextRun>> {
    let mut normalized = Vec::new();
    let mut pending_carriage_return = false;
    for run in runs {
        let mut text = run.text.as_str();
        if pending_carriage_return && text.starts_with('\n') {
            text = &text[1..];
        }
        if !run.text.is_empty() {
            pending_carriage_return = run.text.ends_with('\r');
        }
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        if !text.is_empty() {
            normalized.push(run.with_text(&text));
        }
    }
    let text = join(&normalized);
    let mut offsets = break_offsets(&text, word);
    for (offset, character) in text.char_indices() {
        if matches!(character, '\n' | '\t') && offset > 0 {
            offsets.insert(offset);
        }
        if matches!(character, ' ' | '\n' | '\t') {
            offsets.insert(offset + character.len_utf8());
        }
    }
    offsets.insert(text.len());
    let mut start = 0;
    offsets
        .into_iter()
        .filter_map(|end| {
            if end <= start {
                return None;
            }
            let group = slice(&normalized, start, end);
            start = end;
            Some(group)
        })
        .collect()
}

pub(super) fn wrap(
    runs: &[TextRun],
    options: &LineOptions,
    measurer: &mut TextMeasurer<'_>,
) -> Result<Vec<WrappedLine>, LayoutError> {
    let mut lines = Vec::new();
    let mut current = Vec::new();
    let mut preserved_hard_break = false;
    let mut groups: std::collections::VecDeque<_> = groups(
        runs,
        options.word_exact_baseline || options.whole_point_baseline,
    )
    .into();
    while let Some(mut group) = groups.pop_front() {
        let text = join(&group);
        if text == "\n" {
            preserved_hard_break = group.iter().any(|run| run.preserve_space);
            flush(&mut current, &mut lines, LineBreak::Hard, true);
            continue;
        }
        preserved_hard_break = false;
        if text == "\t" {
            // One that merely indents the source is no more than a space there.
            if !group[0].synthetic_tab && !group[0].preserve_space && trim(&current).is_empty() {
                continue;
            }
            let mut tab = group[0].with_text("    ");
            tab.synthetic_tab = true;
            let indent = if lines.is_empty() {
                options.first_indent
            } else {
                0.0
            };
            let column =
                options.tab_origin + indent + measure(&current, measurer, options.layout_kerning)?;
            let count = aligned_groups(&groups);
            match alignment(&groups, count, column, options, measurer)? {
                Some(true) => {
                    current.push(tab);
                    current.extend(groups.drain(..count).flatten());
                    continue;
                }
                // Word takes the tab to the next line with the only word after it.
                Some(false) if count == 1 && !trim(&current).is_empty() => {
                    flush(&mut current, &mut lines, LineBreak::Soft, false);
                }
                _ => {}
            }
            group = vec![tab];
        }
        if options.no_wrap {
            current.extend(group);
            continue;
        }
        while !group.is_empty() {
            let width = (options.width
                - if lines.is_empty() {
                    options.first_indent
                } else {
                    0.0
                })
            .max(1.0);
            let text = join(&group);
            let whitespace = text.trim().is_empty();
            let preserved = group.iter().any(|run| run.preserve_space);
            let candidate: Vec<_> = current.iter().chain(&group).cloned().collect();
            if (!whitespace || preserved)
                && measure(&trim(&candidate), measurer, options.layout_kerning)? > width
                && !trim(&current).is_empty()
                && !narrows(&trim(&current), &trim(&candidate), width, options, measurer)?
            {
                flush(&mut current, &mut lines, LineBreak::Soft, false);
                continue;
            }
            if (!whitespace || preserved)
                && measure(&group, measurer, options.layout_kerning)? > width
            {
                let mut end = 0;
                for (offset, cluster) in text.grapheme_indices(true) {
                    let next = offset + cluster.len();
                    if end > 0
                        && measure(&slice(&group, 0, next), measurer, options.layout_kerning)?
                            > width
                    {
                        break;
                    }
                    end = next;
                }
                current.extend(slice(&group, 0, end));
                group = slice(&group, end, text.len());
                if !group.is_empty() {
                    flush(&mut current, &mut lines, LineBreak::Soft, false);
                }
                continue;
            }
            if current.is_empty() && whitespace && !preserved && !group[0].synthetic_tab {
                break;
            }
            current.append(&mut group);
        }
    }
    flush(
        &mut current,
        &mut lines,
        LineBreak::Final,
        preserved_hard_break,
    );
    if lines.is_empty() {
        lines.push(WrappedLine {
            runs: Vec::new(),
            line_break: LineBreak::Final,
        });
    }
    Ok(lines)
}

/// The number of groups up to the next tab or the end of the line.
fn aligned_groups(groups: &std::collections::VecDeque<Vec<TextRun>>) -> usize {
    let ends = |group: &Vec<TextRun>| matches!(join(group).as_str(), "\t" | "\n");
    groups.iter().position(ends).unwrap_or(groups.len())
}

/// Whether the text after a tab has room before the stop that aligns its end, or
/// nothing where the next stop does not.
fn alignment(
    groups: &std::collections::VecDeque<Vec<TextRun>>,
    count: usize,
    column: f64,
    options: &LineOptions,
    measurer: &mut TextMeasurer<'_>,
) -> Result<Option<bool>, LayoutError> {
    let Some(stops) = options.tab_stops.as_ref().filter(|_| count > 0) else {
        return Ok(None);
    };
    let stop = super::placement::stop_after(stops, column);
    if stop.alignment != super::TabAlignment::Right {
        return Ok(None);
    }
    let text: Vec<_> = groups.iter().take(count).flatten().cloned().collect();
    let width = measure(&trim(&text), measurer, options.layout_kerning)?;
    Ok(Some(column + width <= stop.position + 0.01))
}

/// Returns whether Word narrows the spaces of a justified line to hold one more
/// word: each by a quarter at most, in whole twentieths of a point, and only if the
/// line without the word would widen its own by more than twice as much.
fn narrows(
    without: &[TextRun],
    with: &[TextRun],
    width: f64,
    options: &LineOptions,
    measurer: &mut TextMeasurer<'_>,
) -> Result<bool, LayoutError> {
    if options.alignment != Alignment::Justify
        || !options.word_exact_baseline
        || with.iter().any(|run| run.synthetic_tab)
    {
        return Ok(false);
    }
    // The room beside the text, its spaces, and the most by which they narrow.
    let mut room = |runs: &[TextRun]| -> Result<[f64; 3], LayoutError> {
        let (mut spaces, mut most) = (0.0, 0.0);
        for run in runs {
            let count = run.text.matches(' ').count() as f64;
            if count > 0.0 && run.fixed_advance.is_none() {
                let space = measure(&[run.with_text(" ")], measurer, options.layout_kerning)?;
                spaces += count * space;
                most += count * (space * 5.0).floor() / 20.0;
            }
        }
        let natural = measure(runs, measurer, options.layout_kerning)?;
        Ok([width - natural, spaces, most])
    };
    let [short, spaces, most] = room(with)?;
    let [left, fewer, _] = room(without)?;
    Ok(-short <= most && left / fewer > 2.0 * -short / spaces)
}

fn flush(
    current: &mut Vec<TextRun>,
    lines: &mut Vec<WrappedLine>,
    line_break: LineBreak,
    force: bool,
) {
    let runs = trim(current);
    if !runs.is_empty() || force {
        lines.push(WrappedLine { runs, line_break });
    }
    current.clear();
}

#[cfg(test)]
mod tests {
    #[test]
    fn path_separators_release_numeric_segments_without_splitting_numbers() {
        for (source, expected) in [
            ("reports/2026/07/24/", vec!["reports/", "2026/07/24/"]),
            (
                "conversations/019f950f/",
                vec!["conversations/", "019f950f/"],
            ),
            ("a,1", vec!["a,", "1"]),
            ("a.1", vec!["a.", "1"]),
            ("1,234.56", vec!["1,234.56"]),
            ("a/\u{301}1", vec!["a/\u{301}", "1"]),
        ] {
            let mut start = 0;
            let segments: Vec<_> = super::break_offsets(source, false)
                .into_iter()
                .map(|end| {
                    let segment = &source[start..end];
                    start = end;
                    segment
                })
                .collect();
            assert_eq!(segments, expected, "{source}");
        }
    }

    #[test]
    fn numeric_suffixes_bind_to_numbers_but_not_algebraic_brackets() {
        for (source, expected) in [
            ("x}+y", vec!["x}", "+y"]),
            ("1}+2", vec!["1}+2"]),
            ("(a)+b", vec!["(a)", "+b"]),
            ("(1)+2", vec!["(1)+2"]),
            ("a}%b", vec!["a}", "%b"]),
            ("1}%2", vec!["1}%2"]),
            ("x}\u{301}+y", vec!["x}\u{301}", "+y"]),
            ("1}\u{301}+2", vec!["1}\u{301}+2"]),
            ("x}\u{200d}+y", vec!["x}\u{200d}+y"]),
            ("\\{x", vec!["\\", "{x"]),
            ("+(x)", vec!["+", "(x)"]),
            ("$(1)", vec!["$(1)"]),
        ] {
            let mut start = 0;
            let actual: Vec<_> = super::break_offsets(source, false)
                .into_iter()
                .map(|end| {
                    let piece = &source[start..end];
                    start = end;
                    piece
                })
                .collect();
            assert_eq!(actual, expected, "{source}");
        }
    }
}
