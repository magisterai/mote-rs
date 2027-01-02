use super::{Alignment, LayoutError, LineBreak, LineOptions, TextRun};
use crate::measurement::{MeasurementStyle, Spacing, TextMeasurer};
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
        if let (Some(previous), Some(width)) = (previous, widths.last_mut()) {
            *width += pair([previous, run], [&previous.text, &run.text], measurer)?;
        }
        widths.push(advance(run, &run.text, measurer, kerning)?);
        previous = Some(run);
    }
    Ok(widths)
}

/// The advance of a text in the format of a run.
fn advance(
    run: &TextRun,
    text: &str,
    measurer: &mut TextMeasurer<'_>,
    kerning: bool,
) -> Result<f64, LayoutError> {
    match run.fixed_advance {
        Some(advance) => Ok(advance),
        None => {
            let spacing = spacing(run, kerning);
            Ok(measurer.advance(&run.style.measurement, text, spacing)?)
        }
    }
}

/// The distance by which the texts of two runs beside each other are kerned.
fn pair(
    [previous, run]: [&TextRun; 2],
    [before, after]: [&str; 2],
    measurer: &mut TextMeasurer<'_>,
) -> Result<f64, LayoutError> {
    if run.style.spacing.kerned
        && previous.style.spacing.kerned
        && previous.style.full_size() == run.style.full_size()
        && previous.fixed_advance.is_none()
        && run.fixed_advance.is_none()
        && previous.style.measurement.font == run.style.measurement.font
        && previous.style.measurement.variant == run.style.measurement.variant
        && let Some(left) = before.chars().next_back()
        && let Some(right) = after.chars().next()
    {
        let one_format = previous.style == run.style && previous.link == run.link;
        let stated = MeasurementStyle {
            size_points: run.style.full_size(),
            ..run.style.measurement.clone()
        };
        return Ok(measurer.pair(&stated, [left, right], one_format)?);
    }
    Ok(0.0)
}

/// The blanks that a line loses at its ends.
const BLANKS: [char; 3] = [' ', '\t', '\r'];

/// The runs of a line as far as it is filled, with the advances of all before each. A word that
/// follows is thus measured alone, however long the line.
#[derive(Default)]
struct FilledLine {
    runs: Vec<TextRun>,
    /// The first run that is not blank, and the offset of its text beyond the blanks.
    start: Option<(usize, usize)>,
    /// For each run from the first on, the advance of the line before it.
    before: Vec<f64>,
}

impl FilledLine {
    /// Adds a run, the last of which `follows`.
    fn push(
        &mut self,
        run: TextRun,
        measurer: &mut TextMeasurer<'_>,
        kerning: bool,
    ) -> Result<(), LayoutError> {
        let index = self.runs.len();
        match self.start {
            None => {
                let offset = if run.preserve_space || run.synthetic_tab {
                    0
                } else {
                    run.text.len() - run.text.trim_start_matches(BLANKS).len()
                };
                if run.preserve_space || run.synthetic_tab || offset < run.text.len() {
                    self.start = Some((index, offset));
                    self.before.push(std::iter::empty::<f64>().sum());
                }
            }
            Some(_) => {
                let previous = &self.runs[index - 1];
                let text = self.text(index - 1);
                let width = advance(previous, text, measurer, kerning)?
                    + pair([previous, &run], [text, &run.text], measurer)?;
                self.before
                    .push(self.before.last().copied().unwrap_or_default() + width);
            }
        }
        self.runs.push(run);
        Ok(())
    }

    /// The text of a run from the first on, without the blanks that begin the line.
    fn text(&self, index: usize) -> &str {
        let text = self.runs[index].text.as_str();
        match self.start {
            Some((first, offset)) if first == index => &text[offset..],
            _ => text,
        }
    }

    fn truncate(&mut self, length: usize) {
        self.runs.truncate(length);
        self.start = self.start.filter(|(first, _)| *first < length);
        let first = self.start.map_or(length, |(first, _)| first);
        self.before.truncate(length - first);
    }

    /// The width without the blanks at both ends.
    fn width(&self, measurer: &mut TextMeasurer<'_>, kerning: bool) -> Result<f64, LayoutError> {
        let Some((first, _)) = self.start else {
            return Ok(0.0);
        };
        for index in (first..self.runs.len()).rev() {
            let run = &self.runs[index];
            let text = match run.preserve_space {
                true => self.text(index),
                false => self.text(index).trim_end_matches(BLANKS),
            };
            if run.preserve_space || !text.is_empty() {
                let width = advance(run, text, measurer, kerning)?;
                return Ok(self.before[index - first] + width);
            }
        }
        Ok(0.0)
    }

    fn is_blank(&self) -> bool {
        is_blank(&self.runs)
    }

    fn take(&mut self) -> Vec<TextRun> {
        self.start = None;
        self.before.clear();
        std::mem::take(&mut self.runs)
    }
}

/// Whether nothing is left of some runs without the blanks at both ends.
fn is_blank(runs: &[TextRun]) -> bool {
    runs.iter()
        .all(|run| !run.preserve_space && run.text.trim_matches(BLANKS).is_empty())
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

fn trim(mut output: Vec<TextRun>) -> Vec<TextRun> {
    while let Some(run) = output.first_mut() {
        // A tab at the start of a line leads to a stop, as Office has it.
        if run.preserve_space || run.synthetic_tab {
            break;
        }
        run.text = run.text.trim_start_matches(BLANKS).into();
        if !run.text.is_empty() {
            break;
        }
        output.remove(0);
    }
    while let Some(run) = output.last_mut() {
        if run.preserve_space {
            break;
        }
        run.text = run.text.trim_end_matches(BLANKS).into();
        if !run.text.is_empty() {
            break;
        }
        output.pop();
    }
    output
}

/// Marks at the offsets of a text, one for each of its bytes and one for its end.
type Marks = Vec<bool>;

fn marked(marks: Marks) -> impl Iterator<Item = usize> {
    let offsets = marks.into_iter().enumerate();
    offsets.filter_map(|(offset, is_marked)| is_marked.then_some(offset))
}

/// The offsets at which a line may end.
pub(super) fn break_offsets(text: &str, word: bool) -> Vec<usize> {
    marked(breaks(text, word)).collect()
}

fn breaks(text: &str, word: bool) -> Marks {
    let mut clusters = vec![false; text.len() + 1];
    for (offset, cluster) in text.grapheme_indices(true) {
        clusters[offset + cluster.len()] = true;
    }
    let mut offsets = vec![false; text.len() + 1];
    for (offset, _) in unicode_linebreak::linebreaks(text) {
        offsets[offset] = clusters[offset];
    }
    numeric_context_breaks(text, &clusters, &mut offsets);
    if word {
        word_punctuation_breaks(text, &clusters, &mut offsets);
    }
    offsets
}

/// Word and PowerPoint break a line after a hyphen or a dash, even before a digit, and neither
/// before a dash nor after any other ASCII punctuation mark.
fn word_punctuation_breaks(text: &str, clusters: &Marks, offsets: &mut Marks) {
    let dash = |character| matches!(character, '-' | '\u{2013}' | '\u{2014}');
    let mut previous: Option<char> = None;
    for (offset, character) in text.char_indices() {
        if let Some(previous) = previous
            && !previous.is_whitespace()
            && !character.is_whitespace()
        {
            if dash(previous) && !dash(character) {
                offsets[offset] |= clusters[offset];
            } else if previous.is_ascii_punctuation() || dash(character) {
                offsets[offset] = false;
            }
        }
        previous = Some(character);
    }
}

/// Brackets bind to numeric prefixes/suffixes only in numeric expressions. The
/// pair-table breaker conservatively suppresses those boundaries even outside
/// numeric context; restore the contextual opportunities.
fn numeric_context_breaks(text: &str, clusters: &Marks, offsets: &mut Marks) {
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
            && clusters[offset]
        {
            offsets[offset] = true;
        }
        if matches!(class, BreakClass::Prefix | BreakClass::Postfix)
            && matches!(
                previous,
                Some(BreakClass::ClosePunctuation | BreakClass::CloseParenthesis)
            )
            && !closed_number
            && clusters[offset]
        {
            offsets[offset] = true;
        }
        if class == BreakClass::OpenPunctuation
            && matches!(previous, Some(BreakClass::Prefix | BreakClass::Postfix))
            && !text[offset + character.len_utf8()..]
                .chars()
                .next()
                .is_some_and(|next| break_property(next as u32) == BreakClass::Numeric)
            && clusters[offset]
        {
            offsets[offset] = true;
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
    let mut offsets = breaks(&text, word);
    for (offset, character) in text.char_indices() {
        if matches!(character, '\n' | '\t') && offset > 0 {
            offsets[offset] = true;
        }
        if matches!(character, ' ' | '\n' | '\t') {
            offsets[offset + character.len_utf8()] = true;
        }
    }
    offsets[text.len()] = true;
    let mut start = 0;
    marked(offsets)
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
    let mut current = FilledLine::default();
    let mut follows_break = false;
    let mut groups: std::collections::VecDeque<_> = groups(
        runs,
        options.word_exact_baseline || options.whole_point_baseline,
    )
    .into();
    while let Some(mut group) = groups.pop_front() {
        let text = join(&group);
        if text == "\n" {
            follows_break = true;
            flush(&mut current, &mut lines, LineBreak::Hard, true);
            continue;
        }
        follows_break = false;
        if text == "\t" {
            // One that merely indents the source is no more than a space there.
            if !group[0].synthetic_tab && !group[0].preserve_space && current.is_blank() {
                continue;
            }
            let mut tab = group[0].with_text("    ");
            tab.synthetic_tab = true;
            let column = options.tab_origin
                + options.frame(lines.len()).x
                + measure(&current.runs, measurer, options.layout_kerning)?;
            let count = aligned_groups(&groups);
            match alignment(&groups, count, column, options, measurer)? {
                Some(true) => {
                    for run in std::iter::once(tab).chain(groups.drain(..count).flatten()) {
                        current.push(run, measurer, options.layout_kerning)?;
                    }
                    continue;
                }
                // Word takes the tab to the next line with the only word after it.
                Some(false) if count == 1 && !current.is_blank() => {
                    flush(&mut current, &mut lines, LineBreak::Soft, false);
                }
                _ => {}
            }
            group = vec![tab];
        }
        if options.no_wrap {
            for run in group {
                current.push(run, measurer, options.layout_kerning)?;
            }
            continue;
        }
        while !group.is_empty() {
            let width = options.frame(lines.len()).width;
            let text = join(&group);
            let whitespace = text.trim().is_empty();
            let preserved = group.iter().any(|run| run.preserve_space);
            let length = current.runs.len();
            let is_begun = !current.is_blank();
            for run in &group {
                current.push(run.clone(), measurer, options.layout_kerning)?;
            }
            if (!whitespace || preserved)
                && is_begun
                && current.width(measurer, options.layout_kerning)? > width
            {
                let with = trim(current.runs.clone());
                current.truncate(length);
                if !narrows(&trim(current.runs.clone()), &with, width, options, measurer)? {
                    flush(&mut current, &mut lines, LineBreak::Soft, false);
                    continue;
                }
            } else {
                current.truncate(length);
            }
            if (!whitespace || preserved)
                && measure(&group, measurer, options.layout_kerning)? > width
            {
                // A word is not divided beside an object, and is taken to the next piece.
                if lines.len() < options.pieces.len()
                    && current.is_blank()
                    && measure(&trim(group.clone()), measurer, options.layout_kerning)? > width
                {
                    flush(&mut current, &mut lines, LineBreak::Soft, true);
                    continue;
                }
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
                for run in slice(&group, 0, end) {
                    current.push(run, measurer, options.layout_kerning)?;
                }
                group = slice(&group, end, text.len());
                if !group.is_empty() {
                    flush(&mut current, &mut lines, LineBreak::Soft, false);
                }
                continue;
            }
            if current.runs.is_empty() && whitespace && !preserved && !group[0].synthetic_tab {
                break;
            }
            for run in group.drain(..) {
                current.push(run, measurer, options.layout_kerning)?;
            }
        }
    }
    // A break at the end begins one more line, as it does in Word and PowerPoint.
    flush(&mut current, &mut lines, LineBreak::Final, follows_break);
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
    let stop = super::placement::stop_after(stops, options.tab_interval, column);
    if stop.alignment != super::TabAlignment::Right {
        return Ok(None);
    }
    let text: Vec<_> = groups.iter().take(count).flatten().cloned().collect();
    let width = measure(&trim(text), measurer, options.layout_kerning)?;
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
    current: &mut FilledLine,
    lines: &mut Vec<WrappedLine>,
    line_break: LineBreak,
    force: bool,
) {
    let runs = trim(current.take());
    if !runs.is_empty() || force {
        lines.push(WrappedLine { runs, line_break });
    }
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
