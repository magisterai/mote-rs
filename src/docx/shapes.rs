//! Absolute Word shapes with editable text and DrawingML visual properties.
use super::{Error, document::DocumentState, paragraphs, run_properties, styles::Styles, xml};
use crate::{
    drawings::{
        self,
        wrap::{self, Around},
    },
    formatting::StyleResolver,
    model::{Content, Document, Element, ElementKind, Properties, Unit, Value},
    properties::{self, object, text},
};

pub(super) const SHAPE_URI: &str =
    "http://schemas.microsoft.com/office/word/2010/wordprocessingShape";
const GROUP_URI: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup";

/// Writes a shape or a group as one drawing in a paragraph of its own. A
/// drawing that states a place is anchored there on the page, in a paragraph
/// collapsed to a negligible height; a drawing that states none stands inline
/// in a paragraph that its height sets.
pub(super) fn write(
    element: &Element,
    styles: &Styles<'_>,
    state: &mut DocumentState,
    leading_column_break: bool,
) -> Result<String, Error> {
    let attributes = &element.attributes;
    let identifier = state.resources.next_drawing();
    let mut name = text(attributes, "name");
    if name.is_empty() {
        name = format!(
            "{} {identifier}",
            match element.kind {
                ElementKind::Group => "Group",
                ElementKind::Line => "Line",
                _ => "Shape",
            }
        );
    }
    let name = xml::escape(&name)?;
    let (bookmarks, bookmark_identifiers) = super::references::start_pending(&mut state.resources)?;
    let ([horizontal, vertical], [width, height], uri, graphic) = if element.kind
        == ElementKind::Group
    {
        let size = drawings::group_size(element);
        (
            drawings::group_corner(element),
            size,
            GROUP_URI,
            format!(
                "<wpg:wgp><wpg:cNvGrpSpPr/>{}{}</wpg:wgp>",
                group_properties(element, [0, 0], size)?,
                members(element, styles, state)?
            ),
        )
    } else if element.kind == ElementKind::Line {
        let [left, top, right, bottom] = drawings::connectors::Connector::of(attributes).frame();
        let own = crate::presentation::stacks::moved(element.clone(), [-left, -top]);
        (
            [left, top],
            [right - left, bottom - top],
            SHAPE_URI,
            format!(
                "<wps:wsp><wps:cNvCnPr/><wps:spPr>{}</wps:spPr><wps:bodyPr/></wps:wsp>",
                crate::drawings::drawingml::connector(&own.attributes)
                    .map_err(Error::InvalidValue)?
            ),
        )
    } else {
        let position = object(attributes, "position").cloned().unwrap_or_default();
        let coordinate = |name: &str, fallback| length(&position, name, fallback);
        let size = [
            coordinate("width", 3657600)?,
            coordinate("height", 1828800)?,
        ];
        (
            [coordinate("x", 0)?, coordinate("y", 0)?],
            size,
            SHAPE_URI,
            format!(
                "<wps:wsp><wps:cNvSpPr/>{}</wps:wsp>",
                shape(element, [0, 0, size[0], size[1]], styles, state)?
            ),
        )
    };
    let bookmark_ends = super::references::end_pending(&bookmark_identifiers);
    // A fixed drawing takes no room in the text, and Word does not cut it off.
    let around = wrap::around(attributes);
    let effect_extent = if drawings::flows(element) || around.is_some() {
        drawings::effect_extent(
            [width, height],
            drawings::rotation(attributes),
            drawings::room(element),
        )
    } else {
        r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#.into()
    };
    let described = format!(r#"<wp:extent cx="{width}" cy="{height}"/>{effect_extent}"#);
    // The document root declares the shape namespace and leaves the group
    // namespace to the one drawing that needs it.
    let declaration = if element.kind == ElementKind::Group {
        format!(" xmlns:wpg=\"{GROUP_URI}\" mc:Ignorable=\"wpg\"")
    } else {
        String::new()
    };
    let graphic = format!(
        r#"<wp:docPr id="{identifier}" name="{name}"/><wp:cNvGraphicFramePr/><a:graphic><a:graphicData{declaration} uri="{uri}">{graphic}</a:graphicData></a:graphic>"#
    );
    let standing = wrap::Standing::of(element);
    if drawings::flows(element) && standing.is_none() {
        let mut paragraph = Properties::new();
        // The alignment of a shape is that of its text.
        let alignment = text(attributes, "alignment");
        if element.kind == ElementKind::Group && !alignment.is_empty() {
            paragraph.insert("alignment".into(), crate::model::Value::String(alignment));
        }
        super::paragraph_properties::fit_drawing(&mut paragraph);
        let paragraph = super::paragraph_properties::write(&paragraph)?;
        let column_break = if leading_column_break {
            "<w:r><w:br w:type=\"column\"/></w:r>"
        } else {
            ""
        };
        return Ok(format!(
            r#"<w:p><w:pPr>{paragraph}</w:pPr>{bookmarks}{column_break}<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0">{described}{graphic}</wp:inline></w:drawing></w:r>{bookmark_ends}</w:p>"#
        ));
    }
    let place = match standing {
        Some(wrap::Standing::Side(side)) => {
            let [_, above, ..] = drawings::room(element);
            Place::Side(side, (-above * 12700.0).round() as i64)
        }
        Some(wrap::Standing::Paragraph) => Place::FromParagraph([horizontal, vertical]),
        _ => Place::OnPage([horizontal, vertical]),
    };
    let anchor = anchor(place, drawings::lies_behind(element), around);
    let wrapping = wrapping(around, [width, height], || {
        wrap::Silhouette::upright(element)
    });
    Ok(collapsed_paragraph(&format!(
        "{bookmarks}<w:r><w:drawing>{anchor}{described}{wrapping}{graphic}</wp:anchor></w:drawing></w:r>{bookmark_ends}"
    )))
}

/// Where a drawing that takes no room in the text stands.
pub(super) enum Place {
    /// At a place of its page, in drawing units.
    OnPage([i64; 2]),
    /// From the left edge of the column and the top of the paragraph after it.
    FromParagraph([i64; 2]),
    /// Beside the paragraph after it, at a side of the column and a height below its top.
    Side(&'static str, i64),
}

/// Opens the anchor of a drawing.
pub(super) fn anchor(place: Place, behind: bool, around: Option<Around>) -> String {
    let behind = u8::from(behind);
    let beside = match around {
        Some(Around::Square | Around::Tight) => (wrap::DISTANCE * 12700.0) as i64,
        _ => 0,
    };
    let (origins, horizontal, vertical) = match place {
        Place::OnPage([horizontal, vertical]) => (
            ["page"; 2],
            format!("<wp:posOffset>{horizontal}</wp:posOffset>"),
            vertical,
        ),
        Place::FromParagraph([horizontal, vertical]) => (
            ["column", "paragraph"],
            format!("<wp:posOffset>{horizontal}</wp:posOffset>"),
            vertical,
        ),
        Place::Side(side, below) => (
            ["column", "paragraph"],
            format!("<wp:align>{side}</wp:align>"),
            below,
        ),
    };
    let [across, down] = origins;
    format!(
        r#"<wp:anchor distT="0" distB="0" distL="{beside}" distR="{beside}" simplePos="0" relativeHeight="251658240" behindDoc="{behind}" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="{across}">{horizontal}</wp:positionH><wp:positionV relativeFrom="{down}"><wp:posOffset>{vertical}</wp:posOffset></wp:positionV>"#
    )
}

/// States how the text runs about a drawing whose frame has the stated size.
pub(super) fn wrapping(
    around: Option<Around>,
    size: [i64; 2],
    outline: impl FnOnce() -> wrap::Silhouette,
) -> String {
    match around {
        None => "<wp:wrapNone/>".into(),
        Some(Around::Square) => r#"<wp:wrapSquare wrapText="bothSides"/>"#.into(),
        Some(Around::TopAndBottom) => "<wp:wrapTopAndBottom/>".into(),
        Some(Around::Tight) => {
            // The corners are measured in shares of the frame, of which each side has 21600.
            let outline = outline();
            let share = |point: [f64; 2]| {
                [0, 1].map(|axis| {
                    (point[axis] * 12700.0 * 21600.0 / size[axis].max(1) as f64).round() as i64
                })
            };
            let mut corners = outline.corners().iter().copied().map(share);
            let [x, y] = corners.next().unwrap_or_default();
            let further: String = corners
                .map(|[x, y]| format!(r#"<wp:lineTo x="{x}" y="{y}"/>"#))
                .collect();
            format!(
                r#"<wp:wrapTight wrapText="bothSides"><wp:wrapPolygon edited="0"><wp:start x="{x}" y="{y}"/>{further}<wp:lineTo x="{x}" y="{y}"/></wp:wrapPolygon></wp:wrapTight>"#
            )
        }
    }
}

/// A paragraph of a negligible height, which holds the anchor of a drawing.
pub(super) fn collapsed_paragraph(content: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/><w:rPr><w:sz w:val="2"/><w:szCs w:val="2"/></w:rPr></w:pPr>{content}</w:p>"#
    )
}

/// Writes the properties, the text and the body properties of a shape whose
/// frame has the stated bounds within its container.
fn shape(
    element: &Element,
    bounds: [i64; 4],
    styles: &Styles<'_>,
    state: &mut DocumentState,
) -> Result<String, Error> {
    let attributes = &element.attributes;
    if drawings::gradient::Gradient::of(attributes.get("fill")).is_some()
        && attributes.contains_key("opacity")
    {
        super::diagnostics::ignore("shape", "opacity", "Word draws a gradient opaque");
    }
    Ok(format!(
        "<wps:spPr>{}</wps:spPr>{}{}",
        crate::drawings::drawingml::shape(&element.attributes, bounds)
            .map_err(Error::InvalidValue)?,
        text_box(element, styles, state)?,
        body_properties(&element.attributes)?
    ))
}

/// Writes the frame of a group at a corner within its container. The child
/// frame begins at zero and has the size of the frame, so that the objects of
/// the group are measured from its corner at their own scale.
fn group_properties(element: &Element, corner: [i64; 2], size: [i64; 2]) -> Result<String, Error> {
    let rotation = match properties::number(&element.attributes, "rotation") {
        Some(degrees) if degrees != 0.0 => format!(
            " rot=\"{}\"",
            (degrees.rem_euclid(360.0) * 60000.0).round() as i64
        ),
        _ => String::new(),
    };
    let [width, height] = size;
    Ok(format!(
        "<wpg:grpSpPr><a:xfrm{rotation}><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{width}\" cy=\"{height}\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"{width}\" cy=\"{height}\"/></a:xfrm></wpg:grpSpPr>",
        corner[0], corner[1]
    ))
}

/// Writes the objects of a group in their order: shapes, lines and groups.
fn members(
    group: &Element,
    styles: &Styles<'_>,
    state: &mut DocumentState,
) -> Result<String, Error> {
    let mut output = String::new();
    for child in &group.children {
        let Content::Element(child) = child else {
            continue;
        };
        let identifier = state.resources.next_drawing();
        let stated = text(&child.attributes, "name");
        let named = |kind: &str| {
            xml::escape(&if stated.is_empty() {
                format!("{kind} {identifier}")
            } else {
                stated.clone()
            })
        };
        match child.kind {
            ElementKind::Shape => {
                let position = object(&child.attributes, "position")
                    .cloned()
                    .unwrap_or_default();
                let coordinate = |name: &str, fallback| length(&position, name, fallback);
                let bounds = [
                    coordinate("x", 0)?,
                    coordinate("y", 0)?,
                    coordinate("width", 3657600)?,
                    coordinate("height", 1828800)?,
                ];
                output.push_str(&format!(
                    "<wps:wsp><wps:cNvPr id=\"{identifier}\" name=\"{}\"/><wps:cNvSpPr/>{}</wps:wsp>",
                    named("Shape")?,
                    shape(child, bounds, styles, state)?
                ));
            }
            ElementKind::Line => output.push_str(&format!(
                "<wps:wsp><wps:cNvPr id=\"{identifier}\" name=\"{}\"/><wps:cNvCnPr/><wps:spPr>{}</wps:spPr><wps:bodyPr/></wps:wsp>",
                named("Line")?,
                crate::drawings::drawingml::connector(&child.attributes)
                    .map_err(Error::InvalidValue)?
            )),
            ElementKind::Group => output.push_str(&format!(
                "<wpg:grpSp><wpg:cNvPr id=\"{identifier}\" name=\"{}\"/><wpg:cNvGrpSpPr/>{}{}</wpg:grpSp>",
                named("Group")?,
                group_properties(
                    child,
                    drawings::group_corner(child),
                    drawings::group_size(child)
                )?,
                members(child, styles, state)?
            )),
            _ => state
                .resources
                .warnings
                .push("DOCX omits a box in a group; a document sets no box".into()),
        }
    }
    Ok(output)
}

fn length(properties: &Properties, name: &str, fallback: i64) -> Result<i64, Error> {
    properties
        .get(name)
        .map(drawing_units)
        .transpose()
        .map(|value| value.unwrap_or(fallback))
}

fn drawing_units(value: &crate::model::Value) -> Result<i64, Error> {
    drawings::length_in_drawing_units(Some(value)).ok_or_else(|| {
        Error::InvalidValue("a drawing requires a length that a page can have".into())
    })
}

fn text_box(
    element: &Element,
    styles: &Styles<'_>,
    state: &mut DocumentState,
) -> Result<String, Error> {
    let mut children: Vec<_> = element
        .children
        .iter()
        .filter(|child| !matches!(child,Content::Text(text) if text.trim().is_empty()))
        .cloned()
        .collect();
    if children.is_empty() {
        return Ok(String::new());
    }
    let text = drawings::text_properties(&element.attributes);
    let look = Look::of(&text, styles.document);
    let mut paragraph = drawings::paragraph_properties(&text);
    let previous = state.resources.active_text.clone();
    state.resources.active_text.properties.extend(
        text.into_iter()
            .filter(|(name, _)| run_properties::ATTRIBUTES.contains(&name.as_str())),
    );
    if look.is_black {
        let color = Value::Color(BLACK.into());
        let properties = &mut state.resources.active_text.properties;
        properties.insert("color".into(), color);
    }
    let inline = children
        .iter()
        .all(|child| !matches!(child,Content::Element(element) if element.is_block()));
    let content = if inline {
        look.space(&mut paragraph, "Normal");
        paragraphs::write(
            &paragraph,
            &children,
            styles,
            None,
            false,
            &mut state.resources,
        )
    } else {
        for child in &mut children {
            if let Content::Element(element) = child
                && matches!(
                    element.kind,
                    ElementKind::Paragraph | ElementKind::Heading | ElementKind::Blockquote
                )
            {
                for (name, value) in &paragraph {
                    element
                        .attributes
                        .entry(name.clone())
                        .or_insert_with(|| value.clone());
                }
                look.block(element);
            }
        }
        super::sections::write_story_blocks(&children, styles, state)
    };
    state.resources.active_text = previous;
    Ok(format!(
        "<wps:txbx><w:txbxContent>{}</w:txbxContent></wps:txbx>",
        content?
    ))
}

const BLACK: &str = "#000000";

/// What the text of a shape needs beside the styles of the document to look in Word as laid out.
struct Look<'document> {
    document: &'document Document,
    styles: StyleResolver<'document>,
    states_color: bool,
    /// Whether its plain text has no color. Word draws such text white on a dark fill.
    is_black: bool,
}

impl<'document> Look<'document> {
    fn of(text: &Properties, document: &'document Document) -> Self {
        let styles = StyleResolver::new(document);
        let states_color = text.contains_key("color");
        let is_black = !states_color && !styles.resolve_style("Normal").run.contains_key("color");
        Self {
            document,
            styles,
            states_color,
            is_black,
        }
    }

    fn block(&self, element: &mut Element) {
        let implicit = drawings::paragraphs::implicit_style(element).unwrap_or_default();
        self.space(&mut element.attributes, &implicit);
        let explicit = text(&element.attributes, "style");
        let name = [&explicit, &implicit][usize::from(explicit.is_empty())];
        let color = self.styles.resolve_style(name).run.remove("color");
        let is_plain = name == "Normal" || self.document.find_style(name).is_none();
        if self.states_color || is_plain || color.is_some() != self.is_black {
            return;
        }
        let color = color.unwrap_or_else(|| Value::Color(BLACK.into()));
        element.children = vec![Content::Element(
            Element {
                source_name: None,
                source_location: None,
                kind: ElementKind::Span,
                attributes: Properties::from([("color".into(), color)]),
                children: std::mem::take(&mut element.children),
            }
            .into(),
        )];
    }

    /// Sets a paragraph at single spacing with no space around it, as far as neither the
    /// paragraph nor its declared style states another, whatever the defaults of the document are.
    fn space(&self, paragraph: &mut Properties, implicit: &str) {
        let explicit = text(paragraph, "style");
        let name = [&*explicit, implicit][usize::from(explicit.is_empty())];
        let style = self.styles.resolve_style(name).paragraph;
        let states = |properties: &Properties, short: &str, long: &str| {
            properties.contains_key(long)
                || object(properties, "spacing").is_some_and(|spacing| {
                    [short, long].iter().any(|name| spacing.contains_key(*name))
                })
        };
        for (short, long) in [("before", "spacing_before"), ("after", "spacing_after")] {
            if !states(paragraph, short, long) && !states(&style, short, long) {
                let (value, unit) = (0.0, Unit::Point);
                paragraph.insert(long.into(), Value::Length { value, unit });
            }
        }
        if !states(&style, "line", "line_spacing") {
            super::paragraph_properties::fit_drawing(paragraph);
        }
    }
}

fn body_properties(attributes: &Properties) -> Result<String, Error> {
    let text = drawings::text_properties(attributes);
    let anchor = match properties::text(&text, "vertical_alignment").as_str() {
        "center" | "middle" => "ctr",
        "bottom" => "b",
        _ => "t",
    };
    let margin = object(&text, "margin").cloned().unwrap_or_default();
    let mut output = format!("<wps:bodyPr wrap=\"square\" anchor=\"{anchor}\"");
    for (name, field) in [
        ("left", "lIns"),
        ("right", "rIns"),
        ("top", "tIns"),
        ("bottom", "bIns"),
    ] {
        output.push_str(&format!(" {field}=\"{}\"", length(&margin, name, 0)?));
    }
    if drawings::has_idle_scale(&text) {
        super::diagnostics::ignore("shape.text", drawings::SCALE, "the text does not shrink");
    }
    match properties::text(&text, "fit").as_str() {
        "clip" => output.push_str("><a:noAutofit/></wps:bodyPr>"),
        "shrink" => output.push_str("><a:normAutofit/></wps:bodyPr>"),
        "resize_shape" => output.push_str("><a:spAutoFit/></wps:bodyPr>"),
        _ => output.push_str("/>"),
    }
    Ok(output)
}
