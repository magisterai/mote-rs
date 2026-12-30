use super::{
    Alignment, LayoutError, LineBreak, ParagraphStyle, TabAlignment, TabStop, TextRun, wrapping,
};
use crate::measurement::TextMeasurer;
use unicode_script::{Script, UnicodeScript};

pub(super) struct PlacedRun {
    pub run: TextRun,
    pub x: f64,
    pub width: f64,
    pub advance: f64,
}

/// The horizontal frame of one wrapped line: its measure, its start and the
/// rules that distribute the runs within it.
pub(super) struct LineFrame<'a> {
    pub width: f64,
    pub origin: f64,
    pub alignment: Alignment,
    pub line_break: LineBreak,
    pub kerning: bool,
    /// Whether the spaces of a justified line may be narrower than they are.
    pub narrowed: bool,
    pub tab_stops: Option<&'a [TabStop]>,
    pub tab_origin: f64,
    /// The distance between the stops behind the stated ones.
    pub tab_interval: f64,
}

/// Fragments of runs, each marked when justification may stretch the gap after it.
type Fragments = Vec<(TextRun, bool)>;

pub(super) fn place(
    runs: &[TextRun],
    frame: &LineFrame<'_>,
    measurer: &mut TextMeasurer<'_>,
) -> Result<(f64, f64, Vec<PlacedRun>), LayoutError> {
    let &LineFrame {
        width,
        origin,
        alignment,
        line_break,
        kerning,
        narrowed,
        tab_stops,
        ..
    } = frame;
    let text = wrapping::join(runs);
    let mut gaps = Vec::new();
    // The last line keeps its spaces unless it is wider than its frame.
    let fitted = alignment == Alignment::Justify
        && (line_break == LineBreak::Soft
            || narrowed && wrapping::measure(runs, measurer, kerning)? > width);
    if fitted {
        let start = text.len() - text.trim_start_matches(' ').len();
        let end = text.trim_end_matches(' ').len();
        for (offset, character) in text.char_indices() {
            if character == ' ' && offset >= start && offset < end {
                gaps.push(offset + 1);
            }
        }
        gaps.retain(|offset| gap_allowed(runs, *offset));
        if gaps.is_empty() {
            for offset in wrapping::break_offsets(&text, false) {
                if offset == 0 || offset == text.len() {
                    continue;
                }
                let left = text[..offset].chars().next_back().unwrap();
                let right = text[offset..].chars().next().unwrap();
                if !left.is_whitespace()
                    && !right.is_whitespace()
                    && !left.is_control()
                    && !right.is_control()
                    && (east_asian(left) || east_asian(right))
                    && gap_allowed(runs, offset)
                {
                    gaps.push(offset);
                }
            }
        }
    }
    let mut position = 0;
    let mut fragments: Fragments = Vec::new();
    for run in runs {
        let mut start = 0;
        for end in gaps
            .iter()
            .copied()
            .filter(|offset| *offset > position && *offset <= position + run.text.len())
            .map(|offset| offset - position)
        {
            fragments.push((run.with_text(&run.text[start..end]), true));
            start = end;
        }
        if start < run.text.len() {
            fragments.push((run.with_text(&run.text[start..]), false));
        }
        position += run.text.len();
    }
    let widths = wrapping::widths(fragments.iter().map(|(run, _)| run), measurer, kerning)?;
    let (fragments, widths) = match tab_stops {
        Some(tab_stops) => resolve_tabs(fragments, widths, frame, tab_stops, measurer)?,
        None => (fragments, widths),
    };
    let natural: f64 = widths.iter().sum();
    let extra = if gaps.is_empty() {
        0.0
    } else {
        let least = if narrowed { f64::NEG_INFINITY } else { 0.0 };
        (width - natural).max(least) / gaps.len() as f64
    };
    let offset = match alignment {
        Alignment::Center => ((width - natural) / 2.0).max(0.0),
        Alignment::Right => (width - natural).max(0.0),
        _ => 0.0,
    };
    let mut cursor = origin + offset;
    let mut total = 0.0;
    let mut placed = Vec::new();
    for ((run, stretch), width) in fragments.into_iter().zip(widths) {
        let advance = width + if stretch { extra } else { 0.0 };
        placed.push(PlacedRun {
            run,
            x: cursor,
            width,
            advance,
        });
        cursor += advance;
        total += advance;
    }
    Ok((origin + offset, total, placed))
}

/// The tab stop to which a tab at a place of the column leads.
pub(super) fn stop_after(tab_stops: &[TabStop], interval: f64, column: f64) -> TabStop {
    let next = tab_stops.iter().find(|stop| stop.position > column + 0.01);
    next.cloned().unwrap_or(TabStop {
        position: ((column / interval).floor() + 1.0) * interval,
        alignment: TabAlignment::Left,
        leader: None,
    })
}

/// The place of the column at which an item begins, behind a marker that ends at
/// the stated place. Its indent is a tab stop beside those of its paragraph, and
/// the default ones follow only where the marker reaches beyond them all.
pub(super) fn item_start(style: &ParagraphStyle, marker_end: f64) -> f64 {
    style
        .tab_stops
        .iter()
        .map(|stop| stop.position)
        .chain([style.indent_left])
        .filter(|position| *position > marker_end + 0.01)
        .min_by(f64::total_cmp)
        .unwrap_or_else(|| stop_after(&[], style.tab_interval, marker_end).position)
}

/// Right, centre and decimal stops align the text that follows, up to the next tab.
fn resolve_tabs(
    fragments: Fragments,
    widths: Vec<f64>,
    frame: &LineFrame<'_>,
    tab_stops: &[TabStop],
    measurer: &mut TextMeasurer<'_>,
) -> Result<(Fragments, Vec<f64>), LayoutError> {
    let &LineFrame {
        origin,
        kerning,
        tab_origin,
        tab_interval,
        ..
    } = frame;
    // A tab in preserved space stands for the four spaces that replace it.
    let is_tab = |run: &TextRun| {
        run.synthetic_tab
            && !run.preserve_space
            && run.fixed_advance.is_none()
            && run.text.trim().is_empty()
    };
    if !fragments.iter().any(|(run, _)| is_tab(run)) {
        return Ok((fragments, widths));
    }
    let mut resolved_fragments = Vec::with_capacity(fragments.len());
    let mut resolved_widths = Vec::with_capacity(widths.len());
    let mut cursor = origin;
    for index in 0..fragments.len() {
        let (run, stretch) = &fragments[index];
        if !is_tab(run) {
            cursor += widths[index];
            resolved_fragments.push((run.clone(), *stretch));
            resolved_widths.push(widths[index]);
            continue;
        }
        let column = cursor + tab_origin;
        let stop = stop_after(tab_stops, tab_interval, column);
        let mut aligned = 0.0;
        for (following, width) in fragments[index + 1..].iter().zip(&widths[index + 1..]) {
            if is_tab(&following.0) {
                break;
            }
            if stop.alignment == TabAlignment::Decimal
                && let Some(point) = following.0.text.find('.')
            {
                aligned += measurer
                    .measure(
                        &following.0.style.measurement,
                        &following.0.text[..point],
                        kerning,
                    )?
                    .measurement
                    .layout_width;
                break;
            }
            aligned += width;
        }
        let target = stop.position - tab_origin;
        let advance = match stop.alignment {
            TabAlignment::Left => target - cursor,
            TabAlignment::Right | TabAlignment::Decimal => target - aligned - cursor,
            TabAlignment::Center => target - aligned / 2.0 - cursor,
        }
        .max(0.0);
        cursor += advance;
        if let Some(leader) = stop.leader {
            let mark = leader.to_string();
            let mark_width = measurer
                .measure(&run.style.measurement, &mark, kerning)?
                .measurement
                .layout_width;
            if mark_width > 0.0 && advance >= mark_width {
                // The page decides where the marks stand within the room.
                let mut marks = run.with_text(&mark);
                marks.synthetic_tab = false;
                marks.leader = Some(mark_width);
                resolved_widths.push(advance);
                resolved_fragments.push((marks, false));
                continue;
            }
        }
        let mut spacer = run.with_text(" ");
        spacer.fixed_advance = Some(advance);
        resolved_widths.push(advance);
        resolved_fragments.push((spacer, false));
    }
    Ok((resolved_fragments, resolved_widths))
}

fn gap_allowed(runs: &[TextRun], offset: usize) -> bool {
    let mut position = 0;
    for run in runs {
        position += run.text.len();
        if offset <= position {
            return !run.preserve_space && !run.synthetic_tab;
        }
    }
    false
}

fn east_asian(character: char) -> bool {
    matches!(
        character.script(),
        Script::Han | Script::Hiragana | Script::Katakana | Script::Hangul | Script::Bopomofo
    )
}
