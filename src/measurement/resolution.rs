use super::{
    CoreFont, FontResolver, FontRules, FontScripts, FontVariant, MeasurementError, OpenTypeFont,
    Spacing, TextMeasurement, win_ansi,
};
use crate::{
    model::{Document, Value},
    source::{AssetRequest, AssetResolver, CachingAssetResolver, ResolvedAsset},
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap},
    ffi::{OsStr, OsString},
    sync::Arc,
};

#[derive(Debug, Clone, PartialEq)]
pub struct MeasurementStyle {
    pub font: String,
    pub size_points: f64,
    pub variant: FontVariant,
}

impl Default for MeasurementStyle {
    fn default() -> Self {
        Self {
            font: String::new(),
            size_points: 11.0,
            variant: FontVariant::Regular,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontSource {
    Core,
    Declared,
    Installed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontSelection {
    pub requested_name: String,
    pub family: String,
    pub variant: FontVariant,
    pub source: FontSource,
    pub asset_name: Option<OsString>,
    /// Exact immutable bytes used for measurement and available to painters.
    pub bytes: Option<Arc<[u8]>>,
    pub substitution: Option<String>,
    core: CoreFont,
}
impl FontSelection {
    /// The width in thousandths of an em at which the layout sets a character of
    /// a core font, which can differ from that in an installed file of the name.
    pub(crate) fn core_width(&self, character: char) -> Option<u16> {
        let encoded = win_ansi(character).filter(|_| self.bytes.is_none())?;
        Some(self.core.widths(self.variant)[usize::from(encoded)])
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasuredText {
    pub font: FontSelection,
    pub measurement: TextMeasurement,
}

pub struct TextMeasurer<'source> {
    document: &'source Document,
    source_name: Option<&'source OsStr>,
    resolver: CachingAssetResolver<'source>,
    font_resolver: Option<&'source dyn FontResolver>,
    font_data: RefCell<BTreeMap<OsString, Arc<[u8]>>>,
    selections: BTreeMap<(String, FontVariant), FontSelection>,
    /// The measurements already taken. Layout measures the same words many times, and
    /// a font file is parsed anew for each measurement that is not found here.
    measurements: Measurements,
    /// The distances of letters whose formatting differs.
    pairs: BTreeMap<PairKey, f64>,
    math_font: Option<Option<FontSelection>>,
    warnings: BTreeSet<String>,
}

/// Measurements by font, by format and by text, each of which is found without a copy.
#[derive(Default)]
struct Measurements {
    fonts: HashMap<String, HashMap<Format, HashMap<String, TextMeasurement>>>,
    count: usize,
}
/// The variant, the size and the spacing of a text.
type Format = (FontVariant, u64, Spacing);

impl Measurements {
    fn get(&self, font: &str, format: Format, text: &str) -> Option<&TextMeasurement> {
        self.fonts.get(font)?.get(&format)?.get(text)
    }

    fn insert(&mut self, font: &str, format: Format, text: &str, measurement: TextMeasurement) {
        if self.count >= MEASUREMENT_CACHE_LIMIT {
            *self = Self::default();
        }
        self.count += 1;
        let formats = self.fonts.entry(font.to_owned()).or_default();
        let texts = formats.entry(format).or_default();
        texts.insert(text.to_owned(), measurement);
    }
}

type PairKey = (String, FontVariant, u64, [char; 2]);

/// Bounds the memory of the measurement cache, which is emptied when full.
const MEASUREMENT_CACHE_LIMIT: usize = 200_000;

impl<'source> TextMeasurer<'source> {
    pub fn new(
        document: &'source Document,
        resolver: &'source dyn AssetResolver,
        source_name: Option<&'source OsStr>,
    ) -> Self {
        Self {
            document,
            source_name,
            resolver: CachingAssetResolver::new(resolver),
            selections: BTreeMap::new(),
            measurements: Measurements::default(),
            pairs: BTreeMap::new(),
            font_resolver: None,
            font_data: RefCell::new(BTreeMap::new()),
            math_font: None,
            warnings: BTreeSet::new(),
        }
    }

    /// Enable exact installed-face discovery for this measurement session.
    pub fn with_font_resolver(mut self, resolver: &'source dyn FontResolver) -> Self {
        self.font_resolver = Some(resolver);
        self.selections.clear();
        self.measurements = Measurements::default();
        self.pairs.clear();
        self.math_font = None;
        self
    }

    /// Returns the first available font with an OpenType MATH table: Cambria
    /// Math, which Word and PowerPoint use for equations, or else STIX Two Math.
    pub fn math_font(&mut self) -> Option<FontSelection> {
        if self.math_font.is_none() {
            let found = ["Cambria Math", "STIX Two Math"]
                .into_iter()
                .find_map(|name| {
                    let selection = self.resolve(name, FontVariant::Regular);
                    let bytes = selection.bytes.as_ref()?;
                    ttf_parser::Face::parse(bytes, 0)
                        .ok()?
                        .tables()
                        .math?
                        .constants?;
                    Some(selection)
                });
            self.math_font = Some(found);
        }
        self.math_font.clone().flatten()
    }

    pub fn warn(&mut self, warning: impl Into<String>) {
        self.warnings.insert(warning.into());
    }

    pub fn take_warnings(&mut self) -> BTreeSet<String> {
        std::mem::take(&mut self.warnings)
    }

    pub fn resolve(&mut self, name: &str, variant: FontVariant) -> FontSelection {
        let key = (name.to_owned(), variant);
        if let Some(selection) = self.selections.get(&key) {
            return selection.clone();
        }
        let selection = self.resolve_uncached(name, variant);
        self.selections.insert(key, selection.clone());
        selection
    }

    pub fn measure(
        &mut self,
        style: &MeasurementStyle,
        text: &str,
        spacing: impl Into<Spacing>,
    ) -> Result<MeasuredText, MeasurementError> {
        let spacing = spacing.into();
        let font = self.resolve(&style.font, style.variant);
        let format = (style.variant, style.size_points.to_bits(), spacing);
        if let Some(measurement) = self.measurements.get(&style.font, format, text) {
            return Ok(MeasuredText {
                font,
                measurement: measurement.clone(),
            });
        }
        let mut measurement = match &font.bytes {
            Some(bytes) => OpenTypeFont::parse(bytes)?.measure(text, style.size_points, spacing)?,
            None => font.core.measure(text, style.size_points, style.variant)?,
        };
        let added = spacing.within(&measurement.prepared_text);
        measurement.layout_width += added;
        measurement.paint_width += added;
        if let Some(rules) = FontRules::of_office(
            &style.font,
            style.variant,
            super::measured_size(style.size_points)?,
        ) {
            measurement.extents.rules = rules;
        }
        if let Some(scripts) = FontScripts::of_office(&style.font) {
            measurement.extents.scripts = scripts;
        }
        self.measurements
            .insert(&style.font, format, text, measurement.clone());
        Ok(MeasuredText { font, measurement })
    }

    /// Returns the width at which the layout sets a text.
    pub(crate) fn advance(
        &mut self,
        style: &MeasurementStyle,
        text: &str,
        spacing: Spacing,
    ) -> Result<f64, MeasurementError> {
        let format = (style.variant, style.size_points.to_bits(), spacing);
        if let Some(measurement) = self.measurements.get(&style.font, format, text) {
            return Ok(measurement.layout_width);
        }
        Ok(self.measure(style, text, spacing)?.measurement.layout_width)
    }

    /// Returns the distance in points by which a font moves one letter towards
    /// another, negative where they come closer. Letters of one format take the
    /// pairs of a word.
    pub(crate) fn pair(
        &mut self,
        style: &MeasurementStyle,
        letters: [char; 2],
        one_format: bool,
    ) -> Result<f64, MeasurementError> {
        if one_format {
            let text: String = letters.into_iter().collect();
            let measured = self.measure(style, &text, false)?.measurement;
            return Ok(measured.paint_width - measured.layout_width);
        }
        let key = (
            style.font.clone(),
            style.variant,
            style.size_points.to_bits(),
            letters,
        );
        if let Some(distance) = self.pairs.get(&key) {
            return Ok(*distance);
        }
        let distance = match &self.resolve(&style.font, style.variant).bytes {
            Some(bytes) => {
                OpenTypeFont::parse(bytes)?.across(letters[0], letters[1], style.size_points)
            }
            None => 0.0,
        };
        self.pairs.insert(key, distance);
        Ok(distance)
    }

    fn resolve_uncached(&self, name: &str, variant: FontVariant) -> FontSelection {
        if let Some(declaration) = self.document.fonts.get(name) {
            if let Some(Value::Object(files)) = declaration.properties.get("files") {
                let reference = files
                    .get(variant.as_text())
                    .map(Value::to_text)
                    .unwrap_or_default();
                if reference.is_empty() {
                    return core_selection(
                        name,
                        variant,
                        CoreFont::Helvetica,
                        Some(format!("missing {} font file", variant.as_text())),
                    );
                }
                return self.resolve_file(
                    name,
                    variant,
                    &reference,
                    declaration.source_name.as_deref().or(self.source_name),
                );
            }
            if let Some(Value::String(latin)) = declaration.properties.get("latin") {
                return self.resolve_named(name, latin, variant);
            }
        }
        if name.is_empty() {
            return core_selection(name, variant, CoreFont::Helvetica, None);
        }
        self.resolve_named(name, name, variant)
    }

    fn resolve_named(&self, name: &str, family: &str, variant: FontVariant) -> FontSelection {
        let mut fallback = named_selection(name, family, variant);
        if let Some(resolver) = self.font_resolver {
            let result = resolver
                .resolve_font(family, variant)
                .and_then(|asset| asset.map(|asset| self.snapshot_font(asset)).transpose());
            match result {
                Ok(Some((asset_name, bytes))) => {
                    return FontSelection {
                        requested_name: name.into(),
                        family: family.into(),
                        variant,
                        source: FontSource::Installed,
                        asset_name: Some(asset_name),
                        bytes: Some(bytes),
                        substitution: None,
                        core: CoreFont::Helvetica,
                    };
                }
                Err(reason) => fallback.substitution = Some(reason),
                Ok(None) => {}
            }
        }
        fallback
    }

    fn snapshot_font(&self, asset: ResolvedAsset) -> Result<(OsString, Arc<[u8]>), String> {
        if asset.name.is_empty() {
            return Err("font resolver supplied an empty logical name".into());
        }
        validate_embedding(&asset.bytes)?;
        OpenTypeFont::parse(&asset.bytes).map_err(|error| error.to_string())?;
        let mut data = self.font_data.borrow_mut();
        let bytes = if let Some(previous) = data.get(&asset.name) {
            if previous.as_ref() != asset.bytes {
                return Err(format!(
                    "font resolver supplied conflicting bytes for {:?}",
                    asset.name
                ));
            }
            previous.clone()
        } else {
            let bytes: Arc<[u8]> = asset.bytes.into();
            data.insert(asset.name.clone(), bytes.clone());
            bytes
        };
        Ok((asset.name, bytes))
    }

    fn resolve_file(
        &self,
        name: &str,
        variant: FontVariant,
        reference: &str,
        source_name: Option<&OsStr>,
    ) -> FontSelection {
        let loaded = self.resolver.resolve_asset(AssetRequest {
            reference: OsStr::new(reference),
            source_name,
        });
        let result = loaded
            .map_err(|_| "resolved font data could not be read".to_owned())
            .and_then(|asset| self.snapshot_font(asset));
        match result {
            Ok((asset_name, bytes)) => FontSelection {
                requested_name: name.into(),
                family: name.into(),
                variant,
                source: FontSource::Declared,
                asset_name: Some(asset_name),
                bytes: Some(bytes),
                substitution: None,
                core: CoreFont::Helvetica,
            },
            Err(reason) => core_selection(
                name,
                variant,
                CoreFont::Helvetica,
                Some(format!(
                    "declared font {name:?} {} is unavailable: {reason}",
                    variant.as_text()
                )),
            ),
        }
    }
}

fn core_selection(
    name: &str,
    variant: FontVariant,
    core: CoreFont,
    substitution: Option<String>,
) -> FontSelection {
    FontSelection {
        requested_name: name.into(),
        family: core.family().into(),
        variant,
        source: FontSource::Core,
        asset_name: None,
        bytes: None,
        substitution,
        core,
    }
}

fn named_selection(name: &str, family: &str, variant: FontVariant) -> FontSelection {
    let normalized = family.trim().to_lowercase();
    let exact = match normalized.as_str() {
        "helvetica" => Some(CoreFont::Helvetica),
        "times" => Some(CoreFont::Times),
        "courier" | "mono" => Some(CoreFont::Courier),
        _ => None,
    };
    if let Some(core) = exact {
        return core_selection(name, variant, core, None);
    }
    let compatible = if ["courier", "mono", "consolas", "cascadia"]
        .iter()
        .any(|part| normalized.contains(part))
    {
        Some(CoreFont::Courier)
    } else if normalized.contains("times")
        || normalized.contains("georgia")
        || normalized == "serif"
        || normalized.ends_with(" serif")
    {
        Some(CoreFont::Times)
    } else if normalized == "arial"
        || normalized.contains("aptos")
        || normalized.contains("calibri")
        || normalized == "sans"
        || normalized.contains("sans serif")
        || normalized.contains("sans-serif")
    {
        Some(CoreFont::Helvetica)
    } else {
        None
    };
    match compatible {
        Some(core) => core_selection(
            name,
            variant,
            core,
            Some(format!(
                "exact installed font {family:?} {} is unavailable",
                variant.as_text()
            )),
        ),
        None => core_selection(
            name,
            variant,
            CoreFont::Helvetica,
            Some(format!("unsupported font {family:?}")),
        ),
    }
}

pub(super) fn validate_embedding(bytes: &[u8]) -> Result<(), String> {
    let header = bytes.get(..12).ok_or("invalid sfnt table directory")?;
    let table_count = usize::from(u16::from_be_bytes([header[4], header[5]]));
    if table_count == 0 || table_count > (bytes.len() - 12) / 16 {
        return Err("invalid sfnt table directory".into());
    }
    let directory_end = 12 + table_count * 16;
    let mut permission_table = None;
    for record in bytes[12..directory_end].as_chunks::<16>().0 {
        if &record[..4] != b"OS/2" {
            continue;
        }
        if permission_table.is_some() {
            return Err("duplicate OS/2 tables".into());
        }
        let offset = u32::from_be_bytes(record[8..12].try_into().unwrap()) as usize;
        let length = u32::from_be_bytes(record[12..16].try_into().unwrap()) as usize;
        if length < 10
            || offset < directory_end
            || offset > bytes.len()
            || length > bytes.len() - offset
        {
            return Err("invalid OS/2 table".into());
        }
        permission_table = Some(&bytes[offset..offset + length]);
    }
    let table = permission_table.ok_or("OS/2 embedding permissions are unavailable")?;
    let permissions = u16::from_be_bytes([table[8], table[9]]);
    let reason = if permissions & 2 != 0 {
        "OS/2 fsType restricts embedding"
    } else if permissions & 0x100 != 0 {
        "OS/2 fsType forbids subsetting"
    } else if permissions & 0x200 != 0 {
        "OS/2 fsType permits bitmap embedding only"
    } else if permissions & !0x30f != 0 {
        "OS/2 fsType contains reserved permission bits"
    } else {
        match permissions & 15 {
            0 | 8 => return Ok(()),
            4 => "OS/2 fsType permits preview/print embedding only",
            _ => "OS/2 fsType contains ambiguous embedding permissions",
        }
    };
    Err(reason.into())
}
