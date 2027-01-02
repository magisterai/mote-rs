use super::{Objects, PdfOptions, RenderError, compress};
use crate::{
    layout::DocumentTextPlan,
    measurement::{FontSelection, win_ansi},
    render::fonts::{core_pdf_name, embeddable_core_font},
};
use pdf_writer::{
    Filter, Finish, Name, Pdf, Rect, Ref, Str,
    types::{CidFontType, FontFlags, SystemInfo, UnicodeCmap},
};
use std::collections::{BTreeMap, BTreeSet};
use subsetter::GlyphRemapper;
use ttf_parser::{Face, Tag};

pub(super) struct Font {
    pub selection: FontSelection,
    pub resource: String,
    pub reference: Ref,
    codes: BTreeMap<char, u16>,
    glyph_codes: BTreeMap<u16, u16>,
}
impl Font {
    pub fn glyph_code(&self, glyph: u16) -> Result<u16, RenderError> {
        self.glyph_codes.get(&glyph).copied().ok_or_else(|| {
            RenderError::Invalid(format!("missing PDF mapping for math glyph {glyph}"))
        })
    }
    pub fn code(&self, character: char) -> Result<u16, RenderError> {
        self.codes.get(&character).copied().ok_or_else(|| {
            RenderError::Invalid(format!(
                "missing PDF character mapping for U+{:04X}",
                character as u32
            ))
        })
    }
    /// Encodes the text of a core font, with two bytes a character if the font
    /// is embedded and in WinAnsi if the document only names it.
    pub fn core_text(&self, text: &str) -> Result<Vec<u8>, RenderError> {
        if !self.codes.is_empty() {
            let codes = text.chars().map(|character| self.code(character));
            return Ok(codes
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .flat_map(u16::to_be_bytes)
                .collect());
        }
        text.chars()
            .map(|character| {
                win_ansi(character)
                    .ok_or_else(|| RenderError::Invalid("unprepared core-font text".into()))
            })
            .collect()
    }
}
fn selection<'a>(selections: &'a mut Vec<Selection>, font: &FontSelection) -> &'a mut Selection {
    match selections.iter().position(|entry| entry.selection == *font) {
        Some(index) => &mut selections[index],
        None => {
            selections.push(Selection {
                selection: font.clone(),
                characters: BTreeSet::new(),
                glyphs: BTreeMap::new(),
            });
            selections.last_mut().expect("a selection was pushed")
        }
    }
}
pub(super) struct Fonts {
    pub entries: Vec<Font>,
    /// Whether the file holds every font.
    pub are_embedded: bool,
}
impl Fonts {
    pub fn find(&self, selection: &FontSelection) -> Result<&Font, RenderError> {
        self.entries
            .iter()
            .find(|font| font.selection == *selection)
            .ok_or_else(|| RenderError::Invalid("unregistered PDF font".into()))
    }
    pub fn write(
        plan: &DocumentTextPlan,
        document: &mut Pdf,
        objects: &mut Objects,
        options: &PdfOptions,
        warnings: &mut Vec<String>,
    ) -> Result<Self, RenderError> {
        let mut selections: Vec<Selection> = Vec::new();
        for fragment in plan
            .pages
            .iter()
            .flat_map(|page| page.text_lines())
            .flat_map(|line| &line.fragments)
        {
            let entry = selection(&mut selections, &fragment.font);
            match &fragment.formula {
                Some(formula) => {
                    for glyph in &formula.glyphs {
                        let entry = match (&formula.text_font, glyph.in_text_font) {
                            (Some(text_font), true) => selection(&mut selections, text_font),
                            _ => selection(&mut selections, &formula.font),
                        };
                        let text = entry.glyphs.entry(glyph.glyph).or_default();
                        if text.is_empty() {
                            text.clone_from(&glyph.text);
                        }
                    }
                }
                None => entry.characters.extend(fragment.text.chars()),
            }
        }
        let mut entries = Vec::new();
        let mut are_embedded = true;
        for (index, entry) in selections.into_iter().enumerate() {
            let reference = objects.allocate();
            let embeds_core = options.embed_core_fonts && entry.selection.bytes.is_none();
            let core = embeds_core
                .then(|| embeddable_core_font(&entry.selection))
                .flatten();
            if embeds_core && core.is_none() {
                warnings.push(format!(
                    "{} {} is not embedded: no installed font file with its widths permits it",
                    entry.selection.family,
                    entry.selection.variant.as_text()
                ));
            }
            let own = entry.selection.bytes.as_ref().map(|bytes| (bytes, 0));
            let file = own.or(core.as_ref().map(|font| (&font.bytes, font.face_index)));
            are_embedded &= file.is_some();
            let (codes, glyph_codes) = if let Some((bytes, face_index)) = file {
                embed_font(
                    document, objects, reference, bytes, face_index, &entry, index,
                )?
            } else {
                // The widths of the layout are stated, since a reader's own can differ.
                let codes: BTreeMap<u8, f32> = entry
                    .characters
                    .iter()
                    .filter_map(|character| {
                        let width = entry.selection.core_width(*character)?;
                        Some((win_ansi(*character)?, f32::from(width)))
                    })
                    .collect();
                let mut font = document.type1_font(reference);
                font.base_font(Name(core_pdf_name(&entry.selection)?.as_bytes()))
                    .encoding_predefined(Name(b"WinAnsiEncoding"));
                if let (Some((first, _)), Some((last, _))) =
                    (codes.first_key_value(), codes.last_key_value())
                {
                    font.first_char(*first).last_char(*last).widths(
                        (*first..=*last).map(|code| codes.get(&code).copied().unwrap_or_default()),
                    );
                }
                font.finish();
                Default::default()
            };
            entries.push(Font {
                selection: entry.selection,
                resource: format!("F{}", index + 1),
                reference,
                codes,
                glyph_codes,
            });
        }
        Ok(Self {
            entries,
            are_embedded,
        })
    }
}
/// The characters of a font's text and the glyphs its equations address.
struct Selection {
    selection: FontSelection,
    characters: BTreeSet<char>,
    glyphs: BTreeMap<u16, String>,
}
type Codes = (BTreeMap<char, u16>, BTreeMap<u16, u16>);
fn embed_font(
    document: &mut Pdf,
    objects: &mut Objects,
    reference: Ref,
    bytes: &[u8],
    face_index: u32,
    entry: &Selection,
    index: usize,
) -> Result<Codes, RenderError> {
    let characters = &entry.characters;
    let face = Face::parse(bytes, face_index)
        .map_err(|_| RenderError::Invalid("invalid PDF font".into()))?;
    let mut remapper = GlyphRemapper::new();
    let mut codes = BTreeMap::new();
    for character in characters {
        let glyph = face
            .glyph_index(*character)
            .ok_or_else(|| RenderError::Invalid("unprepared embedded-font text".into()))?;
        codes.insert(*character, remapper.remap(glyph.0));
    }
    let glyph_codes: BTreeMap<u16, u16> = entry
        .glyphs
        .keys()
        .map(|glyph| (*glyph, remapper.remap(*glyph)))
        .collect();
    let subset = subsetter::subset(bytes, face_index, &remapper)
        .map_err(|error| RenderError::Invalid(format!("font subsetting failed: {error:?}")))?;
    let compact = face.tables().cff.is_some();
    let program = if compact {
        ttf_parser::RawFace::parse(&subset, 0)
            .map_err(|_| RenderError::Invalid("invalid font subset".into()))?
            .table(Tag::from_bytes(b"CFF "))
            .ok_or_else(|| RenderError::Invalid("CFF subset lacks outlines".into()))?
    } else {
        &subset
    };
    let descendant = objects.allocate();
    let descriptor = objects.allocate();
    let stream = objects.allocate();
    let unicode = objects.allocate();
    let name = format!("MOTEAA+NativeFont{index}");
    document
        .type0_font(reference)
        .base_font(Name(name.as_bytes()))
        .encoding_predefined(Name(b"Identity-H"))
        .descendant_font(descendant)
        .to_unicode(unicode);
    let info = SystemInfo {
        registry: Str(b"Adobe"),
        ordering: Str(b"Identity"),
        supplement: 0,
    };
    let mut cid = document.cid_font(descendant);
    cid.subtype(if compact {
        CidFontType::Type0
    } else {
        CidFontType::Type2
    })
    .base_font(Name(name.as_bytes()))
    .system_info(info)
    .font_descriptor(descriptor)
    .default_width(0.0);
    if !compact {
        cid.cid_to_gid_map_predefined(Name(b"Identity"));
    }
    let scale = 1000.0 / f64::from(face.units_per_em());
    let mut widths = BTreeMap::new();
    for character in characters {
        let width = entry.selection.core_width(*character).map_or_else(
            || {
                let glyph = face.glyph_index(*character).unwrap();
                (f64::from(face.glyph_hor_advance(glyph).unwrap_or(0)) * scale).round() as f32
            },
            f32::from,
        );
        widths.insert(codes[character], width);
    }
    for (glyph, code) in &glyph_codes {
        widths.insert(
            *code,
            (f64::from(
                face.glyph_hor_advance(ttf_parser::GlyphId(*glyph))
                    .unwrap_or(0),
            ) * scale)
                .round() as f32,
        );
    }
    {
        let mut array = cid.widths();
        for (code, width) in widths {
            array.consecutive(code, [width]);
        }
    }
    cid.finish();
    let bounds = face.global_bounding_box();
    let scaled = |value: i16| (f64::from(value) * scale) as f32;
    let mut description = document.font_descriptor(descriptor);
    description
        .name(Name(name.as_bytes()))
        .flags(FontFlags::SYMBOLIC)
        .bbox(Rect::new(
            scaled(bounds.x_min),
            scaled(bounds.y_min),
            scaled(bounds.x_max),
            scaled(bounds.y_max),
        ))
        .italic_angle(face.italic_angle())
        .ascent(scaled(face.ascender()))
        .descent(scaled(face.descender()))
        .cap_height(scaled(face.capital_height().unwrap_or(face.ascender())))
        .stem_v(if face.is_bold() { 120.0 } else { 80.0 });
    if compact {
        description.font_file3(stream);
    } else {
        description.font_file2(stream);
    }
    description.finish();
    let compressed = compress(program)?;
    let mut font_stream = document.stream(stream, &compressed);
    font_stream.filter(Filter::FlateDecode);
    if compact {
        font_stream.pair(Name(b"Subtype"), Name(b"CIDFontType0C"));
    } else {
        font_stream.pair(Name(b"Length1"), program.len() as i32);
    }
    font_stream.finish();
    let mut mapping = UnicodeCmap::new(
        Name(b"MoteUnicode"),
        SystemInfo {
            registry: Str(b"Adobe"),
            ordering: Str(b"UCS"),
            supplement: 0,
        },
    );
    let mut mapped = BTreeSet::new();
    for (character, code) in &codes {
        if mapped.insert(*code) {
            mapping.pair(*code, crate::numbering::plain_sign(*character));
        }
    }
    for (glyph, code) in &glyph_codes {
        let text = &entry.glyphs[glyph];
        if !text.is_empty() && mapped.insert(*code) {
            mapping.pair_with_multiple(*code, text.chars());
        }
    }
    let encoded = mapping.finish();
    document.cmap(unicode, &encoded);
    Ok((codes, glyph_codes))
}
