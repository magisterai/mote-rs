use super::{Error, check_attributes, xml};
use crate::{
    formatting::{ResolvedFont, StyleResolver},
    measurement::FontVariant,
    model::{Document, Value},
    office::{EmbeddedFonts, FontFiles},
};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub(super) fn run_fonts(document: &Document, reference: &str) -> Result<String, Error> {
    if reference.is_empty() {
        return Ok(String::new());
    }
    write_run_fonts(&resolve_run_fonts(document, reference))
}

fn resolve_run_fonts(document: &Document, reference: &str) -> ResolvedFont {
    let mut font = StyleResolver::new(document).resolve_font(reference);
    if !font.declared && reference.trim().eq_ignore_ascii_case("mono") {
        font.latin = Some("Courier New".into());
    }
    font
}

pub(super) fn default_run_fonts(document: &Document) -> Result<String, Error> {
    let reference = match document.defaults.get("default_font") {
        None => "Helvetica",
        Some(Value::String(reference)) if reference.is_empty() => "Helvetica",
        Some(Value::String(reference)) => reference,
        _ => {
            return Err(Error::InvalidValue(
                "default_font must be a string for DOCX output".into(),
            ));
        }
    };
    let mut font = resolve_run_fonts(document, reference);
    if font.latin.as_ref().is_none_or(String::is_empty) {
        font.latin = Some("Helvetica".into());
    }
    write_run_fonts(&font)
}

fn write_run_fonts(font: &ResolvedFont) -> Result<String, Error> {
    let mut attributes = String::new();
    for (name, typeface) in [
        ("ascii", &font.latin),
        ("hAnsi", &font.latin),
        ("eastAsia", &font.east_asian),
        ("cs", &font.complex_script),
    ] {
        if let Some(typeface) = typeface {
            attributes.push_str(&format!(" w:{name}=\"{}\"", xml::escape(typeface)?));
        }
    }
    Ok(if attributes.is_empty() {
        String::new()
    } else {
        format!("<w:rFonts{attributes}/>")
    })
}

/// The font table, and the files that it refers to by its relationships.
pub(super) struct FontTable {
    pub content: String,
    pub relationships: String,
    pub files: FontFiles,
}

pub(super) fn write_table(
    document: &Document,
    embedded: &EmbeddedFonts,
) -> Result<FontTable, Error> {
    let mut names: BTreeSet<String> = ["Aptos", "Aptos Display", "Courier New", "Helvetica"]
        .map(str::to_owned)
        .into_iter()
        .chain(embedded.keys().cloned())
        .collect();
    for declaration in document.fonts.values() {
        check_attributes(
            &declaration.properties,
            &[
                "latin",
                "east_asian",
                "complex_script",
                "word_line_height",
                "files",
            ],
            "font",
        );
        let font = StyleResolver::new(document).resolve_font(&declaration.name);
        for typeface in [font.latin, font.east_asian, font.complex_script]
            .into_iter()
            .flatten()
        {
            names.insert(typeface);
        }
    }
    let (mut content, mut relationships) = (String::new(), String::new());
    let mut files = Vec::new();
    for name in names {
        let mut faces = String::new();
        for (variant, bytes) in embedded.get(&name).into_iter().flatten() {
            let number = files.len() + 1;
            let element = match variant {
                FontVariant::Regular => "embedRegular",
                FontVariant::Bold => "embedBold",
                FontVariant::Italic => "embedItalic",
                FontVariant::BoldItalic => "embedBoldItalic",
            };
            let (key, file) = obfuscate(bytes);
            faces.push_str(&format!(
                r#"<w:{element} r:id="rId{number}" w:fontKey="{{{key}}}"/>"#
            ));
            relationships.push_str(&format!(
                r#"<Relationship Id="rId{number}" Type="{RELATIONSHIPS}/font" Target="fonts/font{number}.odttf"/>"#
            ));
            files.push((format!("word/fonts/font{number}.odttf"), file));
        }
        let name = xml::escape(&name)?;
        content.push_str(&if faces.is_empty() {
            format!(r#"<w:font w:name="{name}"/>"#)
        } else {
            format!(r#"<w:font w:name="{name}" xmlns:r="{RELATIONSHIPS}">{faces}</w:font>"#)
        });
    }
    Ok(FontTable {
        content: xml::word_part("fonts", &content),
        relationships: format!(
            r#"{}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{relationships}</Relationships>"#,
            xml::HEADER
        ),
        files,
    })
}

/// Word reads an embedded font whose first 32 bytes are combined with a key that
/// the table states. The key is taken from the font, so that equal documents
/// give equal files.
fn obfuscate(font: &[u8]) -> (String, Vec<u8>) {
    let key = Sha256::digest(font);
    let mut file = font.to_vec();
    for (index, byte) in file.iter_mut().take(32).enumerate() {
        *byte ^= key[15 - index % 16];
    }
    let hexadecimal: String = key[..16].iter().map(|byte| format!("{byte:02X}")).collect();
    let groups = [0..8, 8..12, 12..16, 16..20, 20..32].map(|range| &hexadecimal[range]);
    (groups.join("-"), file)
}
