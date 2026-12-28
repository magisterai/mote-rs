use super::RenderError;
use crate::measurement::{FontSelection, FontVariant};
use std::{collections::BTreeMap, sync::Arc};
use ttf_parser::{Face, Permissions};

pub(super) struct RasterFont {
    pub bytes: Arc<[u8]>,
    pub face_index: u32,
    pub fallback: bool,
}
#[derive(Default)]
pub(super) struct RasterFonts {
    fonts: BTreeMap<(String, FontVariant), RasterFont>,
}
impl RasterFonts {
    pub fn resolve(&mut self, selection: &FontSelection) -> Result<&RasterFont, RenderError> {
        let key = (
            selection
                .asset_name
                .as_ref()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| selection.family.clone()),
            selection.variant,
        );
        if !self.fonts.contains_key(&key) {
            let font = match &selection.bytes {
                Some(bytes) => RasterFont {
                    bytes: bytes.clone(),
                    face_index: 0,
                    fallback: false,
                },
                None => core_raster_font(&selection.family, selection.variant),
            };
            Face::parse(&font.bytes, font.face_index)
                .map_err(|_| RenderError::Invalid("invalid raster font".into()))?;
            self.fonts.insert(key.clone(), font);
        }
        Ok(&self.fonts[&key])
    }
}
/// The installed files that hold the outlines of a core font, in order of
/// preference, each with the index of its face. Word sets Helvetica in the face of
/// macOS, and Times and Courier in Times New Roman and Courier New.
fn core_font_files(family: &str, variant: FontVariant) -> [(String, u32); 2] {
    let (face_index, variant_name) = match variant {
        FontVariant::Regular => (0, ""),
        FontVariant::Bold => (1, " Bold"),
        FontVariant::Italic => (2, " Italic"),
        FontVariant::BoldItalic => (3, " Bold Italic"),
    };
    let system = (format!("/System/Library/Fonts/{family}.ttc"), face_index);
    let microsoft = |name| {
        let path = format!("/System/Library/Fonts/Supplemental/{name}{variant_name}.ttf");
        (path, 0)
    };
    match family {
        "Times" => [microsoft("Times New Roman"), system],
        "Courier" => [microsoft("Courier New"), system],
        _ => [system, microsoft("Arial")],
    }
}
/// Reads the first installed file of a core font whose face is accepted.
fn installed_core_font(
    family: &str,
    variant: FontVariant,
    accepts: impl Fn(&Face) -> bool,
) -> Option<RasterFont> {
    core_font_files(family, variant)
        .into_iter()
        .find_map(|(path, face_index)| {
            let bytes = std::fs::read(path).ok()?;
            Face::parse(&bytes, face_index)
                .is_ok_and(|face| accepts(&face))
                .then(|| RasterFont {
                    bytes: bytes.into(),
                    face_index,
                    fallback: false,
                })
        })
}
/// The installed outlines of a core font that state that a document may hold
/// them. The bundled outlines have other widths, so they do not stand in.
pub(super) fn embeddable_core_font(selection: &FontSelection) -> Option<RasterFont> {
    installed_core_font(&selection.family, selection.variant, |face| {
        face.is_subsetting_allowed()
            && matches!(
                face.permissions(),
                Some(Permissions::Installable | Permissions::Editable)
            )
    })
}
fn core_raster_font(family: &str, variant: FontVariant) -> RasterFont {
    installed_core_font(family, variant, |_| true).unwrap_or_else(|| RasterFont {
        bytes: Arc::from(bundled_font(variant)),
        face_index: 0,
        fallback: true,
    })
}
pub(super) fn bundled_font(variant: FontVariant) -> &'static [u8] {
    match variant {
        FontVariant::Regular => include_bytes!("../../assets/fonts/Go-Regular.ttf"),
        FontVariant::Bold => include_bytes!("../../assets/fonts/Go-Bold.ttf"),
        FontVariant::Italic => include_bytes!("../../assets/fonts/Go-Italic.ttf"),
        FontVariant::BoldItalic => include_bytes!("../../assets/fonts/Go-Bold-Italic.ttf"),
    }
}
pub(super) fn core_pdf_name(selection: &FontSelection) -> Result<&'static str, RenderError> {
    use FontVariant::*;
    Ok(match (selection.family.as_str(), selection.variant) {
        ("Helvetica", Regular) => "Helvetica",
        ("Helvetica", Bold) => "Helvetica-Bold",
        ("Helvetica", Italic) => "Helvetica-Oblique",
        ("Helvetica", BoldItalic) => "Helvetica-BoldOblique",
        ("Times", Regular) => "Times-Roman",
        ("Times", Bold) => "Times-Bold",
        ("Times", Italic) => "Times-Italic",
        ("Times", BoldItalic) => "Times-BoldItalic",
        ("Courier", Regular) => "Courier",
        ("Courier", Bold) => "Courier-Bold",
        ("Courier", Italic) => "Courier-Oblique",
        ("Courier", BoldItalic) => "Courier-BoldOblique",
        _ => {
            return Err(RenderError::Invalid(format!(
                "unknown core font {:?}",
                selection.family
            )));
        }
    })
}
