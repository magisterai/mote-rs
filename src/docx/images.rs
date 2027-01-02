use super::{Error, paragraphs, resources::Resources, styles::Styles, values, xml};
use crate::{
    drawings::{content::ContentPlacement, pictures::Cut, wrap},
    media,
    model::{Content, Element, Properties, Unit, Value},
};

pub(super) fn write(
    element: &Element,
    styles: &Styles<'_>,
    resources: &mut Resources,
) -> Result<String, Error> {
    let attributes = &element.attributes;
    let alignment = media::image_alignment(attributes);
    let mut paragraph = Properties::new();
    if !alignment.is_empty() {
        paragraph.insert("alignment".into(), Value::String(alignment));
    }
    if let Some(spacing) = attributes.get("spacing") {
        paragraph.insert("spacing".into(), spacing.clone());
    }
    match resources.images.get(element) {
        Ok(_) => {}
        Err(_) => {
            return paragraphs::write(
                &paragraph,
                &[Content::Text(media::replacement(attributes))],
                styles,
                None,
                false,
                resources,
            );
        }
    };
    if let Some(standing) = wrap::Standing::of(element) {
        let (bookmarks, identifiers) = super::references::start_pending(resources)?;
        let picture = write_drawing(element, resources, Some(standing))?.unwrap_or_default();
        let ends = super::references::end_pending(&identifiers);
        return Ok(super::shapes::collapsed_paragraph(&format!(
            "{bookmarks}{picture}{ends}"
        )));
    }
    super::paragraph_properties::fit_drawing(&mut paragraph);
    let paragraph_properties = super::paragraph_properties::write(&paragraph)?;
    let mut output = String::from("<w:p>");
    if !paragraph_properties.is_empty() {
        output.push_str(&format!("<w:pPr>{paragraph_properties}</w:pPr>"));
    }
    let (bookmarks, identifiers) = super::references::start_pending(resources)?;
    output.push_str(&bookmarks);
    output.push_str(&write_run(element, resources)?.unwrap_or_default());
    output.push_str(&super::references::end_pending(&identifiers));
    output.push_str("</w:p>");
    Ok(output)
}

pub(super) fn write_run(
    element: &Element,
    resources: &mut Resources,
) -> Result<Option<String>, Error> {
    write_drawing(element, resources, None)
}
/// Writes a picture in its line, or beside the text.
fn write_drawing(
    element: &Element,
    resources: &mut Resources,
    standing: Option<wrap::Standing>,
) -> Result<Option<String>, Error> {
    let attributes = &element.attributes;
    let placement = media::object(attributes, "placement");
    let Ok(asset) = resources.images.get(element).cloned() else {
        return Ok(None);
    };
    let dimension = |name: &str| {
        attributes
            .get(name)
            .or_else(|| placement.and_then(|fields| fields.get(name)))
            .map(length_in_drawing_units)
            .transpose()
    };
    let width = dimension("width")?;
    let height = dimension("height")?;
    let (width, height) = match (width, height) {
        (Some(width), Some(height)) => (width, height),
        (Some(width), None) => (
            width,
            (width as f64 * f64::from(asset.natural_height) / f64::from(asset.natural_width))
                .round() as i64,
        ),
        (None, Some(height)) => (
            (height as f64 * f64::from(asset.natural_width) / f64::from(asset.natural_height))
                .round() as i64,
            height,
        ),
        _ => {
            let natural =
                [asset.natural_width, asset.natural_height].map(|size| f64::from(size) * 9525.0);
            let share = (resources.picture_width * 12700.0 / natural[0]).min(1.0);
            let [width, height] = natural.map(|size| (size * share).round() as i64);
            (width, height)
        }
    };
    let (relationship, media_name, drawing_identifier) = resources.image(asset);
    let name = values::first_text(attributes, &["name", "title"])
        .unwrap_or_else(|| media_name.rsplit('/').next().unwrap().into());
    let description =
        values::first_text(attributes, &["description", "alt", "title", "src"]).unwrap_or_default();
    let hyperlink = if let Some(target) = values::first_text(attributes, &["link"]) {
        format!("<a:hlinkClick r:id=\"{}\"/>", resources.hyperlink(&target))
    } else {
        String::new()
    };
    let name = xml::escape(&name)?;
    let description = xml::escape(&description)?;
    let frame = [width, height].map(|length| length as f64);
    let own_rotation = crate::drawings::rotation(attributes);
    let content = ContentPlacement::resolve(attributes);
    let flips = ["flip_horizontal", "flip_vertical"].map(|name| media::boolean(attributes, name));
    let framed = content.map(|content| content.framed(frame, frame, flips));
    let rotation = own_rotation + content.map_or(0.0, |content| content.rotation);
    let [width, height] = framed.as_ref().map_or([width, height], |framed| {
        framed.size.map(|length| length.round() as i64)
    });
    // The room is that of the frame, however large the picture about it is.
    let border = border_width(attributes, length_in_drawing_units)? as f64 / 12700.0;
    let effect_extent = if rotation == 0.0 && border == 0.0 {
        // An anchored drawing states its room in any case.
        if wrap::around(attributes).is_some() {
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#.into()
        } else if standing.is_some() {
            crate::drawings::effect_extent([width, height], 0.0, [0.0; 4])
        } else {
            String::new()
        }
    } else {
        let size = [width, height].map(|length| length as f64 / 12700.0);
        // Word cuts off a border for which no room is stated.
        let framed = frame.map(|length| length / 12700.0 + 2.0 * border);
        let turned = crate::drawings::turned_size(framed, own_rotation);
        let edge = |axis: usize, side: f64| (size[axis] + side * turned[axis]) / 2.0;
        let room = [edge(0, -1.0), edge(1, -1.0), edge(0, 1.0), edge(1, 1.0)];
        crate::drawings::effect_extent([width, height], rotation, room)
    };
    let (opening, wrapping, closing) = match standing {
        Some(standing) => {
            let place = match standing {
                wrap::Standing::Side(side) => {
                    let size = [width, height].map(|length| length as f64);
                    let room = crate::drawings::turned_size(frame, own_rotation);
                    let below = (room[1] - size[1]) / 2.0 + border * 12700.0;
                    super::shapes::Place::Side(side, below.round() as i64)
                }
                // The picture about the frame has its centre in common with it.
                _ => {
                    let place = crate::drawings::place(attributes).unwrap_or_default();
                    let place = [0, 1].map(|axis| {
                        let size = [width, height][axis] as f64;
                        (place[axis] * 12700.0 + (frame[axis] - size) / 2.0).round() as i64
                    });
                    match standing {
                        wrap::Standing::Page => super::shapes::Place::OnPage(place),
                        _ => super::shapes::Place::FromParagraph(place),
                    }
                }
            };
            let around = wrap::around(attributes);
            let outline = || {
                let size = frame.map(|length| length / 12700.0);
                let contours = crate::drawings::pictures::is_cut(attributes)
                    .then(|| crate::drawings::pictures::contours(attributes, size));
                wrap::Silhouette::upright_picture(size, contours.unwrap_or_default())
            };
            (
                super::shapes::anchor(place, crate::drawings::lies_behind(element), around),
                super::shapes::wrapping(around, [width, height], outline),
                "</wp:anchor>",
            )
        }
        None => ("<wp:inline>".into(), String::new(), "</wp:inline>"),
    };
    let edges = framed.as_ref().map_or(cropped(attributes), |framed| {
        framed.edges(cropped(attributes))
    });
    let (geometry, source_rectangle) =
        match (Cut::resolve(attributes, [width, height], edges), &framed) {
            (Some(cut), _) => (cut.geometry, cut.source_rectangle),
            (None, Some(framed)) => (
                framed.geometry(cropped(attributes)),
                framed.source_rectangle(cropped(attributes)),
            ),
            (None, None) => (
                r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#.into(),
                crop_xml(attributes),
            ),
        };
    let mut output = String::new();
    output.push_str(&format!("<w:r><w:drawing>{opening}<wp:extent cx=\"{width}\" cy=\"{height}\"/>{effect_extent}{wrapping}<wp:docPr id=\"{drawing_identifier}\" name=\"{name}\" descr=\"{description}\">{hyperlink}</wp:docPr><wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect=\"1\"/></wp:cNvGraphicFramePr><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"{drawing_identifier}\" name=\"{name}\" descr=\"{description}\">{hyperlink}</pic:cNvPr><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{relationship}\">{}</a:blip>",crate::drawings::pictures::effects(attributes)));
    output.push_str(&source_rectangle);
    output.push_str("<a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm");
    if rotation != 0.0 || attributes.contains_key("rotation") {
        output.push_str(&format!(" rot=\"{}\"", (rotation * 60000.0).round() as i64));
    }
    for (name, field) in [("flip_horizontal", "flipH"), ("flip_vertical", "flipV")] {
        if media::boolean(attributes, name) {
            output.push_str(&format!(" {field}=\"1\""));
        }
    }
    output.push_str(&format!("><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{width}\" cy=\"{height}\"/></a:xfrm>{}{}</pic:spPr></pic:pic></a:graphicData></a:graphic>{closing}</w:drawing></w:r>",
        geometry,
        border_xml(attributes, length_in_drawing_units)?));
    Ok(Some(output))
}
pub(super) fn length_in_drawing_units(value: &Value) -> Result<i64, Error> {
    if let Value::Length { value, unit } = value {
        values::rounded(
            value
                * match unit {
                    Unit::Point => 12700.0,
                    Unit::Inch => 914400.0,
                    Unit::Centimetre => 360000.0,
                    Unit::Millimetre => 36000.0,
                    Unit::Twip => 635.0,
                },
        )
    } else {
        values::rounded(values::number(value)? * 635.0)
    }
}
fn percent(properties: &Properties, name: &str) -> Option<i64> {
    media::number(properties, name).map(|number| (number * 1000.0).round() as i64)
}
/// The fractions of the source that are cropped: left, top, right and bottom.
fn cropped(attributes: &Properties) -> [f64; 4] {
    let crop = crate::presentation::images::Crop::resolve(attributes);
    [crop.left, crop.top, crop.right, crop.bottom]
}
fn crop_xml(attributes: &Properties) -> String {
    let Some(crop) = media::object(attributes, "crop") else {
        return String::new();
    };
    let mut fields = String::new();
    for (name, field) in [("left", "l"), ("top", "t"), ("right", "r"), ("bottom", "b")] {
        if let Some(value) = percent(crop, name) {
            fields.push_str(&format!(" {field}=\"{value}\""));
        }
    }
    if fields.is_empty() {
        String::new()
    } else {
        format!("<a:srcRect{fields}/>")
    }
}
/// The width of the border of a picture, which lies beyond its edges.
fn border_width(
    attributes: &Properties,
    convert_length: fn(&Value) -> Result<i64, Error>,
) -> Result<i64, Error> {
    match media::object(attributes, "border") {
        Some(border) if media::text(border, "style") != "none" => border
            .get("width")
            .map(convert_length)
            .transpose()
            .map(|width| width.unwrap_or(12700)),
        _ => Ok(0),
    }
}
pub(super) fn border_xml(
    attributes: &Properties,
    convert_length: fn(&Value) -> Result<i64, Error>,
) -> Result<String, Error> {
    let Some(border) = media::object(attributes, "border") else {
        return Ok(String::new());
    };
    let style = media::text(border, "style");
    if style == "none" {
        return Ok("<a:ln><a:noFill/></a:ln>".into());
    }
    let width = border_width(attributes, convert_length)?;
    let color = border
        .get("color")
        .map(values::color)
        .transpose()?
        .unwrap_or_else(|| "000000".into());
    let mut output = format!("<a:ln w=\"{width}\"><a:solidFill><a:srgbClr val=\"{color}\"");
    let opacity = media::number(border, "opacity")
        .map(|number| {
            if number <= 1.0 {
                number * 100000.0
            } else {
                number * 1000.0
            }
        })
        .map(|number| number.round().max(0.0) as i64);
    if let Some(opacity) = opacity.filter(|value| *value < 100000) {
        output.push_str(&format!("><a:alpha val=\"{opacity}\"/></a:srgbClr>"));
    } else {
        output.push_str("/>");
    }
    output.push_str("</a:solidFill>");
    if matches!(style.as_str(), "dashed" | "dotted") {
        output.push_str(&format!(
            "<a:prstDash val=\"{}\"/>",
            if style == "dashed" { "dash" } else { "dot" }
        ));
    }
    output.push_str("</a:ln>");
    Ok(output)
}
