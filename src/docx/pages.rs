//! Pages without a body. Word anchors each of their objects at its place on the
//! page, and sets its text as slides set theirs.
mod objects;
mod tables;
mod text;
use super::{Error, document::DocumentState, xml};
use crate::{
    measurement::TextMeasurer,
    media::ImageCatalog,
    model::{Content, Document, Element, ElementKind, Section},
    presentation::{Deck, Slide, Theme},
    source::AssetResolver,
};
use std::ffi::OsStr;

const FIRST_LAYER: usize = 251_658_240;

/// The planned pages of a document, in the order of the parts that hold them.
pub(super) struct Pages {
    slides: std::vec::IntoIter<Slide>,
    theme: Theme,
    images: ImageCatalog,
    pub warnings: Vec<String>,
}
/// What the objects of a page are written with.
struct Writer<'page, 'fonts> {
    document: &'page Document,
    theme: &'page Theme,
    images: &'page ImageCatalog,
    measurer: &'page mut TextMeasurer<'fonts>,
    state: &'page mut DocumentState,
}

/// The parts of a document that are not all text, and what is planned of them.
pub(super) struct Planned<'parts> {
    pub parts: &'parts [Section],
    /// The pages of the parts without a body.
    pub pages: Pages,
    /// What lies behind the pages of the others, for each part that has it.
    pub backdrops: &'parts [Option<Section>],
    pub backgrounds: Pages,
}

impl Pages {
    pub fn plan(
        document: &Document,
        parts: &[Section],
        (numbers, total): (&[usize], usize),
        measurer: &mut TextMeasurer<'_>,
        resolver: &dyn AssetResolver,
        source_name: Option<&OsStr>,
    ) -> Result<Self, Error> {
        let mut deck = if crate::presentation::pages::is_deck(document) {
            Deck::resolve(document, measurer)
        } else {
            Deck::of_pages(document, parts, numbers, total, measurer)
        }
        .map_err(Error::Unsupported)?;
        let images = ImageCatalog::load_selected(
            crate::presentation::images::elements(&deck),
            resolver,
            source_name,
        );
        deck.stack(document, measurer, &images)
            .map_err(Error::Unsupported)?;
        let mut warnings = deck.warnings;
        warnings.extend(images.warnings.iter().cloned());
        if deck
            .slides
            .iter()
            .any(|slide| !slide.metadata.notes.is_empty())
        {
            warnings.push(
                "DOCX leaves out speaker notes, for which a page of Word has no place".into(),
            );
        }
        Ok(Self {
            slides: deck.slides.into_iter(),
            theme: deck.theme,
            images,
            warnings,
        })
    }

    pub fn next_slide(&mut self) -> Option<Slide> {
        self.slides.next()
    }

    pub fn has_background(&self, slide: &Slide) -> bool {
        slide.background.is_stated() || self.theme.stated_background().is_some()
    }

    /// Writes the runs that anchor the background of a page. They belong into
    /// its header, since a shape behind the text of a page covers the header and
    /// the footer.
    pub fn background(
        &self,
        slide: &Slide,
        document: &Document,
        measurer: &mut TextMeasurer<'_>,
        state: &mut DocumentState,
    ) -> Result<String, Error> {
        let mut writer = self.writer(document, measurer, state);
        let mut anchors = String::new();
        for (index, background) in writer.background(slide)?.iter().enumerate() {
            anchors.push_str(&background.anchor(FIRST_LAYER + index * 1024, true));
        }
        Ok(anchors)
    }

    fn writer<'page, 'fonts>(
        &'page self,
        document: &'page Document,
        measurer: &'page mut TextMeasurer<'fonts>,
        state: &'page mut DocumentState,
    ) -> Writer<'page, 'fonts> {
        Writer {
            document,
            theme: &self.theme,
            images: &self.images,
            measurer,
            state,
        }
    }

    /// Writes the runs that anchor the objects of a page.
    pub fn write(
        &self,
        slide: &Slide,
        number: usize,
        document: &Document,
        measurer: &mut TextMeasurer<'_>,
        state: &mut DocumentState,
    ) -> Result<String, Error> {
        let mut writer = self.writer(document, measurer, state);
        let mut layer = FIRST_LAYER;
        let mut anchors = String::new();
        for child in &slide.element.children {
            let Content::Element(element) = child else {
                continue;
            };
            let object = match only_child(element, ElementKind::Table) {
                Some(table) => writer.table(element, table)?,
                None => writer.top_object(element)?,
            };
            anchors.push_str(&object.anchor(layer, false));
            layer += 1024;
        }
        for field in slide.metadata.fields(number) {
            let size = slide.size.map(|length| length as f64 / 12700.0);
            let field = field.native_box(size, &slide.metadata.text);
            anchors.push_str(&writer.top_object(&field)?.anchor(layer, false));
            layer += 1024;
        }
        Ok(anchors)
    }
}

/// The table, the picture or the chart that a box holds alone.
fn only_child(element: &Element, kind: ElementKind) -> Option<&Element> {
    match element.children.as_slice() {
        [Content::Element(child)] if element.kind == ElementKind::Box && child.kind == kind => {
            Some(child)
        }
        _ => None,
    }
}

/// A drawing that Word anchors on the page.
struct Anchored {
    identifier: usize,
    name: String,
    description: String,
    /// The place and the size of the frame, in drawing units.
    bounds: [i64; 4],
    declaration: String,
    /// The width of a border about the frame, for which Word needs a stated room.
    border: i64,
    uri: &'static str,
    graphic: String,
}
impl Anchored {
    fn anchor(&self, layer: usize, behind: bool) -> String {
        let [left, top, width, height] = self.bounds;
        let Self {
            identifier,
            name,
            description,
            declaration,
            border,
            uri,
            graphic,
            ..
        } = self;
        let behind = u8::from(behind);
        format!(
            r#"<w:r><w:drawing><wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="{layer}" behindDoc="{behind}" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="page"><wp:posOffset>{left}</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>{top}</wp:posOffset></wp:positionV><wp:extent cx="{width}" cy="{height}"/><wp:effectExtent l="{border}" t="{border}" r="{border}" b="{border}"/><wp:wrapNone/><wp:docPr id="{identifier}" name="{name}"{description}/><wp:cNvGraphicFramePr/><a:graphic><a:graphicData{declaration} uri="{uri}">{graphic}</a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#
        )
    }
}

fn named(element: &Element, kind: &str, identifier: usize) -> Result<String, Error> {
    let stated = crate::properties::text(&element.attributes, "name");
    xml::escape(&if stated.is_empty() {
        format!("{kind} {identifier}")
    } else {
        stated
    })
}
