//! The outline that a shape states for itself: contours in the path notation of
//! SVG, whose coordinates are shares of the width and the height of the frame.
use super::presets::{self, Geometry, Path, Site};
use crate::{
    model::{Properties, Value},
    properties::text,
};
use std::{fmt::Write as _, iter::Peekable, str::CharIndices};

pub(crate) struct Outline {
    contours: Vec<Contour>,
}

struct Contour {
    start: [f64; 2],
    segments: Vec<Segment>,
    closed: bool,
}

/// A segment begins where the one before it ends, and its last point is its end.
enum Segment {
    Line([f64; 2]),
    Quadratic([[f64; 2]; 2]),
    Cubic([[f64; 2]; 3]),
}

impl Segment {
    fn end(&self) -> [f64; 2] {
        match self {
            Self::Line(end) | Self::Quadratic([_, end]) | Self::Cubic([_, _, end]) => *end,
        }
    }
}

impl Outline {
    /// Returns the outline that the evaluated attributes of a shape state.
    pub fn of(attributes: &Properties) -> Option<Self> {
        let Some(Value::String(_)) = attributes.get("outline") else {
            return None;
        };
        Self::parse(&text(attributes, "outline")).ok()
    }

    pub fn parse(source: &str) -> Result<Self, String> {
        let mut contours: Vec<Contour> = Vec::new();
        let mut tokens = Tokens::new(source);
        while let Some(command) = tokens.command()? {
            if command != 'M' && contours.last().is_none_or(|contour| contour.closed) {
                return Err("a contour begins with the command M".into());
            }
            if command == 'Z' {
                if let Some(contour) = contours.last_mut() {
                    contour.closed = true;
                }
                continue;
            }
            let mut first = true;
            // The coordinates of a command may follow one another without a
            // repetition of its letter; those after the first of M are lines.
            while first || tokens.number_follows() {
                let current = contours.last().map(Contour::end).unwrap_or_default();
                let segment = match command {
                    'M' if first => {
                        contours.push(Contour {
                            start: tokens.point()?,
                            segments: Vec::new(),
                            closed: false,
                        });
                        first = false;
                        continue;
                    }
                    'M' | 'L' => Segment::Line(tokens.point()?),
                    'H' => Segment::Line([tokens.number()?, current[1]]),
                    'V' => Segment::Line([current[0], tokens.number()?]),
                    'Q' => Segment::Quadratic([tokens.point()?, tokens.point()?]),
                    'C' => Segment::Cubic([tokens.point()?, tokens.point()?, tokens.point()?]),
                    _ => {
                        return Err(format!(
                            "{command} is not a command; the commands are M, L, H, V, C, Q and Z"
                        ));
                    }
                };
                if let Some(contour) = contours.last_mut() {
                    contour.segments.push(segment);
                }
                first = false;
            }
        }
        if contours.is_empty() {
            return Err("an outline has at least one contour".into());
        }
        if contours.iter().any(|contour| contour.segments.is_empty()) {
            return Err("a contour has at least one line or curve".into());
        }
        Ok(Self { contours })
    }

    /// Returns the geometry within a frame of the stated size. The text has the
    /// whole of the frame.
    pub fn geometry(&self, width: f64, height: f64) -> Geometry {
        let size = [width, height];
        Geometry {
            paths: vec![Path {
                contours: self
                    .contours
                    .iter()
                    .map(|contour| contour.polygon(size))
                    .collect(),
                brightness: Some(0.0),
                stroked: true,
            }],
            sites: self
                .sites()
                .map(|site| Site {
                    facing: facing(site, size),
                    point: scaled(site, size),
                })
                .collect(),
            text: [0.0, 0.0, width, height],
        }
    }

    /// The connection sites: the corners in their order, and after them the
    /// middle of each straight edge, at which a side of the shape is met.
    fn sites(&self) -> impl Iterator<Item = [f64; 2]> {
        self.corners()
            .chain(self.contours.iter().flat_map(Contour::middles))
    }

    /// The points at which the segments meet.
    fn corners(&self) -> impl Iterator<Item = [f64; 2]> {
        self.contours.iter().flat_map(|contour| {
            let ends = contour.segments.iter().map(Segment::end);
            let returns = contour.closed && contour.end() == contour.start;
            std::iter::once(contour.start)
                .chain(ends)
                .take(contour.segments.len() + usize::from(!returns))
        })
    }

    /// Writes the geometry of the shape, whose size is in drawing units. The
    /// place of a connection site is a share of the shape, so that the site
    /// stays on the outline if the shape is given another size.
    pub fn drawingml(&self, size: [i64; 2]) -> String {
        let extents = size.map(|length| length as f64);
        let units = |point| scaled(point, extents).map(|length| length.round() as i64);
        let point = |target: &[f64; 2]| {
            let [x, y] = units(*target);
            format!(r#"<a:pt x="{x}" y="{y}"/>"#)
        };
        let mut guides = String::new();
        let mut sites = String::new();
        for (index, site) in self.sites().enumerate() {
            let [x, y] = units(site);
            let angle = (facing(site, extents) * 60000.0).round() as i64;
            let _ = write!(
                guides,
                r#"<a:gd name="connsiteX{index}" fmla="*/ {x} w {}"/><a:gd name="connsiteY{index}" fmla="*/ {y} h {}"/>"#,
                size[0].max(1),
                size[1].max(1)
            );
            let _ = write!(
                sites,
                r#"<a:cxn ang="{angle}"><a:pos x="connsiteX{index}" y="connsiteY{index}"/></a:cxn>"#
            );
        }
        let mut commands = String::new();
        for contour in &self.contours {
            let _ = write!(commands, "<a:moveTo>{}</a:moveTo>", point(&contour.start));
            for segment in &contour.segments {
                let (name, points) = match segment {
                    Segment::Line(end) => ("lnTo", point(end)),
                    Segment::Quadratic(points) => ("quadBezTo", points.iter().map(point).collect()),
                    Segment::Cubic(points) => ("cubicBezTo", points.iter().map(point).collect()),
                };
                let _ = write!(commands, "<a:{name}>{points}</a:{name}>");
            }
            if contour.closed {
                commands.push_str("<a:close/>");
            }
        }
        let [width, height] = size;
        format!(
            r#"<a:custGeom><a:avLst/><a:gdLst>{guides}</a:gdLst><a:ahLst/><a:cxnLst>{sites}</a:cxnLst><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="{width}" h="{height}">{commands}</a:path></a:pathLst></a:custGeom>"#
        )
    }
}

impl Contour {
    fn end(&self) -> [f64; 2] {
        self.segments.last().map_or(self.start, Segment::end)
    }

    /// The middles of the straight edges, of which the last may return to the
    /// start without being stated.
    fn middles(&self) -> Vec<[f64; 2]> {
        let mut start = self.start;
        let mut middles = Vec::new();
        let returning = Segment::Line(self.start);
        for segment in self
            .segments
            .iter()
            .chain(self.closed.then_some(&returning))
        {
            let end = segment.end();
            if matches!(segment, Segment::Line(_)) && start != end {
                middles.push([0, 1].map(|axis| (start[axis] + end[axis]) / 2.0));
            }
            start = end;
        }
        middles
    }

    /// The contour within a frame, with its curves divided into lines.
    fn polygon(&self, size: [f64; 2]) -> presets::Contour {
        let mut points = vec![scaled(self.start, size)];
        for segment in &self.segments {
            match segment {
                Segment::Line(end) => points.push(scaled(*end, size)),
                Segment::Quadratic([control, end]) => {
                    let start = points[points.len() - 1];
                    let [control, end] = [*control, *end].map(|point| scaled(point, size));
                    // The cubic curve that is equal to the quadratic one.
                    let toward = |point: [f64; 2]| {
                        [0, 1].map(|axis| point[axis] + (control[axis] - point[axis]) * 2.0 / 3.0)
                    };
                    presets::cubic(&mut points, [toward(start), toward(end), end]);
                }
                Segment::Cubic(controls) => {
                    presets::cubic(&mut points, controls.map(|point| scaled(point, size)));
                }
            }
        }
        presets::Contour {
            points,
            closed: self.closed,
        }
    }
}

fn scaled(point: [f64; 2], size: [f64; 2]) -> [f64; 2] {
    [point[0] * size[0], point[1] * size[1]]
}

/// The direction of a site from the centre of the frame, in degrees clockwise
/// from the right.
fn facing(site: [f64; 2], size: [f64; 2]) -> f64 {
    let [across, down] = scaled([site[0] - 0.5, site[1] - 0.5], size);
    down.atan2(across).to_degrees().rem_euclid(360.0)
}

/// The commands and the numbers of an outline, between which spaces and commas
/// may stand.
struct Tokens<'source> {
    source: &'source str,
    characters: Peekable<CharIndices<'source>>,
}

impl<'source> Tokens<'source> {
    fn new(source: &'source str) -> Self {
        Self {
            source,
            characters: source.char_indices().peekable(),
        }
    }

    fn next_character(&mut self) -> Option<char> {
        let separates = |character: char| character.is_whitespace() || character == ',';
        while self
            .characters
            .next_if(|(_, character)| separates(*character))
            .is_some()
        {}
        self.characters.peek().map(|(_, character)| *character)
    }

    fn number_follows(&mut self) -> bool {
        self.next_character()
            .is_some_and(|character| character.is_ascii_digit() || "+-.".contains(character))
    }

    fn command(&mut self) -> Result<Option<char>, String> {
        if self.number_follows() {
            return Err("a number follows a command".into());
        }
        Ok(self.characters.next().map(|(_, character)| character))
    }

    fn point(&mut self) -> Result<[f64; 2], String> {
        Ok([self.number()?, self.number()?])
    }

    fn number(&mut self) -> Result<f64, String> {
        if !self.number_follows() {
            return Err("a command lacks a coordinate".into());
        }
        let start = self.characters.peek().map_or(0, |(offset, _)| *offset);
        let mut end = start;
        let mut previous = None;
        // A sign begins another number, unless it stands first or follows the
        // letter of an exponent; so does a second decimal point.
        let mut fractional = false;
        while let Some((offset, character)) = self.characters.peek().copied() {
            let belongs = match character {
                '+' | '-' => matches!(previous, None | Some('e' | 'E')),
                '.' => !std::mem::replace(&mut fractional, true),
                'e' | 'E' => previous.is_some(),
                _ => character.is_ascii_digit(),
            };
            if !belongs {
                break;
            }
            previous = Some(character);
            end = offset + 1;
            self.characters.next();
        }
        let number = &self.source[start..end];
        number
            .parse()
            .ok()
            .filter(|value: &f64| value.is_finite())
            .ok_or_else(|| format!("{number} is not a number"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(source: &str) -> Vec<Vec<[f64; 2]>> {
        let geometry = Outline::parse(source).unwrap().geometry(100.0, 200.0);
        let contours = &geometry.paths[0].contours;
        contours
            .iter()
            .map(|contour| contour.points.clone())
            .collect()
    }

    fn refusal(source: &str) -> String {
        Outline::parse(source).err().unwrap()
    }

    #[test]
    fn a_coordinate_is_a_share_of_the_frame() {
        let slanted = vec![vec![[0.0, 0.0], [100.0, 0.0], [80.0, 200.0], [0.0, 200.0]]];
        assert_eq!(points("M 0 0 L 1 0 L 0.8 1 L 0 1 Z"), slanted);
        assert_eq!(points("M0,0 1,0 .8,1 0,1Z"), slanted);
        assert_eq!(points("M 0 0 H 1 L 8e-1 1 H 0 Z"), slanted);
        assert_eq!(
            points("M0 0L.5.5M-1-1V+2"),
            [
                [[0.0, 0.0], [50.0, 100.0]],
                [[-100.0, -200.0], [-100.0, 400.0]]
            ]
        );
    }

    #[test]
    fn a_curve_ends_where_it_is_stated_to_end() {
        for source in ["M 0 0 Q 0.5 1 1 0", "M 0 0 C 0.25 0.5 0.75 0.5 1 0"] {
            let points = &points(source)[0];
            assert_eq!(points.first(), Some(&[0.0, 0.0]));
            assert_eq!(points.last(), Some(&[100.0, 0.0]));
        }
        // Half of the height of its control point.
        let lowest = points("M 0 0 Q 0.5 1 1 0")[0]
            .iter()
            .map(|point| point[1])
            .fold(0.0, f64::max);
        assert!((99.98..=100.0).contains(&lowest), "{lowest}");
    }

    #[test]
    fn each_corner_is_a_site_once_and_each_straight_edge_has_one_in_its_middle() {
        let sites = |source: &str| {
            let sites = Outline::parse(source).unwrap().geometry(2.0, 2.0).sites;
            sites
                .iter()
                .map(|site| site.facing.round())
                .collect::<Vec<_>>()
        };
        let square = [225.0, 315.0, 45.0, 135.0, 270.0, 0.0, 90.0, 180.0];
        assert_eq!(sites("M 0 0 L 1 0 L 1 1 L 0 1 Z"), square);
        assert_eq!(sites("M 0 0 L 1 0 L 1 1 L 0 1 L 0 0 Z"), square);
        assert_eq!(sites("M 0 0 C 0 1 1 1 1 0"), [225.0, 315.0]);
        assert_eq!(sites("M 0 0 C 0 1 1 1 1 0 Z"), [225.0, 315.0, 270.0]);
    }

    #[test]
    fn what_is_no_outline_is_refused() {
        assert_eq!(refusal(" "), "an outline has at least one contour");
        assert_eq!(refusal("L 1 1"), "a contour begins with the command M");
        assert_eq!(
            refusal("M 0 0 L 1 1 Z L 1 0"),
            "a contour begins with the command M"
        );
        assert_eq!(refusal("M 0 0"), "a contour has at least one line or curve");
        assert_eq!(refusal("M 0 0 L 1"), "a command lacks a coordinate");
        assert_eq!(refusal("M 0 0 L 1 1 Z 1 0"), "a number follows a command");
        assert!(refusal("M 0 0 l 1 1").starts_with("l is not a command"));
        assert!(refusal("M 0 0 A 1 1 0 0 1 1 1").starts_with("A is not a command"));
        assert_eq!(refusal("M 0 0 L 1 -"), "- is not a number");
    }
}
