//! The shadow of text, which both painters draw as a picture of blurred letters. Office
//! blurs by a Gaussian whose deviation is a third of the stated blur.
use super::{RenderError, color, fonts::RasterFonts, png};
use crate::{
    layout::{PositionedImage, TextFragment, TextShadow},
    media::{PreparedImage, RasterImage},
};
use std::sync::Arc;
use tiny_skia::{Pixmap, PremultipliedColorU8};

/// The reach of the letters beyond their frame, as a share of their size.
const LETTER_REACH: f64 = 0.4;

/// The pixels for each point in the shadows of a PDF.
pub(super) const PDF_SCALE: f64 = 4.0;

/// A shadow with the place of its upper left corner in pixels.
pub(super) struct Shade {
    pub picture: RasterImage,
    pub corner: [i32; 2],
}

impl Shade {
    /// The shadow as a picture at its place in points.
    pub fn positioned(self, scale: f64) -> PositionedImage {
        let RasterImage { width, height, .. } = self.picture;
        let bounds = [
            f64::from(self.corner[0]) / scale,
            f64::from(self.corner[1]) / scale,
            f64::from(width) / scale,
            f64::from(height) / scale,
        ];
        PositionedImage {
            image: Arc::new(PreparedImage {
                // No picture of the document, which a painter alone sees.
                identity: 0,
                raster: self.picture,
                raster_width: width,
                raster_height: height,
                original_width: width,
                original_height: height,
                jpeg: None,
            }),
            bounds,
            rotation: 0.0,
            clip: bounds,
            contours: Vec::new(),
            link: None,
        }
    }
}

/// The fragments of a line that share a shadow, each with what follows it.
pub(super) fn shaded(
    fragments: &[TextFragment],
) -> impl Iterator<Item = (&TextShadow, &[TextFragment])> {
    fragments
        .chunk_by(|first, second| {
            first.style.shadow == second.style.shadow && first.style.alpha == second.style.alpha
        })
        .filter_map(|group| Some((group[0].style.shadow.as_ref()?, group)))
}

/// Paints the shadow of some fragments at a scale of pixels for each point.
pub(super) fn paint(
    shadow: &TextShadow,
    fragments: &[TextFragment],
    scale: f64,
    fonts: &mut RasterFonts,
) -> Result<Option<Shade>, RenderError> {
    let mut edges = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for fragment in fragments
        .iter()
        .filter(|fragment| !fragment.text.trim().is_empty())
    {
        let reach = LETTER_REACH * fragment.style.full_size() + shadow.blur;
        edges[0] = edges[0].min(fragment.x - reach);
        edges[1] = edges[1].min(fragment.top - reach);
        edges[2] = edges[2].max(fragment.x + fragment.advance + reach);
        edges[3] = edges[3].max(fragment.top + fragment.height + reach);
    }
    if edges[0] >= edges[2] {
        return Ok(None);
    }
    let corner = [0, 1].map(|axis| (edges[axis] * scale).floor());
    let size = [0, 1].map(|axis| (edges[axis + 2] * scale).ceil() - corner[axis]);
    let mut letters = Pixmap::new(size[0] as u32, size[1] as u32)
        .ok_or_else(|| RenderError::Invalid("cannot allocate the shadow of a text".into()))?;
    for fragment in fragments
        .iter()
        .filter(|fragment| fragment.formula.is_none())
    {
        let brush = png::paint("000000", 255, true)?;
        let origin = corner.map(|pixels| -pixels);
        png::paint_glyphs(&mut letters, fragment, origin, scale, fonts, &brush, None)?;
    }
    let [width, height] = [letters.width() as usize, letters.height() as usize];
    let alpha: Vec<f32> = letters
        .pixels()
        .iter()
        .map(|pixel: &PremultipliedColorU8| f32::from(pixel.alpha()))
        .collect();
    let alpha = blurred(alpha, [width, height], shadow.blur / 3.0 * scale);
    let [red, green, blue] = color(&shadow.color)?;
    // The shadow fades with its text.
    let faded = f32::from(fragments[0].style.alpha) / 255.0;
    let share = f32::from(shadow.alpha) / 255.0 * faded;
    let pixels: Vec<u8> = alpha
        .into_iter()
        .flat_map(|alpha| [red, green, blue, (alpha * share).round() as u8])
        .collect();
    let place = |axis: usize| (corner[axis] + shadow.offset[axis] * scale).round() as i32;
    Ok(Some(Shade {
        picture: RasterImage {
            width: width as u32,
            height: height as u32,
            pixels: pixels.into(),
        },
        corner: [place(0), place(1)],
    }))
}

/// Blurs along the rows and then along the columns.
fn blurred(values: Vec<f32>, [width, height]: [usize; 2], deviation: f64) -> Vec<f32> {
    if deviation < 0.05 {
        return values;
    }
    let reach = (deviation * 3.0).ceil() as usize;
    let weights: Vec<f32> = (0..=reach)
        .map(|distance| (-(distance as f64).powi(2) / (2.0 * deviation.powi(2))).exp() as f32)
        .collect();
    let sum = weights[0] + 2.0 * weights[1..].iter().sum::<f32>();
    let along = |values: &[f32], count: usize, step: usize, start: usize, index: usize| {
        let mut total = values[start + index * step] * weights[0];
        for (distance, weight) in weights.iter().enumerate().skip(1) {
            if index >= distance {
                total += values[start + (index - distance) * step] * weight;
            }
            if index + distance < count {
                total += values[start + (index + distance) * step] * weight;
            }
        }
        total / sum
    };
    let rows: Vec<f32> = (0..width * height)
        .map(|index| along(&values, width, 1, index / width * width, index % width))
        .collect();
    (0..width * height)
        .map(|index| along(&rows, height, width, index % width, index / width))
        .collect()
}
