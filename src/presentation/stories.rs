//! The headers and the footers of slides: a box for each run of their text, and one
//! for each of their pictures, where a document places them.
use super::{pages, stacks};
use crate::{
    layout::PageGeometry,
    measurement::TextMeasurer,
    media::ImageCatalog,
    model::{Content, Document, Element, ElementKind, HeaderFooter, Properties, Value},
};

pub(super) struct Story {
    object: Element,
    place: Place,
    is_header: bool,
}

enum Place {
    /// Where the first line of a header or the last line of a footer stands.
    Baseline(f64),
    /// The bounds of a picture in points.
    Bounds([f64; 4]),
}

/// Parts a header or a footer at its pictures.
pub(super) fn pieces(
    story: &HeaderFooter,
    is_header: bool,
    place: (PageGeometry, usize, usize),
    document: &Document,
    measurer: &mut TextMeasurer<'_>,
    images: &ImageCatalog,
) -> Result<Vec<Story>, String> {
    let mut places = |story: &HeaderFooter| {
        crate::layout::stories::places(story, is_header, place, document, measurer, images)
            .map_err(|error| error.to_string())
    };
    let whole = places(story)?;
    let (mut baselines, mut pictures) = (whole.baselines.into_iter(), whole.pictures.into_iter());
    let mut output = Vec::new();
    for piece in story
        .content
        .chunk_by(|first, second| picture(first).is_none() && picture(second).is_none())
    {
        if let Some(image) = picture(&piece[0]) {
            let Some(bounds) = pictures.next() else {
                continue;
            };
            output.push(Story {
                object: Element {
                    kind: ElementKind::Box,
                    attributes: Properties::from([("fit".into(), Value::String("stretch".into()))]),
                    ..pages::blank(vec![Content::Element(image.clone().into())])
                },
                place: Place::Bounds(bounds),
                is_header,
            });
            continue;
        }
        let part = HeaderFooter {
            content: piece.to_vec(),
            ..story.clone()
        };
        let count = places(&part)?.baselines.len();
        let lines: Vec<f64> = baselines.by_ref().take(count).collect();
        let baseline = if is_header {
            lines.first()
        } else {
            lines.last()
        };
        if let Some(baseline) = baseline {
            output.push(Story {
                object: pages::story(document, part.content, is_header),
                place: Place::Baseline(*baseline),
                is_header,
            });
        }
    }
    Ok(output)
}

fn picture(node: &Content) -> Option<&Element> {
    match node {
        Content::Element(element) if element.kind == ElementKind::Image => Some(element),
        _ => None,
    }
}

impl Story {
    pub fn picture(&self) -> Option<&Element> {
        super::images::child(&self.object)
    }

    pub fn is_footer_text(&self) -> bool {
        !self.is_header && self.picture().is_none()
    }

    /// The box at its place, in drawing units.
    pub fn placed(
        mut self,
        [left, _, width, _]: [i64; 4],
        measures: &mut stacks::Measures<'_, '_>,
    ) -> Result<Element, String> {
        let bounds = match self.place {
            Place::Bounds(bounds) => bounds.map(stacks::units),
            Place::Baseline(baseline) => {
                let height = stacks::fit_height(&mut self.object, [left, 0, width], measures)?;
                let own = measures.baselines(&self.object)?;
                let own = if self.is_header {
                    own.first()
                } else {
                    own.last()
                };
                let top = stacks::units(baseline - own.copied().unwrap_or(baseline));
                [left, top, width, height]
            }
        };
        let position = stacks::position(bounds);
        self.object.attributes.insert("position".into(), position);
        Ok(self.object)
    }
}
