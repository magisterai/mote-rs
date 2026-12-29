//! Editable pictures and their package media relationships.
use super::{Error, escape, package::Relationship};
use crate::{
    drawings::{content::ContentPlacement, pictures::Cut},
    media::ImageCatalog,
    model::Element,
    presentation::{
        box_bounds,
        images::{Crop, ImagePlacement},
    },
    properties::{boolean, number, object, text},
};
use std::sync::Arc;

pub(super) struct Pictures<'a> {
    images: &'a ImageCatalog,
    pub media: Vec<(String, Arc<[u8]>)>,
}
impl<'a> Pictures<'a> {
    pub fn new(images: &'a ImageCatalog) -> Self {
        Self {
            images,
            media: Vec::new(),
        }
    }
    pub fn background(
        &mut self,
        background: &crate::presentation::backgrounds::Background,
        size: [i64; 2],
        default_color: &str,
        next_shape: &mut usize,
        relationships: &mut Vec<Relationship>,
    ) -> Result<(String, String), Error> {
        let solid = |color: &str| {
            format!(
                r#"<p:bg><p:bgPr><a:solidFill><a:srgbClr val="{color}"/></a:solidFill></p:bgPr></p:bg>"#
            )
        };
        let fallback = match &background.gradient {
            Some(gradient) => format!("<p:bg><p:bgPr>{}</p:bgPr></p:bg>", gradient.drawingml(None)),
            None => background.color.as_deref().map(solid).unwrap_or_default(),
        };
        let Some(image) = &background.image else {
            return Ok((fallback, String::new()));
        };
        let contain = background.fit == "contain";
        let fallback = if contain {
            solid(background.color.as_deref().unwrap_or(default_color))
        } else {
            fallback
        };
        let Ok(asset) = self.images.get(image) else {
            return Ok((fallback, String::new()));
        };
        let name = format!("media/image{}{}", self.media.len() + 1, asset.extension);
        self.media
            .push((format!("ppt/{name}"), asset.original.clone()));
        relationships.push(Relationship {
            kind: "image",
            target: format!("../{name}"),
            external: false,
        });
        let relationship = relationships.len();
        let placement = ImagePlacement::resolve(
            [0.0, 0.0, size[0] as f64, size[1] as f64],
            [asset.natural_width as f64, asset.natural_height as f64],
            &background.fit,
        );
        if !contain {
            let crop = crop_xml(placement.crop);
            return Ok((
                format!(
                    r#"<p:bg><p:bgPr><a:blipFill><a:blip r:embed="rId{relationship}"/>{crop}<a:stretch><a:fillRect/></a:stretch></a:blipFill><a:effectLst/></p:bgPr></p:bg>"#
                ),
                String::new(),
            ));
        }
        let identifier = *next_shape;
        *next_shape += 1;
        let [left, top, width, height] = placement.object.map(|value| value.round() as i64);
        let picture = format!(
            r#"<p:pic><p:nvPicPr><p:cNvPr id="{identifier}" name="Background Image" descr="presentation background"/><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId{relationship}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="{left}" y="{top}"/><a:ext cx="{width}" cy="{height}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:ln><a:noFill/></a:ln></p:spPr></p:pic>"#
        );
        Ok((fallback, picture))
    }
    pub fn write(
        &mut self,
        container: &Element,
        image: &Element,
        next_shape: &mut usize,
        relationships: &mut Vec<Relationship>,
    ) -> Result<Option<String>, Error> {
        let Ok(asset) = self.images.get(image) else {
            return Ok(None);
        };
        let media_name = format!("media/image{}{}", self.media.len() + 1, asset.extension);
        self.media
            .push((format!("ppt/{media_name}"), asset.original.clone()));
        relationships.push(Relationship {
            kind: "image",
            target: format!("../{media_name}"),
            external: false,
        });
        let relationship = relationships.len();
        let identifier = *next_shape;
        *next_shape += 1;
        let attributes = &image.attributes;
        let first_text = |names: &[&str]| {
            names
                .iter()
                .map(|name| text(attributes, name))
                .find(|value| !value.is_empty())
        };
        let mut name = text(&container.attributes, "name");
        if name.is_empty() {
            name = first_text(&["name", "title", "alt", "src"])
                .unwrap_or_else(|| format!("Picture {identifier}"));
        }
        let name = escape(&name)?;
        let description =
            escape(&first_text(&["description", "alt", "title", "src"]).unwrap_or_default())?;
        let mut nonvisual =
            format!(r#"<p:cNvPr id="{identifier}" name="{name}" descr="{description}""#);
        let link = text(attributes, "link");
        if link.is_empty() {
            nonvisual.push_str("/>");
        } else {
            relationships.push(Relationship {
                kind: "hyperlink",
                target: link,
                external: true,
            });
            nonvisual.push_str(&format!(
                r#"><a:hlinkClick r:id="rId{}"/></p:cNvPr>"#,
                relationships.len()
            ));
        }
        let crop = Crop::resolve(attributes);
        let dimensions = crop.dimensions(
            f64::from(asset.natural_width),
            f64::from(asset.natural_height),
        );
        let placement = ImagePlacement::resolve(
            box_bounds(&container.attributes)
                .map_err(Error)?
                .map(|value| value as f64),
            dimensions,
            &text(&container.attributes, "fit"),
        );
        let flips = ["flip_horizontal", "flip_vertical"].map(|name| boolean(attributes, name));
        let content = ContentPlacement::resolve(attributes);
        let framed = content.map(|content| {
            let [_, _, width, height] = placement.object;
            let [_, _, painted_width, painted_height] = placement.paint;
            content.framed([width, height], [painted_width, painted_height], flips)
        });
        let mut frame = placement.object;
        if let Some(framed) = &framed {
            for axis in [0, 1] {
                frame[axis] += (frame[axis + 2] - framed.size[axis]) / 2.0;
                frame[axis + 2] = framed.size[axis];
            }
        }
        let cropped = [crop.left, crop.top, crop.right, crop.bottom];
        let [left, top, width, height] = frame.map(|value| value.round() as i64);
        let whole = crop.compose(placement.crop);
        let edges = framed.as_ref().map_or(
            [whole.left, whole.top, whole.right, whole.bottom],
            |framed| framed.edges(cropped),
        );
        let (geometry, crop) = match (Cut::resolve(attributes, [width, height], edges), &framed) {
            (Some(cut), _) => (cut.geometry, cut.source_rectangle),
            (None, Some(framed)) => (framed.geometry(cropped), framed.source_rectangle(cropped)),
            (None, None) => (
                r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#.into(),
                crop_xml(whole),
            ),
        };
        let mut transform = String::from("<a:xfrm");
        let turned = content
            .map(|content| content.rotation)
            .filter(|degrees| *degrees != 0.0);
        let own_rotation = number(attributes, "rotation");
        if own_rotation.is_some() || turned.is_some() {
            let rotation = own_rotation.unwrap_or(0.0) + turned.unwrap_or(0.0);
            transform.push_str(&format!(
                r#" rot="{}""#,
                (rotation * 60000.0).round() as i64
            ));
        }
        for (is_flipped, field) in flips.into_iter().zip(["flipH", "flipV"]) {
            if is_flipped {
                transform.push_str(&format!(r#" {field}="1""#));
            }
        }
        transform.push_str(&format!(
            r#"><a:off x="{left}" y="{top}"/><a:ext cx="{width}" cy="{height}"/></a:xfrm>"#
        ));
        let border = super::boxes::border(if object(attributes, "border").is_some() {
            attributes
        } else {
            &container.attributes
        })?;
        let effects = crate::drawings::pictures::effects(attributes);
        Ok(Some(format!(
            r#"<p:pic><p:nvPicPr>{nonvisual}<p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId{relationship}">{effects}</a:blip>{crop}<a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{transform}{geometry}{border}</p:spPr></p:pic>"#
        )))
    }
}
fn crop_xml(crop: Crop) -> String {
    let mut fields = String::new();
    for (first_name, first, second_name, second) in [
        ("l", crop.left, "r", crop.right),
        ("t", crop.top, "b", crop.bottom),
    ] {
        if first > 0.0 || second > 0.0 {
            fields.push_str(&format!(
                r#" {first_name}="{}" {second_name}="{}""#,
                (first * 100000.0).round() as i64,
                (second * 100000.0).round() as i64
            ));
        }
    }
    if fields.is_empty() {
        fields
    } else {
        format!("<a:srcRect{fields}/>")
    }
}
