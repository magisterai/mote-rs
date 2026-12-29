//! What the measuring of texts has found out about the fonts of a document.
use super::{FontSelection, FontVariant, Spacing, TextMeasurement};
use crate::shared::Shared;
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    ffi::OsString,
    sync::Arc,
};

/// What is known of the fonts of a document, as long as it declares the same.
#[derive(Default)]
pub(crate) struct KnownFonts {
    /// Stands for the declarations of the document.
    pub(super) declarations: u64,
    pub(super) data: RefCell<BTreeMap<OsString, Arc<[u8]>>>,
    pub(super) selections: BTreeMap<(String, FontVariant), Shared<FontSelection>>,
    /// The measurements already taken. Layout measures the same words many times, and
    /// a font file is parsed anew for each measurement that is not found here.
    pub(super) measurements: Measurements,
    /// The distances of letters whose formatting differs.
    pub(super) pairs: BTreeMap<PairKey, f64>,
    pub(super) math_font: Option<Option<Shared<FontSelection>>>,
}

/// Measurements by font, by format and by text, each of which is found without a copy.
#[derive(Default)]
pub(super) struct Measurements {
    fonts: HashMap<String, HashMap<Format, HashMap<String, TextMeasurement>>>,
    count: usize,
}
/// The variant, the size and the spacing of a text.
pub(super) type Format = (FontVariant, u64, Spacing);

impl Measurements {
    pub fn get(&self, font: &str, format: Format, text: &str) -> Option<&TextMeasurement> {
        self.fonts.get(font)?.get(&format)?.get(text)
    }

    pub fn insert(&mut self, font: &str, format: Format, text: &str, measurement: TextMeasurement) {
        if self.count >= MEASUREMENT_CACHE_LIMIT {
            *self = Self::default();
        }
        self.count += 1;
        let formats = self.fonts.entry(font.to_owned()).or_default();
        let texts = formats.entry(format).or_default();
        texts.insert(text.to_owned(), measurement);
    }
}

pub(super) type PairKey = (String, FontVariant, u64, [char; 2]);

/// Bounds the memory of the measurement cache, which is emptied when full.
const MEASUREMENT_CACHE_LIMIT: usize = 200_000;
