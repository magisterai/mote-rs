use super::{LayoutError, PageOperation, style_values};
use crate::{
    drawings::content::ContentPlacement,
    media::{self, ImageCatalog, PreparedImage},
    model::{Element, Properties},
};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub struct PositionedImage {
    pub image: Arc<PreparedImage>,
    pub bounds: [f64; 4],
    /// The degrees by which the image is turned clockwise about the centre of
    /// its bounds. The clip is not turned with it.
    pub rotation: f64,
    pub clip: [f64; 4],
    pub link: Option<String>,
}
pub(super) struct ImageBlock {
    pub anchors: Vec<String>,
    pub image: Arc<PreparedImage>,
    pub width: f64,
    pub height: f64,
    /// The degrees by which the picture is turned about its centre.
    rotation: f64,
    content: Option<ContentPlacement>,
    pub before: f64,
    pub after: f64,
    pub alignment: String,
    border: Option<(f64, String)>,
    link: Option<String>,
}
impl ImageBlock {
    pub fn prepare(
        element: &Element,
        assets: &ImageCatalog,
        maximum_width: f64,
    ) -> Result<Self, String> {
        let image = assets.prepared(element)?;
        let attributes = &element.attributes;
        let dimension = |name: &str| {
            attributes
                .get(name)
                .or_else(|| {
                    media::object(attributes, "placement").and_then(|placement| placement.get(name))
                })
                .and_then(style_values::points)
                .unwrap_or(0.0)
        };
        let mut width = dimension("width");
        let mut height = dimension("height");
        let natural_width = f64::from(image.original_width) * 0.75;
        let natural_height = f64::from(image.original_height) * 0.75;
        if width > 0.0 && height <= 0.0 {
            height = width * natural_height / natural_width;
        } else if height > 0.0 && width <= 0.0 {
            width = height * natural_width / natural_height;
        } else if width <= 0.0 && height <= 0.0 {
            width = natural_width;
            height = natural_height;
        }
        if width > maximum_width {
            height *= maximum_width / width;
            width = maximum_width;
        }
        let spacing = media::object(attributes, "spacing");
        let before = spacing
            .and_then(|spacing| spacing.get("before"))
            .and_then(style_values::points)
            .unwrap_or(0.0);
        let after = spacing
            .and_then(|spacing| spacing.get("after"))
            .and_then(style_values::points)
            .unwrap_or(8.0);
        let border = media::object(attributes, "border")
            .filter(|border| media::text(border, "style") != "none")
            .map(|border| {
                (
                    border
                        .get("width")
                        .and_then(style_values::points)
                        .unwrap_or(1.0),
                    style_values::color(border, "color").unwrap_or_else(|| "D1D5DB".into()),
                )
            });
        let link = attributes
            .get("link")
            .map(crate::model::Value::to_text)
            .filter(|value| !value.is_empty());
        Ok(Self {
            anchors: Vec::new(),
            image,
            width,
            height,
            rotation: crate::drawings::rotation(attributes),
            content: ContentPlacement::resolve(attributes),
            before,
            after,
            alignment: media::image_alignment(attributes),
            border,
            link,
        })
    }
    /// The size of the room that the picture takes once it is turned.
    fn room(&self) -> [f64; 2] {
        crate::drawings::turned_size([self.width, self.height], self.rotation)
    }
    pub fn height(&self) -> f64 {
        self.room()[1]
    }
    pub fn place(
        &self,
        left: f64,
        column_width: f64,
        top: f64,
    ) -> Result<Vec<PageOperation>, LayoutError> {
        let room = self.room();
        let start = left
            + match self.alignment.as_str() {
                "center" => (column_width - room[0]) / 2.0,
                "right" => column_width - room[0],
                _ => 0.0,
            }
            .max(0.0);
        // The corner of an upright picture is that of its room, without rounding.
        let bounds = [
            start + (room[0] - self.width) / 2.0,
            top + (room[1] - self.height) / 2.0,
            self.width,
            self.height,
        ];
        let mut operations = vec![PageOperation::Image(Box::new(PositionedImage {
            image: self.image.clone(),
            bounds: self.content.map_or(bounds, |content| {
                content.bounds(bounds, [self.width, self.height])
            }),
            rotation: self.content.map_or(0.0, |content| content.rotation),
            clip: bounds,
            link: self.link.clone(),
        }))];
        if let Some((width, color)) = &self.border {
            if *width <= 0.0 {
                return Err(LayoutError::InvalidGeometry(
                    "image border width must be positive",
                ));
            }
            operations.push(PageOperation::OutlineRectangle {
                bounds,
                width: *width,
                color: color.clone(),
            });
        }
        if self.rotation != 0.0 {
            operations.insert(
                0,
                PageOperation::PushRotation {
                    degrees: self.rotation,
                    center: [bounds[0] + self.width / 2.0, bounds[1] + self.height / 2.0],
                },
            );
            operations.push(PageOperation::PopRotation);
        }
        Ok(operations)
    }
}
pub(super) fn fallback(element: &Element, error: &str) -> Element {
    let source = media::text(&element.attributes, "src");
    let kind = if error.contains("could not be read") {
        "missing"
    } else {
        "unsupported"
    };
    let mut attributes = Properties::new();
    if let Some(spacing) = element.attributes.get("spacing") {
        attributes.insert("spacing".into(), spacing.clone());
    }
    Element {
        source_name: None,
        source_location: None,
        kind: crate::model::ElementKind::Paragraph,
        attributes,
        children: vec![crate::model::Content::Text(format!(
            "[{kind} image: {source}]"
        ))],
    }
}
