//! Sets the lines of a text about the objects beside it.
//!
//! A row is what one line of a text takes of a column. An object within the column parts it into
//! pieces, which are filled one after another and make one line together, so that the flow of
//! the lines through the pages knows nothing of them. How far a row reaches follows from its
//! height on the page, and that from the rows above it. The rows are therefore set time and
//! again, until they stand where they were set for.
use super::{
    LayoutError, LineFrame, LinePlacement, ParagraphText, TextLine, TextRun,
    paragraphs::{LineFrames, RowBox, line_options},
    placement::item_start,
};
use crate::{
    drawings::wrap::{Around, DISTANCE, Silhouette},
    measurement::TextMeasurer,
};

/// The least width in points that Word fills beside an object, if the next word fits into it.
const LEAST_WIDTH: f64 = 18.0;
/// How far a row may reach into an object without giving way, which absorbs rounding.
const TOUCH: f64 = 0.05;
/// The step by which a row seeks room along an outline.
const STEP: f64 = 1.0;
/// More than any paragraph needs, of which each narrow row may take one.
const PASSES: usize = 400;

/// An object about which the text of a page runs.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Obstacle {
    pub page: usize,
    /// The corner and the size of its room upon the page.
    pub room: [f64; 4],
    pub around: Around,
    pub outline: Option<Silhouette>,
    /// Whether the text before the object gives way as well: to one that has a place on its page,
    /// or that reaches from its column into the one before.
    pub reaches_back: bool,
    pub has_place: bool,
    /// Whether the object stands higher than its paragraph, and moves with that.
    pub is_above: bool,
}

impl Obstacle {
    /// The part of a row that the object and the distance about it take.
    fn taken(&self, top: f64, bottom: f64, column: [f64; 2]) -> Option<[f64; 2]> {
        let [left, upper, width, height] = self.room;
        if bottom <= upper + TOUCH || top >= upper + height - TOUCH {
            return None;
        }
        let right = left + width;
        let [first, last] = match (self.around, &self.outline) {
            (Around::TopAndBottom, _) => {
                let is_beside = right <= column[0] || left >= column[1];
                return (!is_beside).then_some(column);
            }
            (Around::Tight, Some(outline)) => {
                let [first, last] = outline.between(top - upper, bottom - upper)?;
                [left + first, left + last]
            }
            _ => [left, right],
        };
        Some([first - DISTANCE, last + DISTANCE])
    }
}

/// The objects about which the text of a document runs.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Obstacles {
    /// Those with a place that the last pass has met, which the text before them cannot know of.
    expected: Vec<Obstacle>,
    met: Vec<Obstacle>,
    /// Whether an object stays on the page where it is expected, although the text that gives way
    /// to it has moved the place at which it is stated to the next. It would otherwise come and
    /// go between the two.
    is_bound: bool,
}

impl Obstacles {
    pub fn expecting(expected: &[Obstacle], is_bound: bool) -> Self {
        Self {
            expected: expected.to_vec(),
            met: Vec::new(),
            is_bound,
        }
    }
    /// The page of the next object that has a place, if it is stated on the page `met`.
    pub fn page_of_next(&self, met: usize) -> usize {
        let index = self
            .met
            .iter()
            .filter(|obstacle| obstacle.has_place)
            .count();
        let mut expected = self.expected.iter().filter(|obstacle| obstacle.has_place);
        let expected = expected.nth(index).filter(|_| self.is_bound);
        expected.map_or(met, |expected| expected.page.min(met))
    }
    /// Those of which the text before them is to know in the next pass. One without a place moves
    /// with the text that would give way to it, and is given up if it does not come to rest.
    pub fn reaching_back(self) -> Vec<Obstacle> {
        let is_bound = self.is_bound;
        let met = self.met.into_iter();
        // The first pass knows of none that is fixed, and so not yet where the paragraphs stand.
        let knows_all =
            !self.expected.is_empty() || !met.clone().any(|obstacle| obstacle.has_place);
        met.filter(|obstacle| {
            obstacle.has_place
                || obstacle.is_above && knows_all
                || obstacle.reaches_back && !obstacle.is_above && !is_bound
        })
        .collect()
    }
    /// Where the next object that stands higher than its paragraph was before the text there gave
    /// way to it. As in Word it stays at that height, although its paragraph then goes down. It is
    /// never on a page after the one on which its paragraph is met.
    pub fn held(&self, met: usize) -> Option<&Obstacle> {
        let index = self.met.iter().filter(|obstacle| obstacle.is_above).count();
        let mut held = self.expected.iter().filter(|obstacle| obstacle.is_above);
        held.nth(index).filter(|held| held.page <= met)
    }
    pub fn add(&mut self, obstacle: Obstacle) {
        self.met.push(obstacle);
    }
    pub fn count(&self) -> usize {
        self.met.len()
    }
    pub fn truncate(&mut self, count: usize) {
        self.met.truncate(count);
    }
    fn all(&self) -> impl Iterator<Item = &Obstacle> {
        self.expected.iter().chain(&self.met)
    }
    /// Whether an object stands on a page or on one after it.
    pub fn is_ahead(&self, page: usize) -> bool {
        self.all().any(|obstacle| obstacle.page >= page)
    }

    /// The pieces of a row between two heights that a text can fill.
    fn pieces(&self, page: usize, [top, bottom]: [f64; 2], column: [f64; 2]) -> Vec<[f64; 2]> {
        let mut pieces = vec![column];
        for obstacle in self.all().filter(|obstacle| obstacle.page == page) {
            let Some([first, last]) = obstacle.taken(top, bottom, column) else {
                continue;
            };
            pieces = pieces
                .into_iter()
                .flat_map(|[left, right]| [[left, right.min(first)], [left.max(last), right]])
                .filter(|[left, right]| left < right)
                .collect();
            pieces.dedup();
        }
        if pieces != [column] {
            pieces.retain(|[left, right]| right - left >= LEAST_WIDTH);
        }
        pieces
    }

    /// The first height from `top` on at which something of a size stands beside the objects, and
    /// the piece of its row.
    pub fn room_for(
        &self,
        page: usize,
        top: f64,
        [width, height]: [f64; 2],
        column: [f64; 2],
    ) -> (f64, [f64; 2]) {
        let width = width.min(column[1] - column[0]);
        let seek = |top: f64| {
            let pieces = self.pieces(page, [top, top + height], column);
            let fits = |piece: &[f64; 2]| piece[1] - piece[0] >= width - TOUCH;
            pieces.into_iter().find(fits)
        };
        let mut present = top;
        loop {
            if let Some(piece) = seek(present) {
                return (present, piece);
            }
            present += STEP;
            // Below the last object every row is whole.
            let edges = self.all().filter(|obstacle| obstacle.page == page);
            let lowest = edges.map(|obstacle| obstacle.room[1] + obstacle.room[3]);
            let lowest = lowest.fold(top, f64::max);
            if present >= lowest {
                return (lowest, column);
            }
        }
    }

    /// The height at which the line of an empty paragraph stands.
    pub fn line_top(&self, page: usize, top: f64, height: f64, column: [f64; 2]) -> f64 {
        self.room_for(page, top, [LEAST_WIDTH, height], column).0
    }

    /// The row that a line takes from `top` on, whose first word needs at least a width.
    fn row(&self, page: usize, top: f64, [least, height]: [f64; 2], column: [f64; 2]) -> Row {
        let (at, _) = self.room_for(page, top, [least, height], column);
        let pieces = self.pieces(page, [at, at + height], column);
        Row {
            skip: at - top,
            pieces: if pieces.is_empty() {
                vec![column]
            } else {
                pieces
            },
        }
    }
}

/// The pieces of a row by their ends, measured from the column, below a skipped height.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    skip: f64,
    pieces: Vec<[f64; 2]>,
}

/// What a paragraph was set from.
#[derive(Clone)]
pub(super) struct Source {
    pub runs: Vec<TextRun>,
    pub width: f64,
    /// The room for the bullet or the number before the text, and the width of that.
    pub marker: Option<[f64; 2]>,
}

/// One line of a paragraph and the frame that it was set in, from the column.
struct Piece {
    frame: LineFrame,
    row: usize,
    ends: [f64; 2],
}

/// Sets a paragraph about the objects, where `place` tells how its lines flow from page to page.
pub(super) fn set(
    paragraph: &ParagraphText,
    source: &Source,
    obstacles: &Obstacles,
    column_left: impl Fn(usize) -> f64,
    measurer: &mut TextMeasurer<'_>,
    mut place: impl FnMut(&ParagraphText) -> Result<Vec<LinePlacement>, LayoutError>,
) -> Result<Option<ParagraphText>, LayoutError> {
    let whole = Row {
        skip: 0.0,
        pieces: vec![[0.0, source.width]],
    };
    let mut rows: Vec<Row> = Vec::new();
    // What the first word of a row needs, where that has been found not to fit.
    let mut needed: Vec<f64> = Vec::new();
    let mut text = paragraph.clone();
    // A line that an object sends to the next page finds none there, and would fit the page above
    // again. It stays on the later one.
    let mut not_before: Vec<(usize, usize)> = Vec::new();
    let mut seen: Vec<Vec<Row>> = Vec::new();
    let mut stood: Vec<(usize, usize)> = Vec::new();
    for _ in 0..PASSES {
        text.not_before.clone_from(&not_before);
        let placed = place(&text)?;
        let wanted: Vec<_> = placed
            .iter()
            .map(|line| {
                let left = column_left(line.column_index);
                let skip = rows.get(line.line_index).map_or(0.0, |row| row.skip);
                // The space that a line spacing adds may lie beside an object.
                let trailing = text.lines[line.line_index].trailing_space;
                let column = [left, left + source.width];
                let least = needed.get(line.line_index).copied();
                let size = [least.unwrap_or(LEAST_WIDTH), line.height - skip - trailing];
                let mut row = obstacles.row(line.page_number, line.top, size, column);
                for end in row.pieces.iter_mut().flatten() {
                    *end -= left;
                }
                row
            })
            .collect();
        let is_as_set = (0..wanted.len().max(rows.len())).all(|index| {
            let [set, wanted] = [&rows, &wanted].map(|rows| rows.get(index).unwrap_or(&whole));
            is_near(set, wanted)
        });
        if is_as_set {
            return Ok((!rows.is_empty()).then_some(text));
        }
        let areas: Vec<_> = placed
            .iter()
            .map(|line| (line.page_number, line.column_index))
            .collect();
        if seen.contains(&wanted)
            && let Some(line) =
                (0..areas.len().min(stood.len())).find(|line| areas[*line] != stood[*line])
        {
            not_before.resize(not_before.len().max(line + 1), (0, 0));
            not_before[line] = areas[line].max(stood[line]);
            seen.clear();
        }
        stood = areas;
        seen.push(wanted.clone());
        rows = wanted;
        text = match arranged(paragraph, source, &rows, measurer)? {
            Arranged::Text(text) => *text,
            Arranged::Refused(row) => {
                // The indents may leave less of a piece, which no other row of its width helps.
                let widths = rows[row].pieces.iter().map(|[left, right]| right - left);
                let width = widths.fold(0.0, f64::max);
                needed.resize(needed.len().max(row + 1), LEAST_WIDTH);
                needed[row] = width + 0.1;
                // The rows above stand, and this one is sought anew.
                rows.truncate(row);
                match arranged(paragraph, source, &rows, measurer)? {
                    Arranged::Text(text) => *text,
                    Arranged::Refused(_) => unreachable!("the rows above hold a word each"),
                }
            }
        };
    }
    Ok(Some(text))
}

fn is_near(first: &Row, second: &Row) -> bool {
    let near = |first: f64, second: f64| (first - second).abs() < TOUCH;
    near(first.skip, second.skip)
        && first.pieces.len() == second.pieces.len()
        && first
            .pieces
            .iter()
            .flatten()
            .zip(second.pieces.iter().flatten())
            .all(|(first, second)| near(*first, *second))
}

/// A paragraph about the objects, or the first row that is too narrow for the next word.
enum Arranged {
    Text(Box<ParagraphText>),
    Refused(usize),
}

/// Breaks the text of a paragraph into lines that fill the rows, and whole ones below them.
fn arranged(
    paragraph: &ParagraphText,
    source: &Source,
    rows: &[Row],
    measurer: &mut TextMeasurer<'_>,
) -> Result<Arranged, LayoutError> {
    let style = &paragraph.style;
    let mut pieces = Vec::new();
    let mut marker_shift = 0.0;
    for (index, row) in rows.iter().enumerate() {
        for (place, [left, right]) in row.pieces.iter().enumerate() {
            let frames = LineFrames::within(style, source.width);
            let own = if index == 0 && place == 0 {
                frames.first
            } else {
                frames.continuation
            };
            // An indent is measured from the column, and is none beside an object beyond it.
            let mut start = frames.continuation.x.max(*left);
            if index == 0 && place == 0 {
                start = (start + style.first_line).max(*left);
                (start, marker_shift) = match source.marker {
                    Some([hanging, width]) if *left > style.indent_left - hanging => (
                        item_start(style, left + width),
                        left + hanging - style.indent_left,
                    ),
                    _ => (start, 0.0),
                };
            }
            let end = (own.x + own.width).min(*right);
            let frame = LineFrame {
                x: start,
                width: end - start,
            };
            pieces.push(Piece {
                frame,
                row: index,
                ends: [*left, *right],
            });
        }
    }
    let mut options = line_options(style, source.width);
    options.pieces = pieces
        .iter()
        .map(|piece| LineFrame {
            x: piece.frame.x - options.tab_origin,
            width: piece.frame.width.max(1.0),
        })
        .collect();
    let lines = if paragraph.is_empty {
        paragraph.lines.clone()
    } else {
        super::plan_text(&source.runs, &options, measurer)?
    };
    // A bullet and the indent of a first line stand before the text, and go with it to the next
    // piece.
    if lines.len() > 1
        && lines[0].is_blank()
        && let Some([_, _, ..]) = rows.first().map(|row| &row.pieces[..])
    {
        let mut rows = rows.to_vec();
        rows[0].pieces.remove(0);
        return arranged(paragraph, source, &rows, measurer);
    }
    let origin = options.tab_origin;
    let mut joined: Vec<(usize, TextLine)> = Vec::new();
    let mut used: Vec<(usize, [f64; 2])> = Vec::new();
    for (index, mut line) in lines.into_iter().enumerate() {
        if !paragraph.is_empty {
            line.translate(origin, 0.0);
        }
        let row = pieces.get(index).map_or_else(
            || rows.len() + index.saturating_sub(pieces.len()),
            |piece| piece.row,
        );
        if let Some(ends) = pieces.get(index).map(|piece| piece.ends)
            && (!line.is_blank() || paragraph.is_empty)
        {
            used.push((row, ends));
        }
        match joined.last_mut() {
            Some((last, above)) if *last == row => join(above, line),
            _ => joined.push((row, line)),
        }
    }
    if let Some((row, _)) = joined
        .iter()
        .find(|(row, line)| *row < rows.len() && !paragraph.is_empty && line.is_blank())
    {
        return Ok(Arranged::Refused(*row));
    }
    let mut output = paragraph.clone();
    output.marker_shift = marker_shift;
    output.rows = rows
        .iter()
        .enumerate()
        .take(joined.len())
        .map(|(index, row)| RowBox {
            skip: row.skip,
            pieces: used
                .iter()
                .filter(|(row, _)| *row == index)
                .map(|(_, ends)| *ends)
                .collect(),
        })
        .collect();
    output.lines = joined.into_iter().map(|(_, line)| line).collect();
    if !paragraph.is_empty {
        output.add_border_room();
    }
    for (line, row) in output.lines.iter_mut().zip(rows) {
        line.translate(0.0, row.skip);
        line.height += row.skip;
    }
    Ok(Arranged::Text(output.into()))
}

/// Joins two pieces of a row, whose letters stand on one baseline.
fn join(first: &mut TextLine, mut second: TextLine) {
    if first.is_blank() {
        *first = second;
        return;
    }
    if second.is_blank() {
        first.line_break = second.line_break;
        return;
    }
    let baseline = first.baseline.max(second.baseline);
    let below = (first.height - first.baseline).max(second.height - second.baseline);
    let trailing = if first.height - first.baseline >= second.height - second.baseline {
        first.trailing_space
    } else {
        second.trailing_space
    };
    let lowered = baseline - first.baseline;
    first.translate(0.0, lowered);
    let lowered = baseline - second.baseline;
    second.translate(0.0, lowered);
    first.height = baseline + below;
    first.trailing_space = trailing;
    first.width = second.x + second.width - first.x;
    first.line_break = second.line_break;
    first.further_pieces.push(second.fragments[0].x);
    first.further_pieces.append(&mut second.further_pieces);
    first.fragments.append(&mut second.fragments);
    first.highlights.append(&mut second.highlights);
    first.decorations.append(&mut second.decorations);
}
