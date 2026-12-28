//! The fonts that a presentation carries, in the Embedded OpenType form that
//! PowerPoint reads.
use super::{Error, escape, package::Relationship};
use crate::{
    measurement::FontVariant,
    office::{EmbeddedFonts, FontFiles},
};
use ttf_parser::{Face, Tag};

pub(super) const CONTENT_TYPE: &str =
    r#"<Default Extension="fntdata" ContentType="application/x-fontdata"/>"#;

/// Returns the list of the fonts for the presentation part, adds a relationship
/// for each face, and returns the files.
pub(super) fn write(
    fonts: &EmbeddedFonts,
    relations: &mut Vec<Relationship>,
) -> Result<(String, FontFiles), Error> {
    let mut files = Vec::new();
    if fonts.is_empty() {
        return Ok((String::new(), files));
    }
    let mut list = String::from("<p:embeddedFontLst>");
    for (name, faces) in fonts {
        list.push_str(&format!(
            r#"<p:embeddedFont><p:font typeface="{}"/>"#,
            escape(name)?
        ));
        for (variant, bytes) in faces {
            let file = format!("fonts/font{}.fntdata", files.len() + 1);
            let element = match variant {
                FontVariant::Regular => "regular",
                FontVariant::Bold => "bold",
                FontVariant::Italic => "italic",
                FontVariant::BoldItalic => "boldItalic",
            };
            relations.push(Relationship {
                kind: "font",
                target: file.clone(),
                external: false,
            });
            list.push_str(&format!(r#"<p:{element} r:id="rId{}"/>"#, relations.len()));
            let content = embedded_open_type(bytes)
                .ok_or_else(|| Error(format!("the font {name} states no OS/2 table")))?;
            files.push((format!("ppt/{file}"), content));
        }
        list.push_str("</p:embeddedFont>");
    }
    list.push_str("</p:embeddedFontLst>");
    Ok((list, files))
}

/// Sets the header of the Embedded OpenType format, version 2.1, before a font
/// that is neither compressed nor reduced to a subset. The header repeats figures
/// of the font in little-endian order.
fn embedded_open_type(font: &[u8]) -> Option<Vec<u8>> {
    let face = Face::parse(font, 0).ok()?;
    let table = |tag| face.raw_face().table(Tag::from_bytes(tag));
    let (metrics, head) = (table(b"OS/2")?, table(b"head")?);
    let short = |offset: usize| -> Option<[u8; 2]> {
        let bytes = metrics.get(offset..offset + 2)?;
        Some([bytes[1], bytes[0]])
    };
    let long = |table: &[u8], offset: usize| -> Option<[u8; 4]> {
        let bytes: [u8; 4] = table.get(offset..offset + 4)?.try_into().ok()?;
        Some(u32::from_be_bytes(bytes).to_le_bytes())
    };
    let mut header = Vec::new();
    header.extend(metrics.get(32..42)?); // PANOSE
    header.extend([1, u8::from(face.is_italic())]); // default character set
    header.extend(short(4)?); // weight
    header.extend([0; 2]);
    header.extend(short(8)?); // permissions
    header.extend(0x504c_u16.to_le_bytes());
    for offset in [42, 46, 50, 54] {
        header.extend(long(metrics, offset)?); // Unicode ranges
    }
    for offset in [78, 82] {
        header.extend(long(metrics, offset).unwrap_or_default()); // code pages
    }
    header.extend(long(head, 8)?); // checksum adjustment
    header.extend([0; 16]);
    for identifier in [1, 2, 5, 4] {
        let name: Vec<u8> = face
            .names()
            .into_iter()
            .filter(|name| name.name_id == identifier)
            .find_map(|name| name.to_string())
            .unwrap_or_default()
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        header.extend([0; 2]);
        header.extend(u16::try_from(name.len()).ok()?.to_le_bytes());
        header.extend(name);
    }
    header.extend([0; 4]); // no root string
    let length = |bytes: usize| u32::try_from(bytes).ok().map(u32::to_le_bytes);
    let mut output = Vec::with_capacity(16 + header.len() + font.len());
    output.extend(length(16 + header.len() + font.len())?);
    output.extend(length(font.len())?);
    output.extend(0x0002_0001_u32.to_le_bytes());
    output.extend([0; 4]); // no processing
    output.extend(header);
    output.extend(font);
    Some(output)
}
