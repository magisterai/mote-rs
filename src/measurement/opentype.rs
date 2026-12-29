use super::{
    FontExtents, FontRules, FontScripts, MeasurementError, Spacing, TextMeasurement,
    glyphs::{self, GlyphPlacement},
    kerning::Kerning,
    measured_size, prepare_text,
    spacing::eighths,
};
use ttf_parser::{Face, Tag};

/// A borrowed, static TrueType or OpenType/CFF face. The caller retains the exact
/// font bytes, allowing a painter to use the same data as the measurer.
pub struct OpenTypeFont<'font> {
    face: Face<'font>,
    kerning: Kerning<'font>,
}

impl<'font> OpenTypeFont<'font> {
    pub fn parse(bytes: &'font [u8]) -> Result<Self, MeasurementError> {
        if bytes.starts_with(b"ttcf") {
            return Err(MeasurementError::UnsupportedFont(
                "font collections are unsupported",
            ));
        }
        let face = Face::parse(bytes, 0).map_err(|_| MeasurementError::InvalidFont)?;
        if face.tables().glyf.is_none() && face.tables().cff.is_none() {
            return Err(MeasurementError::UnsupportedFont(
                "font has no supported outline table",
            ));
        }
        for tag in [b"fvar", b"CFF2"] {
            if face.raw_face().table(Tag::from_bytes(tag)).is_some() {
                return Err(MeasurementError::UnsupportedFont(
                    "variable and CFF2 fonts are unsupported",
                ));
            }
        }
        // A font of signs has its own at the same place of a private range.
        if ['?', '\u{f03f}']
            .iter()
            .all(|sign| face.glyph_index(*sign).is_none())
        {
            return Err(MeasurementError::MissingReplacementGlyph);
        }
        let kerning = Kerning::new(&face);
        Ok(Self { face, kerning })
    }

    pub fn measure(
        &self,
        text: &str,
        size_points: f64,
        spacing: impl Into<Spacing>,
    ) -> Result<TextMeasurement, MeasurementError> {
        let spacing = spacing.into();
        let size_points = measured_size(size_points)?;
        let scale = size_points / f64::from(self.face.units_per_em());
        let (prepared_text, missing_codepoints) =
            prepare_text(text, |character| self.face.glyph_index(character).is_some());
        let mut advances = 0.0;
        let mut adjustments = 0_i64;
        let mut previous = None;
        for character in prepared_text.chars() {
            let glyph = self
                .face
                .glyph_index(character)
                .ok_or(MeasurementError::MissingReplacementGlyph)?;
            let advance = self
                .face
                .glyph_hor_advance(glyph)
                .ok_or(MeasurementError::InvalidFont)?;
            advances += if spacing.eighths {
                eighths(advance, self.face.units_per_em(), size_points) as f64 / 8.0
            } else {
                f64::from(advance) * scale
            };
            if let Some(previous) = previous {
                adjustments += i64::from(self.kerning.adjustment(previous, glyph));
            }
            previous = Some(glyph);
        }
        let header = self.face.tables().hhea;
        let adjustments = adjustments as f64 * scale;
        let [ascent, descent, gap] =
            [header.ascender, header.descender, header.line_gap].map(f64::from);
        Ok(TextMeasurement {
            prepared_text,
            missing_codepoints,
            layout_width: advances + if spacing.kerned { adjustments } else { 0.0 },
            paint_width: advances + adjustments,
            extents: FontExtents {
                ascent: ascent * scale,
                descent: -descent * scale,
                height: (ascent - descent + gap) * scale,
                ascent_share: ascent_share(&self.face),
                rules: FontRules::of_face(&self.face, size_points),
                scripts: FontScripts::of_face(&self.face),
            },
        })
    }
}

impl OpenTypeFont<'_> {
    /// Returns the place of each letter of a text, from the start of the text and
    /// in the unit of `size`, of which `scale` make a point.
    pub fn placements(
        &self,
        text: &str,
        size: f64,
        scale: f64,
        spacing: Spacing,
    ) -> Result<Vec<GlyphPlacement>, MeasurementError> {
        glyphs::place(&self.face, &self.kerning, text, [size, scale], spacing)
    }
    /// Returns the distance in points by which two letters of different formatting
    /// come together, negative where they come closer.
    pub(super) fn across(&self, left: char, right: char, size_points: f64) -> f64 {
        let glyph = |character| self.face.glyph_index(character);
        let (Some(left), Some(right)) = (glyph(left), glyph(right)) else {
            return 0.0;
        };
        let units = f64::from(self.kerning.across(left, right));
        units * size_points / f64::from(self.face.units_per_em())
    }
}

/// Office reads the ascender and the descender as Windows does: those that the
/// designer states where the font asks for them, and those of its glyphs otherwise.
fn ascent_share(face: &Face<'_>) -> f64 {
    let stated = face.tables().os2.map(|table| {
        if table.use_typographic_metrics() {
            [table.typographic_ascender(), table.typographic_descender()]
        } else {
            [table.windows_ascender(), table.windows_descender()]
        }
    });
    let header = face.tables().hhea;
    let [ascent, descent] = stated
        .filter(|[ascent, descent]| ascent > descent)
        .unwrap_or([header.ascender, header.descender])
        .map(f64::from);
    if ascent > descent {
        ascent / (ascent - descent)
    } else {
        0.8
    }
}
