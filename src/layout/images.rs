use super::{LayoutError, PageOperation, PaintedPath, PathStroke, style_values};
use crate::{
    drawings::{content::ContentPlacement, wrap::Silhouette},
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
    /// The contours of the area within the clip that is shown, by the even-odd
    /// rule. An image that is not cut has none.
    pub contours: Vec<Vec<[f64; 2]>>,
    pub link: Option<String>,
}
#[derive(Clone)]
pub(super) struct ImageBlock {
    pub anchors: Vec<String>,
    description: String,
    pub image: Arc<PreparedImage>,
    pub width: f64,
    pub height: f64,
    /// The degrees by which the picture is turned about its centre.
    rotation: f64,
    content: Option<ContentPlacement>,
    pub before: f64,
    pub after: f64,
    pub alignment: String,
    /// Whether the picture keeps its size, whatever the width of its column.
    pub has_stated_size: bool,
    border: Option<PathStroke>,
    /// Whether the picture is turned over from side to side, and from top to
    /// bottom.
    flips: [bool; 2],
    /// The attributes that state to what the picture is cut.
    cut: Option<Properties>,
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
        // A stated size holds, even one that exceeds the column.
        let has_stated_size = dimension("width") > 0.0 || dimension("height") > 0.0;
        if !has_stated_size && width > maximum_width {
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
            .unwrap_or(0.0);
        let border =
            media::object(attributes, "border").and_then(super::drawings::geometry::stroke);
        let link = attributes
            .get("link")
            .map(crate::model::Value::to_text)
            .filter(|value| !value.is_empty());
        Ok(Self {
            anchors: Vec::new(),
            description: super::structure::description(attributes),
            image,
            width,
            height,
            has_stated_size,
            rotation: crate::drawings::rotation(attributes),
            content: ContentPlacement::resolve(attributes),
            before,
            after,
            alignment: media::image_alignment(attributes),
            border,
            flips: flips(attributes),
            cut: crate::drawings::pictures::is_cut(attributes).then(|| attributes.clone()),
            link,
        })
    }
    /// The size of the room that the picture takes with its border, once it is
    /// turned.
    pub fn room(&self) -> [f64; 2] {
        let border = self.border.as_ref().map_or(0.0, |stroke| stroke.width);
        let [.., width, height] = about([0.0, 0.0, self.width, self.height], border);
        crate::drawings::turned_size([width, height], self.rotation)
    }
    pub fn height(&self) -> f64 {
        self.room()[1]
    }
    /// The contours to which the picture is cut within a frame, turned over with it.
    pub fn contours(&self, [left, top, width, height]: [f64; 4]) -> Vec<Vec<[f64; 2]>> {
        let Some(attributes) = &self.cut else {
            return Vec::new();
        };
        let place = |[x, y]: [f64; 2]| {
            [
                left + if self.flips[0] { width - x } else { x },
                top + if self.flips[1] { height - y } else { y },
            ]
        };
        crate::drawings::pictures::contours(attributes, [width, height])
            .into_iter()
            .map(|contour| contour.into_iter().map(place).collect())
            .collect()
    }
    /// The edges of the room of the picture from the corner of its frame, and its outline there.
    pub fn outline(&self) -> ([f64; 4], Silhouette) {
        let [width, height] = self.room();
        let [left, top] = [(self.width - width) / 2.0, (self.height - height) / 2.0];
        let size = [self.width, self.height];
        let outline = if self.border.is_some() {
            Silhouette::upright_picture([width, height], Vec::new())
        } else {
            let contours = self.contours([0.0, 0.0, size[0], size[1]]);
            Silhouette::upright_picture(size, contours).turned(size, self.rotation, [left, top])
        };
        ([left, top, left + width, top + height], outline)
    }
    /// Places the picture with the corner of its frame, before that is turned, at
    /// a point of the page.
    pub fn place_frame(&self, left: f64, top: f64) -> Result<Vec<PageOperation>, LayoutError> {
        let [width, height] = self.room();
        let corner = [
            left - (width - self.width) / 2.0,
            top - (height - self.height) / 2.0,
        ];
        self.place(corner[0], width, corner[1])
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
        let contours = self.contours(bounds);
        let mut operations = vec![PageOperation::Image(Box::new(PositionedImage {
            image: self.image.clone(),
            bounds: self.content.map_or(bounds, |content| {
                content.bounds(bounds, [self.width, self.height])
            }),
            rotation: self.content.map_or(0.0, |content| content.rotation),
            clip: bounds,
            contours: contours.clone(),
            link: self.link.clone(),
        }))];
        if let Some(stroke) = &self.border {
            operations.extend(border(bounds, &contours, stroke, self.flips));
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
        let figure = super::Part::described(super::Role::Figure, self.description.clone());
        operations.insert(0, PageOperation::BeginPart(figure));
        operations.push(PageOperation::EndPart);
        Ok(operations)
    }
}
pub(super) fn flips(attributes: &Properties) -> [bool; 2] {
    ["flip_horizontal", "flip_vertical"].map(|name| media::boolean(attributes, name))
}
/// Returns the border of a picture with the stated bounds, or of the contours to
/// which it is cut.
pub(super) fn border(
    bounds: [f64; 4],
    contours: &[Vec<[f64; 2]>],
    stroke: &PathStroke,
    flips: [bool; 2],
) -> Vec<PageOperation> {
    if contours.is_empty() {
        return vec![frame_border(bounds, stroke.clone(), flips)];
    }
    contours
        .iter()
        .map(|contour| {
            PageOperation::Path(PaintedPath {
                points: crate::drawings::offset::outward(contour, contours, stroke.width / 2.0),
                further: Vec::new(),
                closed: true,
                fill: None,
                stroke: Some(stroke.clone()),
            })
        })
        .collect()
}
/// Returns the border about a frame. The dashes begin at
/// the upper left corner of the picture and run clockwise, and are turned over
/// with it.
fn frame_border(bounds: [f64; 4], stroke: PathStroke, flips: [bool; 2]) -> PageOperation {
    let bounds = about(bounds, stroke.width / 2.0);
    if stroke.dash.is_empty() || flips == [false; 2] {
        return PageOperation::PaintedRectangle {
            bounds,
            fill: None,
            stroke: Some(stroke),
        };
    }
    let [left, top, width, height] = bounds;
    let corner = |[across, down]: [bool; 2]| {
        [
            left + if across != flips[0] { width } else { 0.0 },
            top + if down != flips[1] { height } else { 0.0 },
        ]
    };
    PageOperation::Path(PaintedPath {
        points: [[false, false], [true, false], [true, true], [false, true]]
            .map(corner)
            .into(),
        further: Vec::new(),
        closed: true,
        fill: None,
        stroke: Some(stroke),
    })
}
/// Returns the rectangle that lies about another at the stated distance. Office
/// draws the border of a picture beyond its edges.
fn about([left, top, width, height]: [f64; 4], distance: f64) -> [f64; 4] {
    [
        left - distance,
        top - distance,
        width + 2.0 * distance,
        height + 2.0 * distance,
    ]
}
/// The paragraph that stands in place of a picture that cannot be shown.
pub(super) fn fallback(element: &Element) -> Element {
    let mut attributes = Properties::new();
    if let Some(spacing) = element.attributes.get("spacing") {
        attributes.insert("spacing".into(), spacing.clone());
    }
    Element {
        source_name: None,
        source_location: None,
        kind: crate::model::ElementKind::Paragraph,
        attributes,
        children: vec![crate::model::Content::Text(media::replacement(
            &element.attributes,
        ))],
    }
}

/// Loads the pictures within runs of text, none wider than the column. A picture that
/// cannot be read leaves its description.
pub(super) fn load_line_pictures(
    runs: &mut [super::TextRun],
    images: &ImageCatalog,
    maximum_width: f64,
) -> Result<(), LayoutError> {
    for run in runs {
        let Some(element) = &run.image else { continue };
        let Ok(image) = ImageBlock::prepare(element, images, maximum_width) else {
            continue;
        };
        let [width, height] = image.room();
        run.text = "\u{FFFC}".into();
        run.fixed_advance = Some(width);
        run.picture = Some(Arc::new(super::LinePicture {
            width,
            height,
            operations: image.place(0.0, width, 0.0)?,
        }));
    }
    Ok(())
}
