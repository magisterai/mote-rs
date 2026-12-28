use super::{MeasurementError, Spacing, kerning::Kerning, spacing::eighths};
use ttf_parser::{Face, GlyphId};

#[derive(Debug, Clone, PartialEq)]
pub struct GlyphPlacement {
    pub glyph: GlyphId,
    pub character: char,
    pub offset: f64,
    pub advance: f64,
}

/// Painter positions use the same per-glyph fixed-point rounding as measurements.
/// The supplied size is in points for PDF and device pixels for raster output, of
/// which `scale` make a point.
pub(crate) fn placements(
    face: &Face<'_>,
    text: &str,
    size: f64,
    scale: f64,
    spacing: Spacing,
) -> Result<Vec<GlyphPlacement>, MeasurementError> {
    place(face, &Kerning::new(face), text, [size, scale], spacing)
}

pub(super) fn place(
    face: &Face<'_>,
    kerning: &Kerning<'_>,
    text: &str,
    [size, scale]: [f64; 2],
    spacing: Spacing,
) -> Result<Vec<GlyphPlacement>, MeasurementError> {
    let fixed = (size * 64.0).round();
    let units = f64::from(face.units_per_em());
    let mut position = 0.0;
    let mut previous = None;
    let mut output = Vec::with_capacity(text.len());
    for character in text.chars() {
        let glyph = face
            .glyph_index(character)
            .ok_or(MeasurementError::MissingReplacementGlyph)?;
        if let Some(previous) = previous.filter(|_| spacing.kerned) {
            position += (f64::from(kerning.adjustment(previous, glyph)) * fixed / units).round();
        }
        let width = face
            .glyph_hor_advance(glyph)
            .ok_or(MeasurementError::InvalidFont)?;
        let advance = if spacing.eighths {
            eighths(width, face.units_per_em(), size / scale) as f64 * 8.0 * scale
        } else {
            (f64::from(width) * fixed / units).round()
        };
        output.push(GlyphPlacement {
            glyph,
            character,
            offset: position / 64.0,
            advance: advance / 64.0,
        });
        position += advance + f64::from(spacing.added) / 1000.0 * scale * 64.0;
        previous = Some(glyph);
    }
    Ok(output)
}
