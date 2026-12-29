//! Editable PresentationML packages for explicit slides and positioned content.
mod boxes;
mod charts;
mod fonts;
mod groups;
mod notes;
mod numbering;
mod package;
mod pictures;
mod shapes;
mod tables;
mod text;
mod timing;
use crate::office::{EmbeddedFonts, OfficeOptions, embedded_fonts};
use crate::{
    contents,
    model::Document,
    presentation::{Deck, pages},
};
use std::fmt;

#[derive(Debug)]
pub struct Error(String);
impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
impl std::error::Error for Error {}
impl From<crate::xml::InvalidCharacter> for Error {
    fn from(error: crate::xml::InvalidCharacter) -> Self {
        Self(error.to_string())
    }
}
impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self(error.to_string())
    }
}
impl From<zip::result::ZipError> for Error {
    fn from(error: zip::result::ZipError) -> Self {
        Self(error.to_string())
    }
}
pub struct GeneratedPackage {
    pub bytes: Vec<u8>,
    pub warnings: Vec<String>,
}
/// Generates a package whose images and font assets are read through a
/// resolver confined to the current process directory. A caller that compiles
/// untrusted source, or whose directory holds anything a source must not read,
/// calls [`emit_with_assets`] with the resolver of the compilation instead.
pub fn emit(document: &Document) -> Result<Vec<u8>, Error> {
    Ok(emit_with_warnings(document)?.bytes)
}
/// Generates a package as [`emit`] does and returns its warnings.
pub fn emit_with_warnings(document: &Document) -> Result<GeneratedPackage, Error> {
    let resolver = crate::source::FileAssetResolver::from_current_directory()?;
    emit_with_assets(document, &resolver, None)
}
/// Font assets used for shared text fitting resolve relative to the source.
pub fn emit_with_assets(
    document: &Document,
    resolver: &dyn crate::source::AssetResolver,
    source_name: Option<&std::ffi::OsStr>,
) -> Result<GeneratedPackage, Error> {
    let fonts = crate::measurement::SystemFontResolver::new();
    let options = OfficeOptions {
        fonts: Some(&fonts),
        ..Default::default()
    };
    emit_with_options(document, resolver, source_name, &options)
}
pub fn emit_with_options(
    document: &Document,
    resolver: &dyn crate::source::AssetResolver,
    source_name: Option<&std::ffi::OsStr>,
    options: &OfficeOptions<'_>,
) -> Result<GeneratedPackage, Error> {
    crate::charts::validate_document(document).map_err(|error| Error(error.to_string()))?;
    let document = pages::slides_of(document);
    let document = pages::with_font(&document);
    let labelled = contents::resolve(&document, &Default::default(), contents::Unplaced::Awaited);
    let parts = pages::parts(&labelled.document).unwrap_or_default();
    let slides = parts.iter().filter(|part| part.body == Some(false));
    let numbers = slides.enumerate().flat_map(|(index, slide)| {
        let labels = contents::labels(&slide.content);
        labels.into_iter().map(move |label| (label, index + 1))
    });
    let filled = contents::resolve(&document, &numbers.collect(), contents::Unplaced::Omitted);
    let document = crate::text_effects::resolved(&filled.document, false);
    let (document, contained) = crate::containment::contained(&document);
    let document = &*document;
    let mut measurer = crate::measurement::TextMeasurer::new(document, resolver, source_name);
    if let Some(fonts) = options.fonts {
        measurer = measurer.with_font_resolver(fonts);
    }
    let parts = pages::parts(document).unwrap_or_default();
    let of_stories = crate::media::ImageCatalog::load_stories(&parts, resolver, source_name);
    let mut deck = Deck::resolve(document, &mut measurer, &of_stories).map_err(Error)?;
    deck.warnings.extend(contained);
    deck.warnings.extend(filled.warnings);
    let images = crate::media::ImageCatalog::load_selected(
        crate::presentation::images::elements(&deck),
        resolver,
        source_name,
    );
    deck.stack(document, &mut measurer, &images)
        .map_err(Error)?;
    let mut fonts = EmbeddedFonts::new();
    if options.embed_fonts {
        let plan = crate::render::plan_with_fonts(document, resolver, source_name, options.fonts)
            .map_err(|error| Error(error.to_string()))?;
        fonts = embedded_fonts(document, &plan.output, &mut measurer, &mut deck.warnings);
    }
    let bytes = package::write(document, &mut deck, &mut measurer, &images, &fonts)?;
    deck.warnings.extend(images.warnings);
    deck.warnings.sort();
    deck.warnings.dedup();
    Ok(GeneratedPackage {
        bytes,
        warnings: deck.warnings,
    })
}
fn escape(value: &str) -> Result<String, Error> {
    Ok(crate::xml::escape(value)?)
}
use crate::xml::PRESENTATION_ROOT_ATTRIBUTES as ROOT_ATTRIBUTES;
const GROUP: &str = r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"#;
