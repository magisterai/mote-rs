pub(crate) mod geometry;
mod shadow;
pub(crate) mod text;
use super::{LayoutError, PageOperation, TextPage, around::Obstacle};
use crate::{
    drawings::wrap::{self, Around, Silhouette},
    model::{Content, Element, ElementKind},
};

/// A shape or a group of a document, painted about the corner of its frame.
#[derive(Clone)]
pub(super) struct Drawing {
    content: TextPage,
    /// The warnings that a frame cuts off its text, each less the page.
    pub cut_off_text: Vec<CutOffText>,
    pub anchors: Vec<String>,
    /// The first corner of the frame of a fixed shape, at which its anchors lie.
    origin: [f64; 2],
    lies_behind: bool,
    /// The room that the drawing takes in the text, or nothing where the
    /// drawing is fixed on its page.
    pub flow: Option<Flow>,
    /// How the text runs about the drawing.
    pub wrapping: Option<Wrapping>,
    /// The height that the paragraph which holds the drawing takes in the text.
    pub anchor_height: f64,
}
#[derive(Clone)]
pub(super) struct Wrapping {
    around: Around,
    outline: Option<Silhouette>,
    /// The corner of the room from that of the frame, and the size of the room.
    corner: [f64; 2],
    size: [f64; 2],
    /// The side of the column at which a drawing without a place stands.
    side: Option<&'static str>,
}
impl Wrapping {
    fn of(
        element: &Element,
        [left, top, right, bottom]: [f64; 4],
        outline: Silhouette,
    ) -> Option<Self> {
        let around = wrap::around(&element.attributes)?;
        Some(Self {
            around,
            outline: (around == Around::Tight).then_some(outline),
            corner: [left, top],
            size: [right - left, bottom - top],
            side: wrap::floats(element).then(|| wrap::side(element)),
        })
    }
}
#[derive(Clone)]
pub(super) struct Flow {
    /// The size of the room, which holds the drawing and its parts as they are
    /// turned.
    pub width: f64,
    pub height: f64,
    /// The corner of the frame before it is turned, from that of the room.
    inset: [f64; 2],
    pub alignment: String,
    /// The space before and after the paragraph that holds the drawing in
    /// DOCX, which is a paragraph of the default style.
    pub before: f64,
    pub after: f64,
}
impl Flow {
    fn left(&self, column_left: f64, column_width: f64) -> f64 {
        column_left
            + match self.alignment.as_str() {
                "center" => (column_width - self.width) / 2.0,
                "right" => column_width - self.width,
                _ => 0.0,
            }
    }
}
#[derive(Clone)]
pub(super) struct CutOffText {
    described: String,
    fit: String,
}
impl CutOffText {
    pub fn warning(&self, page_number: usize) -> String {
        super::overflow::frame_text(
            &format!("{} on page {page_number}", self.described),
            &self.fit,
        )
    }
}
impl Drawing {
    pub fn prepare(
        element: &Element,
        styles: &super::LayoutStyleResolver<'_>,
        measurer: &mut crate::measurement::TextMeasurer<'_>,
    ) -> Result<Self, LayoutError> {
        let mut content = TextPage::default();
        let mut cut_off_text = Vec::new();
        paint(element, styles, measurer, &mut content, &mut cut_off_text)?;
        let points = |units: [i64; 2]| units.map(|value| value as f64 / 12700.0);
        let origin = if element.kind == ElementKind::Group {
            points(crate::drawings::group_corner(element))
        } else {
            let [left, top, ..] = geometry::rectangle(&element.attributes);
            [left, top]
        };
        let paragraph = styles.paragraph(&Element {
            source_name: None,
            source_location: None,
            kind: ElementKind::Paragraph,
            attributes: Default::default(),
            children: Vec::new(),
        });
        let room = crate::drawings::room(element);
        let [left, top, right, bottom] = room;
        let wrapping = Wrapping::of(element, room, Silhouette::of_drawing(element));
        let floats = wrapping
            .as_ref()
            .is_some_and(|wrapping| wrapping.side.is_some());
        Ok(Self {
            content,
            cut_off_text,
            anchors: Vec::new(),
            origin,
            lies_behind: crate::drawings::lies_behind(element),
            wrapping,
            anchor_height: super::document::DRAWING_HEIGHT,
            flow: (crate::drawings::flows(element) && !floats).then(|| Flow {
                width: right - left,
                height: bottom - top,
                inset: [-left, -top],
                before: paragraph.spacing_before,
                after: paragraph.spacing_after,
                // The alignment of a shape is that of its text.
                alignment: if element.kind == ElementKind::Group {
                    crate::properties::text(&element.attributes, "alignment")
                } else {
                    String::new()
                },
            }),
        })
    }
    /// A picture with a place of its own on its page.
    pub fn picture(
        mut image: super::images::ImageBlock,
        element: &Element,
        origin: [f64; 2],
    ) -> Result<Self, LayoutError> {
        image.alignment.clear();
        let [left, top] = origin;
        let (room, outline) = image.outline();
        Ok(Self {
            content: TextPage {
                operations: image.place_frame(left, top)?,
                ..TextPage::default()
            },
            cut_off_text: Vec::new(),
            anchors: std::mem::take(&mut image.anchors),
            origin,
            lies_behind: crate::drawings::lies_behind(element),
            flow: None,
            wrapping: Wrapping::of(element, room, outline),
            anchor_height: super::document::DRAWING_HEIGHT,
        })
    }
    /// A table beside which the text runs on.
    pub fn table(table: &super::tables::TablePlan, element: &Element) -> Result<Self, LayoutError> {
        let size = [table.width(), table.top_border() + table.height()];
        let [width, height] = size;
        Ok(Self {
            content: super::tables::flow::whole(table)?,
            cut_off_text: Vec::new(),
            anchors: table.anchors.clone(),
            origin: [0.0; 2],
            lies_behind: false,
            flow: None,
            wrapping: Wrapping::of(
                element,
                [0.0, 0.0, width, height],
                Silhouette::upright_picture(size, Vec::new()),
            ),
            // Word keeps a table that floats with the paragraph after it.
            anchor_height: 0.0,
        })
    }
    /// The height of the room of a drawing that floats, and nothing for any other.
    pub fn floating_height(&self) -> f64 {
        let wrapping = self
            .wrapping
            .as_ref()
            .filter(|wrapping| wrapping.side.is_some());
        wrapping.map_or(0.0, |wrapping| wrapping.size[1])
    }
    /// The corner at which a drawing that floats stands on its page, if its paragraph is at the
    /// height `top`, or nothing where the drawing has a place.
    pub fn floating_corner(&self, [left, right]: [f64; 2], top: f64) -> Option<[f64; 2]> {
        let wrapping = self.wrapping.as_ref()?;
        let free = right - left - wrapping.size[0];
        let across = match wrapping.side? {
            "center" => free / 2.0,
            "right" => free,
            _ => 0.0,
        };
        Some([
            left + across - wrapping.corner[0] - self.origin[0],
            top - wrapping.corner[1] - self.origin[1],
        ])
    }
    /// What the drawing takes of the page whose text runs about it, if it is painted from a
    /// corner.
    pub fn obstacle(&self, page: usize, corner: [f64; 2]) -> Option<Obstacle> {
        let wrapping = self.wrapping.as_ref()?;
        let [left, top] =
            [0, 1].map(|axis| corner[axis] + self.origin[axis] + wrapping.corner[axis]);
        let [width, height] = wrapping.size;
        Some(Obstacle {
            page,
            room: [left, top, width, height],
            around: wrapping.around,
            outline: wrapping.outline.clone(),
            reaches_back: wrapping.side.is_none(),
            has_place: wrapping.side.is_none(),
        })
    }
    /// Paints a fixed drawing at the place that its source states, measured from a
    /// corner of the page.
    pub fn place(&self, page: &mut TextPage, corner: [f64; 2]) {
        let origin = [0, 1].map(|axis| self.origin[axis] + corner[axis]);
        page.place_anchors(&self.anchors, origin);
        let mut content = TextPage::default();
        content.append_content_at(self.content.clone().with_own_parts(), corner);
        if self.lies_behind {
            page.behind.push(content);
        } else {
            page.in_front.push(content);
        }
    }
    /// Paints a drawing of the text with the corner of its frame at the top of
    /// its room in a column.
    pub fn place_in_flow(
        &self,
        flow: &Flow,
        page: &mut TextPage,
        column_left: f64,
        column_width: f64,
        top: f64,
    ) {
        let corner = [
            flow.left(column_left, column_width) + flow.inset[0],
            top + flow.inset[1],
        ];
        page.place_anchors(&self.anchors, corner);
        page.append_content_at(self.content.clone().with_own_parts(), corner);
    }
}

/// Paints an object about the corner of its container: a shape at the place of
/// its position, and the objects of a group about the corner of the group.
fn paint(
    element: &Element,
    styles: &super::LayoutStyleResolver<'_>,
    measurer: &mut crate::measurement::TextMeasurer<'_>,
    page: &mut TextPage,
    cut_off_text: &mut Vec<CutOffText>,
) -> Result<(), LayoutError> {
    let rotation = crate::drawings::rotation(&element.attributes);
    let rotate = |page: &mut TextPage, center: [f64; 2]| {
        if rotation != 0.0 {
            page.operations.push(PageOperation::PushRotation {
                degrees: rotation,
                center,
            });
        }
    };
    match element.kind {
        ElementKind::Group => {
            let mut objects = TextPage::default();
            for child in &element.children {
                if let Content::Element(child) = child {
                    paint(child, styles, measurer, &mut objects, cut_off_text)?;
                }
            }
            let points = |units: [i64; 2]| units.map(|value| value as f64 / 12700.0);
            let corner = points(crate::drawings::group_corner(element));
            let size = points(crate::drawings::group_size(element));
            rotate(page, [corner[0] + size[0] / 2.0, corner[1] + size[1] / 2.0]);
            page.append_content_at(objects, corner);
        }
        ElementKind::Line => {
            page.operations
                .extend(super::presentation::shapes::connector(&element.attributes));
            return Ok(());
        }
        ElementKind::Shape => {
            let bounds = geometry::rectangle(&element.attributes);
            let fitted = if bounds[2] > 0.0 && bounds[3] > 0.0 {
                text::prepare(element, styles, measurer)?
            } else {
                super::drawing_text::FittedText::empty()
            };
            if fitted.is_cut_off() {
                cut_off_text.push(CutOffText {
                    described: super::overflow::document_shape(element),
                    fit: super::overflow::text_fit(element),
                });
            }
            super::structure::paint_shape(element, page, geometry::shape(&element.attributes));
            rotate(
                page,
                [bounds[0] + bounds[2] / 2.0, bounds[1] + bounds[3] / 2.0],
            );
            page.append_content(fitted.page);
        }
        // A document sets no box; the support warnings report one in a group.
        _ => return Ok(()),
    }
    if rotation != 0.0 {
        page.operations.push(PageOperation::PopRotation);
    }
    Ok(())
}
