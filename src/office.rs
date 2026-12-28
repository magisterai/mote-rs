//! What the Word and PowerPoint writers share: their options, and the font files
//! that a document carries for readers who lack them.
use crate::{
    layout::DocumentTextPlan,
    measurement::{FontResolver, FontVariant, TextMeasurer, embeddable_face},
    model::Document,
    presentation::font_name,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Clone, Copy, Default)]
pub struct OfficeOptions<'a> {
    /// The fonts that measure the text of pages without a body, whose objects
    /// stand at the places that every output gives them.
    pub fonts: Option<&'a dyn FontResolver>,
    /// Embed every face of the fonts in which the document sets text, so that a
    /// reader without them can show and edit it.
    pub embed_fonts: bool,
}

const VARIANTS: [FontVariant; 4] = [
    FontVariant::Regular,
    FontVariant::Bold,
    FontVariant::Italic,
    FontVariant::BoldItalic,
];

/// The faces of a font by the name that the document gives it.
pub(crate) type EmbeddedFonts = BTreeMap<String, Vec<(FontVariant, Arc<[u8]>)>>;

/// The parts of a package that hold fonts, by their names.
pub(crate) type FontFiles = Vec<(String, Vec<u8>)>;

/// Returns the faces of the fonts in which the plan sets text. A face that the
/// text needs and that cannot be embedded gives a warning.
pub(crate) fn embedded_fonts(
    document: &Document,
    plan: &DocumentTextPlan,
    measurer: &mut TextMeasurer<'_>,
    warnings: &mut Vec<String>,
) -> EmbeddedFonts {
    // Office brings the font of its equations along.
    let used: BTreeSet<(&str, FontVariant)> = plan
        .pages
        .iter()
        .flat_map(|page| page.text_lines())
        .flat_map(|line| &line.fragments)
        .filter(|fragment| fragment.formula.is_none())
        .map(|fragment| {
            let reference = match fragment.font.requested_name.as_str() {
                "" => "Helvetica",
                name if name.eq_ignore_ascii_case("mono") && !document.fonts.contains_key(name) => {
                    "Courier New"
                }
                name => name,
            };
            (reference, fragment.font.variant)
        })
        .collect();
    let references: BTreeSet<&str> = used.iter().map(|(reference, _)| *reference).collect();
    let mut embedded = EmbeddedFonts::new();
    for reference in references {
        let name = font_name(document, reference);
        let (mut faces, mut missing) = (Vec::new(), Vec::new());
        for variant in VARIANTS {
            match embeddable_face(&measurer.resolve(reference, variant), &name) {
                Some(bytes) => faces.push((variant, bytes)),
                None if used.contains(&(reference, variant)) => missing.push(variant.as_text()),
                None => {}
            }
        }
        if !missing.is_empty() {
            warnings.push(format!(
                "font {name:?} {} is not embedded: no TrueType file of that name permits it",
                missing.join(", ")
            ));
        }
        if !faces.is_empty() {
            embedded.entry(name).or_insert(faces);
        }
    }
    embedded
}
