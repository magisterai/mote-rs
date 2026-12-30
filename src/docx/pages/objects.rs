//! Shapes, lines, groups, pictures and charts at their places on a page.
use super::{Anchored, Error, Writer, named, only_child, xml};
use crate::{
    drawings::{self, content::ContentPlacement, drawingml},
    layout::{
        drawing_text::TextFrame,
        presentation::{prepare_box, shapes},
    },
    model::{Content, Element, ElementKind, Properties, Value},
    presentation::{
        Slide, box_bounds, extent,
        images::{Crop, ImagePlacement},
        stacks::moved,
    },
    properties::{boolean, number, object, text},
};

pub(super) const SHAPE_URI: &str =
    "http://schemas.microsoft.com/office/word/2010/wordprocessingShape";
const GROUP_URI: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup";
const PICTURE_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
const RECTANGLE: &str = r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#;

/// A written shape.
struct Shape {
    markup: String,
    /// The distance in points by which Word sets the first baseline too low.
    drop: f64,
    /// How much higher than its frame a shape is that grows with its text.
    growth: i64,
}

impl Writer<'_, '_> {
    /// Writes an object of the page itself, measured from its own corner.
    pub(super) fn top_object(&mut self, element: &Element) -> Result<Anchored, Error> {
        let (mut bounds, own) = framed(element);
        if let Some(chart) = only_child(&own, ElementKind::Chart) {
            return self.chart(&own, chart, bounds);
        }
        let identifier = self.state.resources.next_drawing();
        let kind = match own.kind {
            ElementKind::Group => "Group",
            ElementKind::Line => "Line",
            ElementKind::Shape => "Shape",
            _ => "Text",
        };
        let name = named(element, kind, identifier)?;
        let (mut description, mut border) = (String::new(), 0);
        let (uri, graphic) = if let Some(picture) = only_child(&own, ElementKind::Image) {
            description = format!(r#" descr="{}""#, xml::escape(&described(picture))?);
            let (place, markup) = self.picture(&own, picture, true)?;
            bounds = [
                bounds[0] + place[0],
                bounds[1] + place[1],
                place[2],
                place[3],
            ];
            border = drawings::border_width(bordered(&own, picture));
            (PICTURE_URI, markup)
        } else if own.kind == ElementKind::Group {
            let frame = frame([0, 0, bounds[2], bounds[3]], &own.attributes);
            let members = self.members(&own.children)?;
            (
                GROUP_URI,
                format!(
                    "<wpg:wgp><wpg:cNvGrpSpPr/><wpg:grpSpPr>{frame}</wpg:grpSpPr>{members}</wpg:wgp>"
                ),
            )
        } else {
            let Shape {
                markup,
                drop,
                growth,
            } = self.shape(&own, "")?;
            bounds[3] += growth;
            // A box without a frame moves up as a whole, so that its text stands
            // where a slide sets it.
            if own.kind == ElementKind::Box && !has_frame(&own.attributes) {
                bounds[1] -= (drop * 12700.0).round() as i64;
            }
            (SHAPE_URI, markup)
        };
        let declaration = if own.kind == ElementKind::Group {
            format!(r#" xmlns:wpg="{GROUP_URI}" mc:Ignorable="wpg""#)
        } else {
            String::new()
        };
        Ok(Anchored {
            identifier,
            name,
            description,
            bounds,
            declaration,
            border,
            uri,
            graphic,
            modern: None,
        })
    }

    /// Writes a shape, a text box or a line.
    fn shape(&mut self, element: &Element, properties: &str) -> Result<Shape, Error> {
        if element.kind == ElementKind::Line {
            let connector =
                drawingml::connector(&element.attributes).map_err(Error::InvalidValue)?;
            return Ok(Shape {
                markup: format!(
                    "<wps:wsp>{properties}<wps:cNvCnPr/><wps:spPr>{connector}</wps:spPr><wps:bodyPr/></wps:wsp>"
                ),
                drop: 0.0,
                growth: 0,
            });
        }
        let mut bounds = box_bounds(&element.attributes).map_err(Error::InvalidValue)?;
        let attributes = drawings::text_attributes(&element.attributes);
        let (document, theme) = (self.document, self.theme);
        let fitted = if element.kind == ElementKind::Shape {
            shapes::fit(document, element, theme, self.measurer)
        } else {
            prepare_box(document, element, theme, self.measurer).map(|prepared| prepared.fitted)
        }
        .map_err(|error| Error::Unsupported(error.to_string()))?;
        let growth = (fitted.height_delta * 12700.0).round() as i64;
        bounds[3] += growth;
        let mut stated = element.attributes.clone();
        if element.kind == ElementKind::Box {
            stated.insert("kind".into(), Value::String("rectangle".into()));
        }
        let geometry = drawingml::shape(&stated, bounds).map_err(Error::InvalidValue)?;
        let (mut content, mut drop) = (String::new(), 0.0);
        if !element.children.is_empty() {
            let written = self.text(
                &element.children,
                &attributes,
                fitted.shrinking,
                TextFrame::Drawing,
            )?;
            drop = written.drop;
            content = format!(
                "<wps:txbx><w:txbxContent>{}</w:txbxContent></wps:txbx>",
                written.paragraphs
            );
        }
        let moves = element.kind == ElementKind::Box && !has_frame(&element.attributes);
        let body = body_properties(&attributes, if moves { 0.0 } else { drop })?;
        let kind = if element.kind == ElementKind::Box {
            r#"<wps:cNvSpPr txBox="1"/>"#
        } else {
            "<wps:cNvSpPr/>"
        };
        Ok(Shape {
            markup: format!(
                "<wps:wsp>{properties}{kind}<wps:spPr>{geometry}</wps:spPr>{content}{body}</wps:wsp>"
            ),
            drop,
            growth,
        })
    }

    /// Writes the objects of a group, measured from its corner.
    fn members(&mut self, content: &[Content]) -> Result<String, Error> {
        let mut output = String::new();
        for child in content {
            let Content::Element(child) = child else {
                continue;
            };
            if let Some(picture) = only_child(child, ElementKind::Image) {
                output.push_str(&self.picture(child, picture, false)?.1);
                continue;
            }
            if let Some(table) = only_child(child, ElementKind::Table) {
                output.push_str(&self.table_shape(child, table)?.1);
                continue;
            }
            if let Some(chart) = only_child(child, ElementKind::Chart) {
                let bounds = box_bounds(&child.attributes).map_err(Error::InvalidValue)?;
                let Anchored {
                    identifier,
                    name,
                    uri,
                    graphic,
                    modern,
                    ..
                } = self.chart(child, chart, bounds)?;
                let [left, top, width, height] = bounds;
                let member = format!(
                    r#"<wpg:graphicFrame><wpg:cNvPr id="{identifier}" name="{name}"/><wpg:cNvFrPr/><wpg:xfrm><a:off x="{left}" y="{top}"/><a:ext cx="{width}" cy="{height}"/></wpg:xfrm><a:graphic><a:graphicData uri="{uri}">{graphic}</a:graphicData></a:graphic></wpg:graphicFrame>"#
                );
                // A program that does not know the chart leaves it out of the group.
                output.push_str(&match modern {
                    Some(kind) => crate::charts::chartex::with_fallback(kind, &member, ""),
                    None => member,
                });
                continue;
            }
            let identifier = self.state.resources.next_drawing();
            if child.kind == ElementKind::Group {
                let (bounds, own) = framed(child);
                let frame = frame(bounds, &child.attributes);
                let members = self.members(&own.children)?;
                output.push_str(&format!(
                    r#"<wpg:grpSp><wpg:cNvPr id="{identifier}" name="{}"/><wpg:cNvGrpSpPr/><wpg:grpSpPr>{frame}</wpg:grpSpPr>{members}</wpg:grpSp>"#,
                    named(child, "Group", identifier)?
                ));
                continue;
            }
            let kind = if child.kind == ElementKind::Line {
                "Line"
            } else {
                "Shape"
            };
            let properties = format!(
                r#"<wps:cNvPr id="{identifier}" name="{}"/>"#,
                named(child, kind, identifier)?
            );
            output.push_str(&self.shape(child, &properties)?.markup);
        }
        Ok(output)
    }

    /// Writes the picture that a box holds, fitted into the frame of the box, and
    /// returns its bounds. A picture that is anchored by itself is measured from
    /// its own corner.
    fn picture(
        &mut self,
        frame: &Element,
        picture: &Element,
        is_alone: bool,
    ) -> Result<([i64; 4], String), Error> {
        let bounds = box_bounds(&frame.attributes).map_err(Error::InvalidValue)?;
        let Ok(asset) = self.images.get(picture).cloned() else {
            return Ok((bounds, String::new()));
        };
        let natural = [asset.natural_width, asset.natural_height].map(f64::from);
        let own = Crop::resolve(&picture.attributes);
        let visible = own.dimensions(natural[0], natural[1]);
        let fit = text(&frame.attributes, "fit");
        let placement = ImagePlacement::resolve(bounds.map(|length| length as f64), visible, &fit);
        let crop = own.compose(placement.crop);
        let [left, top, width, height] = placement.object.map(|length| length.round() as i64);
        let content = ContentPlacement::resolve(&picture.attributes);
        let size = [width, height].map(|length| length as f64);
        let painted = [placement.paint[2], placement.paint[3]];
        let flips =
            ["flip_horizontal", "flip_vertical"].map(|name| boolean(&picture.attributes, name));
        let framed = content.map(|content| content.framed(size, painted, flips));
        let rotation = drawings::rotation(&picture.attributes)
            + content.map_or(0.0, |content| content.rotation);
        let [own_width, own_height] = framed.as_ref().map_or([width, height], |framed| {
            framed.size.map(|length| length.round() as i64)
        });
        let (left, top) = (
            left + (width - own_width) / 2,
            top + (height - own_height) / 2,
        );
        let bounds = [left, top, own_width, own_height];
        let (left, top) = if is_alone { (0, 0) } else { (left, top) };
        let edges = [crop.left, crop.top, crop.right, crop.bottom];
        let cut = drawings::pictures::Cut::resolve(
            &picture.attributes,
            [own_width, own_height],
            framed.as_ref().map_or(edges, |framed| framed.edges(edges)),
        );
        let source = match (&cut, &framed) {
            (Some(cut), _) => cut.source_rectangle.clone(),
            (None, Some(framed)) => framed.source_rectangle(edges),
            (None, None) if edges.iter().any(|edge| *edge != 0.0) => {
                let [left, top, right, bottom] =
                    edges.map(|edge| (edge * 100_000.0).round() as i64);
                format!(r#"<a:srcRect l="{left}" t="{top}" r="{right}" b="{bottom}"/>"#)
            }
            (None, None) => String::new(),
        };
        let mut turned = String::new();
        if rotation != 0.0 {
            turned.push_str(&format!(
                r#" rot="{}""#,
                (rotation * 60000.0).round() as i64
            ));
        }
        for (flip, name) in flips.into_iter().zip(["flipH", "flipV"]) {
            if flip {
                turned.push_str(&format!(r#" {name}="1""#));
            }
        }
        let border = crate::docx::images::border_xml(
            bordered(frame, picture),
            crate::docx::images::length_in_drawing_units,
        )?;
        let geometry = match (cut, &framed) {
            (Some(cut), _) => cut.geometry,
            (None, Some(framed)) => framed.geometry(edges),
            (None, None) => RECTANGLE.into(),
        };
        let effects = drawings::pictures::effects(&picture.attributes);
        let (relationship, _, identifier) = self.state.resources.image(asset);
        let name = named(picture, "Picture", identifier)?;
        let description = xml::escape(&described(picture))?;
        let link = text(&picture.attributes, "link");
        let link = if link.is_empty() {
            String::new()
        } else {
            let relationship = self.state.resources.hyperlink(&link);
            format!(r#"<a:hlinkClick r:id="{relationship}"/>"#)
        };
        let markup = format!(
            r#"<pic:pic><pic:nvPicPr><pic:cNvPr id="{identifier}" name="{name}" descr="{description}">{link}</pic:cNvPr><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{relationship}">{effects}</a:blip>{source}<a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm{turned}><a:off x="{left}" y="{top}"/><a:ext cx="{own_width}" cy="{own_height}"/></a:xfrm>{geometry}{border}</pic:spPr></pic:pic>"#
        );
        Ok((bounds, markup))
    }

    fn chart(
        &mut self,
        frame: &Element,
        chart: &Element,
        bounds: [i64; 4],
    ) -> Result<Anchored, Error> {
        let mut resolved = crate::charts::Chart::from_element(chart)?;
        self.theme.apply_chart_palette(&mut resolved);
        // Word fills the area of a plot that states nothing, and slides do not.
        resolved.plot_area.get_or_insert_with(|| {
            crate::charts::appearance::ShapeProperties::from_properties(&Properties::new())
        });
        let font = crate::layout::charts::presentation_font(self.document, self.theme);
        let font = &crate::presentation::font_name(self.document, font);
        let color = self.theme.colors[0].clone();
        let crate::docx::charts::Graphic {
            modern,
            uri,
            reference,
        } = crate::docx::charts::graphic(&resolved, font, &color, &mut self.state.resources)?;
        let identifier = self.state.resources.next_drawing();
        Ok(Anchored {
            identifier,
            name: named(frame, "Chart", identifier)?,
            description: String::new(),
            bounds,
            declaration: String::new(),
            border: 0,
            uri,
            graphic: reference,
            modern,
        })
    }

    /// Writes the background as shapes of the size of the page, which lie
    /// behind everything else.
    pub(super) fn background(&mut self, slide: &Slide) -> Result<Vec<Anchored>, Error> {
        let [width, height] = slide.size;
        let bounds = [0, 0, width, height];
        let mut output = Vec::new();
        if let Some(value) = slide.background.fill() {
            let mut fill = crate::presentation::pages::blank(Vec::new());
            fill.kind = ElementKind::Shape;
            fill.attributes = Properties::from([
                ("name".into(), Value::String("Background".into())),
                (
                    "position".into(),
                    crate::presentation::stacks::position(bounds),
                ),
                ("fill".into(), value),
            ]);
            output.push(self.top_object(&fill)?);
        }
        if let Some(picture) = &slide.background.image {
            let mut frame = slide.background.container(width, height);
            frame.children = vec![Content::Element(picture.clone().into())];
            let picture = self.top_object(&frame)?;
            if !picture.graphic.is_empty() {
                output.push(picture);
            }
        }
        Ok(output)
    }
}

/// Returns the bounds of an object on its container, and the object measured from
/// the corner of its own frame. That of a group is the one about its objects.
fn framed(element: &Element) -> ([i64; 4], Element) {
    let [left, top, right, bottom] = if element.kind == ElementKind::Line {
        drawings::connectors::Connector::of(&element.attributes).frame()
    } else {
        extent(element).unwrap_or_default()
    };
    let size = [right - left, bottom - top];
    if element.kind != ElementKind::Group {
        let own = moved(element.clone(), [-left, -top]);
        return ([left, top, size[0], size[1]], own);
    }
    let mut own = element.clone();
    for child in &mut own.children {
        if let Content::Element(object) = child {
            *object = moved((**object).clone(), [-left, -top]).into();
        }
    }
    let corner = drawings::group_corner(element);
    let bounds = [left + corner[0], top + corner[1], size[0], size[1]];
    (bounds, own)
}

/// Whether a box shows its frame, which its text may not leave.
fn has_frame(attributes: &Properties) -> bool {
    attributes.contains_key("fill")
        || object(attributes, "border").is_some_and(|border| text(border, "style") != "none")
}

/// The attributes that state the border of a picture: its own, or those of the box
/// that holds it.
fn bordered<'element>(
    frame: &'element Element,
    picture: &'element Element,
) -> &'element Properties {
    if object(&picture.attributes, "border").is_some() {
        &picture.attributes
    } else {
        &frame.attributes
    }
}

fn described(picture: &Element) -> String {
    ["description", "alt", "title"]
        .into_iter()
        .map(|name| text(&picture.attributes, name))
        .find(|text| !text.is_empty())
        .unwrap_or_default()
}

fn frame([left, top, width, height]: [i64; 4], attributes: &Properties) -> String {
    let rotation = match number(attributes, "rotation") {
        Some(degrees) if degrees != 0.0 => {
            let angle = (degrees.rem_euclid(360.0) * 60000.0).round() as i64;
            format!(r#" rot="{angle}""#)
        }
        _ => String::new(),
    };
    format!(
        r#"<a:xfrm{rotation}><a:off x="{left}" y="{top}"/><a:ext cx="{width}" cy="{height}"/><a:chOff x="0" y="0"/><a:chExt cx="{width}" cy="{height}"/></a:xfrm>"#
    )
}

/// The insets of the text, which take back by how much Word sets it too low. An
/// inset may be negative.
fn body_properties(attributes: &Properties, drop: f64) -> Result<String, Error> {
    let drop = (drop * 12700.0).round() as i64;
    let anchor = match text(attributes, "vertical_alignment").as_str() {
        "center" | "middle" => "ctr",
        "bottom" => "b",
        _ => "t",
    };
    let margin = |side| {
        object(attributes, "margin")
            .and_then(|margin| crate::presentation::units(margin.get(side)))
            .unwrap_or(0)
    };
    let (mut top, mut bottom) = (margin("top"), margin("bottom"));
    match anchor {
        "ctr" => bottom += 2 * drop,
        "b" => bottom += drop,
        _ => top -= drop,
    }
    let [before, behind] = slack(&text(attributes, "alignment"));
    Ok(format!(
        r#"<wps:bodyPr wrap="square" lIns="{}" tIns="{top}" rIns="{}" bIns="{bottom}" anchor="{anchor}"><a:noAutofit/></wps:bodyPr>"#,
        margin("left") - before,
        margin("right") - behind
    ))
}

/// Word rounds the width of a text box down and the letters are not exactly as wide
/// as on a slide, so that a line which just fits would break. The text therefore
/// has half a point more room, on the side at which its lines end.
pub(super) fn slack(alignment: &str) -> [i64; 2] {
    match alignment {
        "right" => [6350, 0],
        "center" => [3175, 3175],
        _ => [0, 6350],
    }
}
