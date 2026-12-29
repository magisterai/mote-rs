//! Editable Word document generation. Layout and pagination are performed by Word.

mod block_content;
mod block_quotes;
pub(crate) mod builtin_styles;
mod captions;
mod charts;
mod comments;
mod configuration;
mod controls;
mod diagnostics;
mod document;
mod fonts;
mod headings;
mod images;
mod list_layout;
mod lists;
mod math;
mod notes;
mod numbering;
mod package;
mod pages;
mod paragraph_properties;
mod paragraphs;
mod references;
mod resources;
mod run_properties;
mod runs;
mod sections;
mod shapes;
mod shrunk_text;
mod styles;
mod tables;
mod values;
mod whitespace;
mod xml;

use crate::model::{Document, Properties};
use crate::office::{EmbeddedFonts, OfficeOptions, embedded_fonts};
use std::{error::Error as StandardError, fmt};

#[derive(Debug)]
pub enum Error {
    Unsupported(String),
    InvalidValue(String),
    Io(std::io::Error),
    Archive(zip::result::ZipError),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(message) => write!(formatter, "DOCX does not yet support {message}"),
            Self::InvalidValue(message) => formatter.write_str(message),
            Self::Io(error) => error.fmt(formatter),
            Self::Archive(error) => error.fmt(formatter),
        }
    }
}

impl StandardError for Error {
    fn source(&self) -> Option<&(dyn StandardError + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Archive(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}
impl From<zip::result::ZipError> for Error {
    fn from(error: zip::result::ZipError) -> Self {
        Self::Archive(error)
    }
}

/// Generate a complete package in memory. Unsupported content fails before a
/// caller needs to create or replace an output file. The authored model is unchanged.
///
/// An image is read through a resolver confined to the current process
/// directory. A caller that compiles untrusted source, or whose directory holds
/// anything a source must not read, calls [`emit_with_assets`] with the
/// resolver of the compilation instead.
pub fn emit(document: &Document) -> Result<Vec<u8>, Error> {
    let resolver = crate::source::FileAssetResolver::new(".")?;
    Ok(emit_with_assets(document, &resolver, None)?.bytes)
}

pub struct GeneratedPackage {
    pub bytes: Vec<u8>,
    pub warnings: Vec<String>,
}

/// Resolve media once and retain diagnostics separately from the generated package.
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
    crate::charts::validate_document(document)
        .map_err(|error| Error::InvalidValue(error.to_string()))?;
    let document = &*crate::presentation::pages::with_font(document);
    let mut pages = crate::contents::Pages::new();
    if crate::contents::is_stated(document) {
        let plan = crate::render::plan_with_fonts(document, resolver, source_name, options.fonts)
            .map_err(|error| Error::Unsupported(error.to_string()))?;
        pages = crate::contents::pages(&plan.output);
    }
    let filled = crate::contents::resolve(document, &pages, crate::contents::Unplaced::Awaited);
    let document = &*filled.document;
    let document = &*crate::text_effects::resolved(document, true);
    let (document, contained) = crate::containment::contained(document);
    let document = &*document;
    let fonts = options.fonts;
    let mut measurer = crate::measurement::TextMeasurer::new(document, resolver, source_name);
    if let Some(fonts) = fonts {
        measurer = measurer.with_font_resolver(fonts);
    }
    let document = tables::measured::stated(document, &mut measurer, || {
        let sections = crate::presentation::pages::sections(document);
        crate::media::ImageCatalog::load(&sections, resolver, source_name, &Default::default())
    })?;
    let document = shrunk_text::stated(&document, &mut measurer)?;
    let document = &*document;
    let (mut embedded, mut font_warnings) = (EmbeddedFonts::new(), Vec::new());
    if options.embed_fonts {
        let plan = crate::render::plan_with_fonts(document, resolver, source_name, fonts)
            .map_err(|error| Error::Unsupported(error.to_string()))?;
        embedded = embedded_fonts(document, &plan.output, &mut measurer, &mut font_warnings);
    }
    diagnostics::begin();
    let styles = styles::Styles::new(document)?;
    let font_table = fonts::write_table(document, &embedded)?;
    let styles_xml = styles.write()?;
    let mut state = document::DocumentState::default();
    state.resources.warnings = diagnostics::collect(document);
    state.resources.warnings.append(&mut font_warnings);
    state.resources.warnings.extend(contained);
    state.resources.warnings.extend(filled.warnings);
    state.resources.anchors = crate::references::Catalog::build(document);
    let whole = crate::presentation::pages::sections(document);
    let divided = crate::presentation::pages::parts(document);
    let parts = divided.as_deref().unwrap_or(&whole);
    state.resources.images =
        crate::media::ImageCatalog::load(parts, resolver, source_name, &Default::default());
    let backdrops = crate::presentation::pages::backdrops(document, parts);
    let stated: Vec<_> = backdrops.iter().flatten().cloned().collect();
    let mut planned = None;
    if divided.is_some() || !stated.is_empty() {
        let (numbers, total) =
            crate::render::page_numbers(document, parts, resolver, source_name, fonts)
                .map_err(|error| Error::Unsupported(error.to_string()))?;
        let mut plan = |parts: &[crate::model::Section], numbers: &[usize]| {
            let numbers = (numbers, total);
            pages::Pages::plan(
                document,
                parts,
                numbers,
                &mut measurer,
                resolver,
                source_name,
            )
        };
        planned = Some(pages::Planned {
            parts,
            pages: plan(parts, &numbers)?,
            backdrops: &backdrops,
            backgrounds: plan(&stated, &[])?,
        });
    }
    if let Some(planned) = &mut planned {
        let warnings = &mut state.resources.warnings;
        warnings.append(&mut planned.pages.warnings);
        warnings.append(&mut planned.backgrounds.warnings);
    }
    let body = document::write_document(document, planned, &mut measurer, &styles, &mut state)?;
    notes::write_parts(&styles, &mut state)?;
    comments::write_part(&styles, &mut state)?;
    let bytes = package::write(
        &document.metadata,
        &body,
        &styles_xml,
        &font_table,
        &state.numbering.write()?,
        &state.resources.relationships()?,
        &state.resources,
    )?;
    state.resources.warnings.extend(
        state
            .resources
            .images
            .warnings
            .into_iter()
            .map(|warning| format!("{warning}; emitted placeholder text")),
    );
    state.resources.warnings.extend(diagnostics::finish());
    state.resources.warnings.sort();
    state.resources.warnings.dedup();
    Ok(GeneratedPackage {
        bytes,
        warnings: state.resources.warnings,
    })
}

/// A name without a Word mapping is reported and passed over, as the native and
/// the presentation outputs pass it over. Only a value that cannot be used fails.
fn check_attributes(properties: &Properties, supported: &[&str], path: &str) {
    for name in properties.keys() {
        if !supported.contains(&name.as_str()) {
            diagnostics::ignore(path, name, "the name has no Word mapping");
        }
    }
}
