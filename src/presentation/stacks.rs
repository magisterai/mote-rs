//! A box of several pieces becomes a group of boxes stacked down its frame.
//!
//! A text frame of a slide holds text alone, and a table, a picture or a chart
//! is an object of its own. A piece is therefore either a run of text flow or a
//! single table, picture or chart.
use super::Theme;
use crate::{
    drawings::{LINE_SPACING_REDUCTION, SCALE},
    measurement::TextMeasurer,
    media::ImageCatalog,
    model::{Content, Document, Element, ElementKind, Properties, Value},
    properties::{object, text},
};

const PIECE_GAP: i64 = 91440;
const LEAST_CHART_HEIGHT: i64 = 914400;
const FRAME_ATTRIBUTES: [&str; 4] = ["fill", "border", "opacity", "shadow"];

/// The measurements a stack requires of its pieces.
pub(super) struct Measures<'deck, 'fonts> {
    pub document: &'deck Document,
    pub theme: &'deck Theme,
    pub measurer: &'deck mut TextMeasurer<'fonts>,
    pub images: &'deck ImageCatalog,
}
impl Measures<'_, '_> {
    /// The height in drawing units that the text of a box requires at the width
    /// of the box.
    fn text_height(&mut self, text_box: &Element) -> Result<i64, String> {
        crate::layout::presentation::prepare_box(self.document, text_box, self.theme, self.measurer)
            .map(|prepared| (prepared.bounds[3] * 12700.0).ceil() as i64)
            .map_err(|error| error.to_string())
    }
    /// Where the lines of a box stand, in points.
    pub fn baselines(&mut self, text_box: &Element) -> Result<Vec<f64>, String> {
        let prepared = crate::layout::presentation::prepare_box(
            self.document,
            text_box,
            self.theme,
            self.measurer,
        )
        .map_err(|error| error.to_string())?;
        let lines = prepared.fitted.page.text_lines();
        Ok(lines.map(|line| line.baseline).collect())
    }
    /// The height of the rows of a table, each as low as its text allows.
    fn table_height(&mut self, table: &Element, width: i64) -> Result<i64, String> {
        let attributes = Properties::from([("position".into(), position([0, 0, width, 1]))]);
        let container = positioned(table, attributes, Vec::new());
        let table =
            super::tables::SlideTable::resolve(self.document, &container, table, self.theme)?;
        crate::layout::presentation::tables::row_heights(
            self.document,
            &table,
            self.theme,
            self.measurer,
        )
        .map(|heights| heights.iter().sum())
        .map_err(|error| error.to_string())
    }
    /// The width and the height of a picture within its crop, where it loads.
    fn picture_size(&self, image: &Element) -> Option<[f64; 2]> {
        let asset = self.images.get(image).ok()?;
        let [width, height] = super::images::Crop::resolve(&image.attributes).dimensions(
            f64::from(asset.natural_width),
            f64::from(asset.natural_height),
        );
        (width > 0.0 && height > 0.0).then_some([width, height])
    }
}

/// Replaces each box of several pieces, at any depth of grouping, by its group.
pub(super) fn elements(
    content: Vec<Content>,
    measures: &mut Measures<'_, '_>,
    warnings: &mut Vec<String>,
) -> Result<Vec<Content>, String> {
    content
        .into_iter()
        .map(|node| match node {
            Content::Element(mut element) if element.kind == ElementKind::Group => {
                element.children =
                    elements(std::mem::take(&mut element.children), measures, warnings)?;
                Ok(Content::Element(element))
            }
            Content::Element(element)
                if element.kind == ElementKind::Box && pieces(&element.children).len() > 1 =>
            {
                stack(&element, measures, warnings).map(Content::from)
            }
            node => Ok(node),
        })
        .collect()
}

fn stands_alone(node: &Content) -> bool {
    matches!(node, Content::Element(element) if matches!(element.kind, ElementKind::Image | ElementKind::Table | ElementKind::Chart))
}

fn is_divider(node: &Content) -> bool {
    matches!(node, Content::Element(element) if element.kind == ElementKind::Divider)
}

fn pieces(children: &[Content]) -> Vec<Vec<Content>> {
    let mut output = Vec::new();
    let mut flow = Vec::new();
    for child in children {
        if stands_alone(child) {
            if !flow.is_empty() {
                output.push(std::mem::take(&mut flow));
            }
            output.push(vec![child.clone()]);
        } else {
            flow.push(child.clone());
        }
    }
    if !flow.is_empty() {
        output.push(flow);
    }
    output
}

fn positioned(source: &Element, attributes: Properties, children: Vec<Content>) -> Element {
    Element {
        source_name: source.source_name.clone(),
        source_location: source.source_location.clone(),
        kind: ElementKind::Box,
        attributes,
        children,
    }
}

pub(crate) fn position(bounds: [i64; 4]) -> Value {
    Value::Object(
        ["x", "y", "width", "height"]
            .into_iter()
            .zip(bounds)
            .map(|(name, value)| (name.into(), Value::Number(value as f64)))
            .collect(),
    )
}

/// The height a piece takes of the frame.
enum Height {
    /// A run of text takes the height of its lines.
    Text(i64),
    /// A picture takes the height its proportion gives at the width of the
    /// frame, and no more than an equal share of the space the text leaves.
    Picture(i64),
    /// A table or a chart takes an equal share of the space left over.
    Share,
}

fn stack(
    element: &Element,
    measures: &mut Measures<'_, '_>,
    warnings: &mut Vec<String>,
) -> Result<Element, String> {
    let [left, top, width, height] = super::box_bounds(&element.attributes)?;
    let name = text(&element.attributes, "name");
    let described = if name.is_empty() {
        "a box of several pieces".to_owned()
    } else {
        format!("box {name:?}")
    };
    let mut text_attributes = element.attributes.clone();
    for name in ["name", "slot", "fit", "animate"]
        .into_iter()
        .chain(FRAME_ATTRIBUTES)
    {
        text_attributes.remove(name);
    }
    // The height of a text piece is the height of its text, so that neither
    // shrinking nor growth has anything to act upon.
    if let Some(Value::Object(fields)) = text_attributes.get_mut("text")
        && ["fit", SCALE, LINE_SPACING_REDUCTION]
            .map(|name| fields.remove(name).is_some())
            .contains(&true)
    {
        warnings.push(format!("{described} ignores text.fit"));
    }
    let margin = |side| {
        object(
            &crate::drawings::text_attributes(&text_attributes),
            "margin",
        )
        .and_then(|margin| super::units(margin.get(side)))
        .unwrap_or(0)
    };
    let margins = margin("top") + margin("bottom");

    let probe = |children: Vec<Content>| {
        let mut attributes = text_attributes.clone();
        attributes.insert("position".into(), position([left, top, width, 12700]));
        let mut fields = object(&attributes, "text").cloned().unwrap_or_default();
        fields.insert("fit".into(), Value::String("resize_shape".into()));
        attributes.insert("text".into(), Value::Object(fields));
        positioned(element, attributes, children)
    };
    let pieces = pieces(&element.children);
    let mut heights = Vec::new();
    for piece in &pieces {
        heights.push(match &piece[0] {
            Content::Element(image) if image.kind == ElementKind::Image => {
                match measures.picture_size(image) {
                    Some(size) => {
                        Height::Picture((width as f64 * size[1] / size[0]).round() as i64)
                    }
                    None => Height::Share,
                }
            }
            node if stands_alone(node) => Height::Share,
            _ => {
                let measured = measures.text_height(&probe(piece.clone()))?;
                Height::Text(measured + margins)
            }
        });
    }
    let unfixed = heights
        .iter()
        .filter(|height| !matches!(height, Height::Text(_)))
        .count() as i64;
    let mut remaining = height
        - PIECE_GAP * (pieces.len() as i64 - 1)
        - heights
            .iter()
            .map(|height| match height {
                Height::Text(height) => *height,
                _ => 0,
            })
            .sum::<i64>();
    let limit = remaining.max(0) / unfixed.max(1);
    for height in &mut heights {
        if let Height::Picture(natural) = height {
            *natural = (*natural).min(limit);
            remaining -= *natural;
        }
    }
    let shares = heights
        .iter()
        .filter(|height| matches!(height, Height::Share))
        .count() as i64;
    let share = remaining.max(0) / shares.max(1);
    // A row of a table requires a line of the text of the box, and a chart
    // the least height at which its plot remains legible.
    let mut required = 1;
    for (piece, height) in pieces.iter().zip(&heights) {
        if let (Content::Element(object), Height::Share) = (&piece[0], height) {
            required = required.max(if object.kind == ElementKind::Table {
                let line = measures.text_height(&probe(vec![Content::Text("A".into())]))?;
                crate::tables::rows(object).len() as i64 * line
            } else {
                LEAST_CHART_HEIGHT
            });
        }
    }
    if remaining < unfixed || (shares > 0 && share < required) {
        warnings.push(format!("{described} exceeds its frame"));
    }

    let mut children = Vec::new();
    let frame: Properties = FRAME_ATTRIBUTES
        .into_iter()
        .filter_map(|name| Some((name.to_owned(), element.attributes.get(name)?.clone())))
        .collect();
    if frame.keys().any(|name| name != "opacity") {
        let mut attributes = frame;
        attributes.insert("kind".into(), Value::String("rect".into()));
        attributes.insert("position".into(), position([left, top, width, height]));
        children.push(Content::Element(
            Element {
                kind: ElementKind::Shape,
                ..positioned(element, attributes, Vec::new())
            }
            .into(),
        ));
    }
    let mut offset = top;
    for (piece, height) in pieces.into_iter().zip(heights) {
        let (mut attributes, height) = match height {
            Height::Text(height) => (text_attributes.clone(), height),
            Height::Picture(height) => {
                let fit = element
                    .attributes
                    .get("fit")
                    .cloned()
                    .unwrap_or_else(|| Value::String("contain".into()));
                (Properties::from([("fit".to_owned(), fit)]), height)
            }
            // The text of a table takes the run formatting of its box.
            Height::Share => (
                match (&piece[0], text_attributes.get("text")) {
                    (Content::Element(table), Some(text)) if table.kind == ElementKind::Table => {
                        Properties::from([("text".to_owned(), text.clone())])
                    }
                    _ => Properties::new(),
                },
                share,
            ),
        };
        if height > 0 {
            attributes.insert("position".into(), position([left, offset, width, height]));
            children.push(Content::Element(
                positioned(element, attributes, piece).into(),
            ));
        }
        offset += height + PIECE_GAP;
    }
    let mut attributes = Properties::new();
    for name in ["name", "animate"] {
        if let Some(value) = element.attributes.get(name) {
            attributes.insert(name.into(), value.clone());
        }
    }
    Ok(Element {
        kind: ElementKind::Group,
        ..positioned(element, attributes, children)
    })
}

fn is_object(node: &Content) -> bool {
    matches!(node, Content::Element(element) if matches!(element.kind, ElementKind::Box | ElementKind::Shape | ElementKind::Line | ElementKind::Group))
}

/// What a page without a body holds in its order: an object at its place, or a
/// piece of the stack.
enum Part {
    Placed(Content),
    Piece(Vec<Content>),
}

/// Stacks what has no place down the area of a page, each piece as high as a
/// document would set it. Objects with a place keep it, and the stack
/// disregards them, so that a run of text continues past them.
pub(super) fn page(
    content: Vec<Content>,
    area: [i64; 4],
    measures: &mut Measures<'_, '_>,
    warnings: &mut Vec<String>,
) -> Result<Vec<Content>, String> {
    let mut parts: Vec<Part> = Vec::new();
    let mut run = None;
    for node in content.into_iter().filter(Content::is_meaningful) {
        let flows = matches!(&node, Content::Element(element) if crate::drawings::flows(element));
        if let Some(picture) = placed_picture(&node, measures) {
            parts.push(Part::Placed(picture));
        } else if is_object(&node) && !flows {
            parts.push(Part::Placed(node));
        } else if flows || stands_alone(&node) || is_divider(&node) {
            parts.push(Part::Piece(vec![node]));
            run = None;
        } else if let Some(Part::Piece(piece)) = run.and_then(|run: usize| parts.get_mut(run)) {
            piece.push(node);
        } else {
            run = Some(parts.len());
            parts.push(Part::Piece(vec![node]));
        }
    }
    let [left, mut top, width, height] = area;
    let bottom = top + height;
    let mut has_title = false;
    let mut output = Vec::new();
    for part in parts {
        let piece = match part {
            Part::Placed(node) => {
                output.push(node);
                continue;
            }
            Part::Piece(mut piece) => {
                part_headings(&mut piece, measures.document);
                piece
            }
        };
        let (object, taken) = match piece.as_slice() {
            [Content::Element(drawing)] if crate::drawings::flows(drawing) => {
                let room = crate::drawings::room(drawing).map(units);
                let offset = [left - room[0], top - room[1]];
                (moved((**drawing).clone(), offset), room[3] - room[1])
            }
            [Content::Element(object)] if stands_alone(&piece[0]) => {
                let [object_width, object_height] = match object.kind {
                    ElementKind::Table => [width, measures.table_height(object, width)?],
                    ElementKind::Chart => {
                        let chart = crate::charts::Chart::from_element(object)
                            .map_err(|error| error.to_string())?;
                        within([chart.width, chart.height], [width, height])
                    }
                    _ => within(
                        picture_frame(&object.attributes, measures.picture_size(object)),
                        [width, height],
                    ),
                };
                let offset = match text(&object.attributes, "alignment").as_str() {
                    "center" => (width - object_width) / 2,
                    "right" => width - object_width,
                    _ => 0,
                };
                let bounds = [left + offset, top, object_width, object_height];
                (boxed(&piece, bounds), object_height)
            }
            [Content::Element(divider)] if is_divider(&piece[0]) => {
                let rule = crate::layout::Divider::of(measures.document, divider);
                let line = rule.line([left, top], width);
                (line, units(rule.width))
            }
            _ => {
                // The box is as high as its text, which nothing cuts off.
                let mut text_box = boxed(&piece, area);
                let taken = fit_height(&mut text_box, [left, top, width], measures)?;
                // A title has a box of its own, and the text stays where it is.
                if !has_title && super::is_heading(&piece[0]) && piece.len() > 1 {
                    let lines = measures.baselines(&text_box)?;
                    let mut title = boxed(&piece[..1], area);
                    fit_height(&mut title, [left, top, width], measures)?;
                    text_box = boxed(&piece[1..], area);
                    let rest = fit_height(&mut text_box, [left, top, width], measures)?;
                    let below = lines.get(measures.baselines(&title)?.len());
                    output.push(Content::Element(title.into()));
                    let own = measures.baselines(&text_box)?;
                    let offset = below.zip(own.first()).map_or(0.0, |(line, own)| line - own);
                    let bounds = position([left, top + units(offset), width, rest]);
                    text_box.attributes.insert("position".into(), bounds);
                }
                has_title |= super::is_heading(&piece[0]);
                (text_box, taken)
            }
        };
        output.push(Content::Element(object.into()));
        top += taken + PIECE_GAP;
    }
    if top - PIECE_GAP > bottom {
        warnings.push("the content of a page exceeds its margins; begin another page with +++, or make it shorter".into());
    }
    Ok(output)
}

/// A picture that states its place, in a box that has it.
fn placed_picture(node: &Content, measures: &Measures<'_, '_>) -> Option<Content> {
    let Content::Element(picture) = node else {
        return None;
    };
    let place = (picture.kind == ElementKind::Image)
        .then(|| crate::drawings::picture_place(&picture.attributes))??;
    let [left, top] = place.map(units);
    let [width, height] = picture_frame(&picture.attributes, measures.picture_size(picture));
    let node = std::slice::from_ref(node);
    Some(Content::Element(
        boxed(node, [left, top, width, height]).into(),
    ))
}

/// Parts a heading from the text below it as far as one piece from another, unless
/// the heading or its style says how far.
fn part_headings(piece: &mut [Content], document: &Document) {
    let states = |properties: &Properties| {
        ["spacing", "spacing_after"]
            .iter()
            .any(|name| properties.contains_key(*name))
    };
    let styles = crate::layout::LayoutStyleResolver::for_drawing_text(document);
    let Some((_, above)) = piece.split_last_mut() else {
        return;
    };
    for node in above {
        let Content::Element(heading) = node else {
            continue;
        };
        if heading.kind != ElementKind::Heading || states(&heading.attributes) {
            continue;
        }
        let level = text(&heading.attributes, "level");
        let own = text(&heading.attributes, "style");
        let name = if own.is_empty() {
            format!("Heading{}", if level.is_empty() { "1" } else { &level })
        } else {
            own
        };
        let is_stated = document.find_style(&name).is_some_and(|(_, style)| {
            states(&style.properties) || object(&style.properties, "paragraph").is_some_and(states)
        });
        let inherited = styles.drawing_paragraph(&Default::default(), &heading.attributes, &name);
        if !is_stated && inherited.spacing_after == 0.0 {
            let gap = Value::Length {
                value: PIECE_GAP as f64 / 12700.0,
                unit: crate::model::Unit::Point,
            };
            heading.attributes.insert("spacing_after".into(), gap);
        }
    }
}

/// Gives a box the height of its text, from a place and at a width.
pub(super) fn fit_height(
    text_box: &mut Element,
    [left, top, width]: [i64; 3],
    measures: &mut Measures<'_, '_>,
) -> Result<i64, String> {
    let mut probe = text_box.clone();
    let bounds = position([left, top, width, 12700]);
    probe.attributes.insert("position".into(), bounds);
    let mut fields = object(&probe.attributes, "text")
        .cloned()
        .unwrap_or_default();
    fields.insert("fit".into(), Value::String("resize_shape".into()));
    probe
        .attributes
        .insert("text".into(), Value::Object(fields));
    let height = measures.text_height(&probe)?;
    let bounds = position([left, top, width, height]);
    text_box.attributes.insert("position".into(), bounds);
    Ok(height)
}

pub(super) fn units(points: f64) -> i64 {
    (points * 12700.0).round() as i64
}

/// Scales a size down to fit within a limit.
fn within([width, height]: [i64; 2], limit: [i64; 2]) -> [i64; 2] {
    let scale = [(width, limit[0]), (height, limit[1])]
        .into_iter()
        .filter(|(length, _)| *length > 0)
        .map(|(length, limit)| limit as f64 / length as f64)
        .fold(1.0, f64::min);
    [width, height].map(|length| (length as f64 * scale).round() as i64)
}

/// The size of a picture in a document: the one it states, or that of its
/// pixels at 96 to the inch.
fn picture_frame(attributes: &Properties, natural: Option<[f64; 2]>) -> [i64; 2] {
    let [natural_width, natural_height] = natural.unwrap_or([96.0, 96.0]);
    let stated = |name| super::units(attributes.get(name)).filter(|length| *length > 0);
    match (stated("width"), stated("height")) {
        (Some(width), Some(height)) => [width, height],
        (Some(width), None) => [
            width,
            (width as f64 * natural_height / natural_width).round() as i64,
        ],
        (None, Some(height)) => [
            (height as f64 * natural_width / natural_height).round() as i64,
            height,
        ],
        (None, None) => [natural_width, natural_height].map(|pixels| units(pixels * 0.75)),
    }
}

fn boxed(piece: &[Content], bounds: [i64; 4]) -> Element {
    let attributes = Properties::from([("position".into(), position(bounds))]);
    let source = piece.iter().find_map(|node| match node {
        Content::Element(element) => Some(element),
        Content::Text(_) => None,
    });
    match source {
        Some(source) => positioned(source, attributes, piece.to_vec()),
        None => Element {
            kind: ElementKind::Box,
            attributes,
            ..super::pages::blank(piece.to_vec())
        },
    }
}

/// Moves an object by a distance. The objects of a group are measured from the
/// place of the group, and move with it.
pub(crate) fn moved(mut element: Element, [right, down]: [i64; 2]) -> Element {
    let places: &[&str] = match element.kind {
        ElementKind::Line => &["from", "to"],
        _ => &["position"],
    };
    for place in places {
        let place = element
            .attributes
            .entry((*place).to_owned())
            .or_insert_with(|| Value::Object(Properties::new()));
        if let Value::Object(fields) = place {
            for (name, distance) in [("x", right), ("y", down)] {
                let coordinate = super::units(fields.get(name)).unwrap_or(0) + distance;
                fields.insert(name.into(), Value::Number(coordinate as f64));
            }
        }
    }
    element
}
