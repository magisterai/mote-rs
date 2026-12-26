use crate::{
    drawings::curves,
    layout::{
        LayoutError, PageOperation, PaintedPath, PathPaint, TextPage,
        drawing_text::{self, FittedText},
        drawings::geometry,
    },
    measurement::TextMeasurer,
    model::{Document, Element, Properties},
    presentation::Theme,
    properties::{number, object, text},
};

pub(crate) fn fit(
    document: &Document,
    element: &Element,
    theme: &Theme,
    measurer: &mut TextMeasurer<'_>,
) -> Result<FittedText, LayoutError> {
    let attributes = crate::drawings::text_attributes(&element.attributes);
    let paragraphs = crate::presentation::text::resolve(
        document,
        &element.children,
        &attributes,
        theme,
        crate::presentation::text::TextDefaults::Resolved,
    )?;
    let bounds = geometry::text_rectangle(&element.attributes);
    drawing_text::fit(&paragraphs, bounds, &attributes, measurer)
}
/// Places a shape and returns whether its frame cuts off its text.
pub(super) fn place(
    document: &Document,
    element: &Element,
    theme: &Theme,
    measurer: &mut TextMeasurer<'_>,
    page: &mut TextPage,
) -> Result<bool, LayoutError> {
    let bounds = geometry::rectangle(&element.attributes);
    if bounds[2] <= 0.0 || bounds[3] <= 0.0 {
        return Ok(false);
    }
    page.operations.extend(
        geometry::shape(&element.attributes)
            .into_iter()
            .map(PageOperation::Path),
    );
    let fitted = fit(document, element, theme, measurer)?;
    let rotation =
        (number(&element.attributes, "rotation").unwrap_or(0.0) * 60000.0).round() / 60000.0;
    if rotation != 0.0 {
        page.operations.push(PageOperation::PushRotation {
            degrees: rotation,
            center: [bounds[0] + bounds[2] / 2.0, bounds[1] + bounds[3] / 2.0],
        });
    }
    let cut_off = fitted.is_cut_off();
    page.append_content(fitted.page);
    if rotation != 0.0 {
        page.operations.push(PageOperation::PopRotation);
    }
    Ok(cut_off)
}
pub(in crate::layout) fn connector(attributes: &Properties) -> Vec<PageOperation> {
    let endpoint = |name| {
        let fields = object(attributes, name);
        ["x", "y"].map(|field| geometry::points(fields.and_then(|fields| fields.get(field)), 0.0))
    };
    let start = endpoint("from");
    let end = endpoint("to");
    if start == end {
        return Vec::new();
    }
    let mut border = object(attributes, "border").cloned().unwrap_or_default();
    for name in ["opacity", "cap"] {
        if let Some(value) = attributes.get(name) {
            border.entry(name.into()).or_insert_with(|| value.clone());
        }
    }
    let Some(stroke) = geometry::stroke(&border) else {
        return Vec::new();
    };
    let mut markers = Vec::new();
    // The distances short of the start and of the end at which the line stops.
    let mut insets = [0.0; 2];
    if let Some(arrow) = object(attributes, "arrow") {
        for (index, prefix, tip, other) in [(1, "end", end, start), (0, "start", start, end)] {
            let sizes = [format!("{prefix}_size"), "size".into()];
            let lengths = [format!("{prefix}_length"), "length".into()];
            let head = Head {
                kind: text(arrow, prefix),
                width: MarkerSize::of(arrow, &sizes),
                length: MarkerSize::of(arrow, &[lengths, sizes].concat()),
                unit: stroke.width.max(Head::THINNEST_LINE),
            };
            insets[index] = head.inset(stroke.paint.alpha == u8::MAX);
            markers.extend(head.path(tip, other, stroke.paint.clone()));
        }
    }
    let length = (end[0] - start[0]).hypot(end[1] - start[1]);
    let along = |distance: f64| {
        [
            start[0] + (end[0] - start[0]) * distance / length,
            start[1] + (end[1] - start[1]) * distance / length,
        ]
    };
    let mut output = Vec::new();
    if insets[0] + insets[1] < length {
        output.push(PageOperation::Path(PaintedPath {
            points: vec![along(insets[0]), along(length - insets[1])],
            further: Vec::new(),
            closed: false,
            fill: None,
            stroke: Some(stroke.clone()),
        }));
    }
    output.extend(markers.into_iter().map(PageOperation::Path));
    output
}
/// The size of an arrowhead in one direction, of which Office knows three.
#[derive(Clone, Copy)]
enum MarkerSize {
    Small,
    Medium,
    Large,
}
impl MarkerSize {
    /// Reads the first of the names that is stated.
    fn of(attributes: &Properties, names: &[String]) -> Self {
        let stated = names
            .iter()
            .map(|name| text(attributes, name))
            .find(|value| !value.is_empty());
        match stated.as_deref() {
            Some("small" | "sm") => Self::Small,
            Some("large" | "lg") => Self::Large,
            _ => Self::Medium,
        }
    }
    /// The length or the width of the head, in units of the head.
    fn extent(self) -> f64 {
        match self {
            Self::Small => 2.0,
            Self::Medium => 3.0,
            Self::Large => 5.0,
        }
    }
    /// The distance of the notch of a stealth head of this length from its tip.
    fn notch(self) -> f64 {
        match self {
            Self::Small => 1.0,
            Self::Medium => 2.0,
            Self::Large => 3.0,
        }
    }
}
/// The head at one end of a line, with the measures of PowerPoint and Word.
struct Head {
    kind: String,
    width: MarkerSize,
    length: MarkerSize,
    /// The width of the line, or that of the thinnest line with a smaller head.
    unit: f64,
}
impl Head {
    /// The heads of lines that are thinner than this, in points, are no smaller.
    const THINNEST_LINE: f64 = 2.0;
    /// Returns how far short of its end the line stops. It ends within a triangle
    /// and at the notch of a stealth head, so that the narrowing head does not
    /// lie over the full width of the line; an oval or a diamond is centred on
    /// the end and covers it. A translucent line ends at the base of a triangle,
    /// where it does not show through.
    fn inset(&self, opaque: bool) -> f64 {
        let overlap = if opaque { 0.5 } else { 0.0 };
        self.unit
            * match self.kind.as_str() {
                "triangle" => self.length.extent() - overlap,
                "stealth" => self.length.notch(),
                _ => 0.0,
            }
    }
    /// Returns the outline of the head at `tip` of the line that comes from `other`.
    fn path(&self, tip: [f64; 2], other: [f64; 2], paint: PathPaint) -> Option<PaintedPath> {
        if self.kind.is_empty() || self.kind == "none" {
            return None;
        }
        let line = (tip[0] - other[0]).hypot(tip[1] - other[1]);
        let direction = [(tip[0] - other[0]) / line, (tip[1] - other[1]) / line];
        // The point that lies `back` from the tip and `aside` from the line.
        let at = |back: f64, aside: f64| {
            [
                tip[0] - direction[0] * back - direction[1] * aside,
                tip[1] - direction[1] * back + direction[0] * aside,
            ]
        };
        let length = self.length.extent() * self.unit;
        let side = self.width.extent() * self.unit / 2.0;
        let points = match self.kind.as_str() {
            "oval" => {
                let turn = std::f64::consts::TAU;
                let pieces = curves::of_arc(side.max(length / 2.0), turn);
                (0..pieces)
                    .map(|index| {
                        let (sine, cosine) = (index as f64 * turn / pieces as f64).sin_cos();
                        at(-cosine * length / 2.0, sine * side)
                    })
                    .collect()
            }
            "diamond" => vec![
                at(-length / 2.0, 0.0),
                at(0.0, side),
                at(length / 2.0, 0.0),
                at(0.0, -side),
            ],
            "stealth" => vec![
                tip,
                at(length, side),
                at(self.length.notch() * self.unit, 0.0),
                at(length, -side),
            ],
            _ => vec![tip, at(length, side), at(length, -side)],
        };
        Some(PaintedPath {
            points,
            further: Vec::new(),
            closed: true,
            fill: Some(paint),
            stroke: None,
        })
    }
}
