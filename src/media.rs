//! Immutable image assets shared by editable packages and native painters.
mod decoding;
mod pixels;
pub(crate) mod sampling;
mod transforms;
use crate::{
    fingerprint,
    kept::Kept,
    model::{Content, Element, ElementKind, Properties, Section},
    source::{AssetRequest, AssetResolver, CachingAssetResolver},
};
use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    hash::{Hash, Hasher},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

pub use pixels::Pixels;

#[derive(Debug, Clone, PartialEq)]
pub struct RasterImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Pixels,
}
#[derive(Debug, Clone)]
pub(crate) struct ImageAsset {
    /// Stands for its content.
    pub identity: u64,
    pub original: Arc<[u8]>,
    pub extension: &'static str,
    pub content_type: &'static str,
    pub raster: RasterImage,
    pub natural_width: u32,
    pub natural_height: u32,
    pub jpeg_components: Option<u8>,
}
#[derive(Default)]
pub(crate) struct ImageCatalog {
    entries: BTreeMap<(Option<OsString>, String), Result<Arc<ImageAsset>, String>>,
    pub warnings: Vec<String>,
    prepared: Vec<PreparedEntry>,
    memory: ImageMemory,
}
/// The pictures that the layouts of one document have decoded and prepared.
#[derive(Clone, Default)]
pub(crate) struct ImageMemory(Arc<Mutex<Pictures>>);
#[derive(Default)]
struct Pictures {
    decoded: Kept<Arc<ImageAsset>>,
    prepared: Kept<Arc<PreparedImage>>,
    /// Whether a picture is decoded only where its pixels are asked for. One that is damaged then
    /// shows nothing, where it would otherwise be told of and replaced.
    is_patient: bool,
}
impl ImageMemory {
    pub fn patient() -> Self {
        Self(Arc::new(Mutex::new(Pictures {
            is_patient: true,
            ..Pictures::default()
        })))
    }
    fn pictures(&self) -> MutexGuard<'_, Pictures> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn age(&self) {
        let mut pictures = self.pictures();
        pictures.decoded.age();
        pictures.prepared.age();
    }
    fn decode(&self, bytes: Vec<u8>, source: &str) -> Result<Arc<ImageAsset>, String> {
        let key = fingerprint::of(|state| {
            bytes.hash(state);
            source.to_lowercase().ends_with(".jpeg").hash(state);
        });
        if let Some(asset) = self.pictures().decoded.get(key) {
            return Ok(asset);
        }
        let is_patient = self.pictures().is_patient;
        let asset = Arc::new(ImageAsset {
            identity: key,
            ..decoding::decode(bytes, source, is_patient)?
        });
        self.pictures().decoded.insert(key, asset.clone());
        Ok(asset)
    }
    fn prepare(
        &self,
        asset: &ImageAsset,
        attributes: &Properties,
    ) -> Result<Arc<PreparedImage>, String> {
        let key = fingerprint::of(|state| {
            asset.identity.hash(state);
            fingerprint::properties(&transformation_properties(attributes), state);
        });
        if let Some(prepared) = self.pictures().prepared.get(key) {
            return Ok(prepared);
        }
        let prepared = Arc::new(prepare(asset, attributes, key)?);
        self.pictures().prepared.insert(key, prepared.clone());
        Ok(prepared)
    }
}
struct PreparedEntry {
    source_name: Option<OsString>,
    properties: Properties,
    image: Result<Arc<PreparedImage>, String>,
}
impl ImageCatalog {
    /// Loads the images of the sections through which text flows, and those of
    /// every header and footer. A page without a body loads its own.
    pub fn load(
        sections: &[Section],
        resolver: &dyn AssetResolver,
        source_name: Option<&OsStr>,
        memory: &ImageMemory,
    ) -> Self {
        let resolver = CachingAssetResolver::new(resolver);
        let mut catalog = Self {
            memory: memory.clone(),
            ..Self::default()
        };
        for section in sections {
            if section.body != Some(false) {
                catalog.collect(&section.content, &resolver, source_name);
            }
            for story in section.stories() {
                catalog.collect(&story.content, &resolver, source_name);
            }
        }
        catalog
    }
    /// Loads and prepares the images of the headers and the footers alone.
    pub fn load_stories(
        sections: &[Section],
        resolver: &dyn AssetResolver,
        source_name: Option<&OsStr>,
    ) -> Self {
        let resolver = CachingAssetResolver::new(resolver);
        let mut catalog = Self::default();
        for section in sections {
            for story in section.stories() {
                catalog.collect(&story.content, &resolver, source_name);
                catalog.prepare_all(&story.content);
            }
        }
        catalog
    }
    fn collect(
        &mut self,
        content: &[Content],
        resolver: &dyn AssetResolver,
        source_name: Option<&OsStr>,
    ) {
        for child in content {
            let Content::Element(element) = child else {
                continue;
            };
            if element.kind == ElementKind::Image {
                self.load_image(element, resolver, source_name);
            }
            self.collect(&element.children, resolver, source_name);
        }
    }
    /// Load only the image elements selected by a layout or package writer.
    pub fn load_selected<'a>(
        elements: impl IntoIterator<Item = &'a Element>,
        resolver: &dyn AssetResolver,
        source_name: Option<&OsStr>,
    ) -> Self {
        let resolver = CachingAssetResolver::new(resolver);
        let mut catalog = Self::default();
        for element in elements {
            catalog.load_image(element, &resolver, source_name);
        }
        catalog
    }
    fn load_image(
        &mut self,
        element: &Element,
        resolver: &dyn AssetResolver,
        source_name: Option<&OsStr>,
    ) {
        let source = text(&element.attributes, "src");
        let key = (element.source_name.clone(), source.clone());
        if !self.entries.contains_key(&key) {
            let loaded = resolver
                .resolve_asset(AssetRequest {
                    reference: OsStr::new(&source),
                    source_name: element.source_name.as_deref().or(source_name),
                })
                .map_err(|error| {
                    let reason = if error.kind() == std::io::ErrorKind::Unsupported {
                        "is unsupported"
                    } else {
                        "could not be read"
                    };
                    format!("image {source:?} {reason}: {error}")
                })
                .and_then(|asset| self.memory.decode(asset.bytes, &source));
            if let Err(error) = &loaded {
                self.warnings.push(error.clone());
            }
            self.entries.insert(key, loaded);
        }
    }
    pub fn prepare_all(&mut self, content: &[Content]) {
        for child in content {
            let Content::Element(element) = child else {
                continue;
            };
            if element.kind == ElementKind::Image {
                self.prepare_element(element);
            }
            self.prepare_all(&element.children);
        }
    }
    pub fn prepare_element(&mut self, element: &Element) {
        let properties = transformation_properties(&element.attributes);
        if self
            .prepared
            .iter()
            .any(|entry| entry.source_name == element.source_name && entry.properties == properties)
        {
            return;
        }
        let prepared = self
            .get(element)
            .and_then(|asset| self.memory.prepare(asset, &element.attributes));
        if let Err(error) = &prepared
            && self.get(element).is_ok()
        {
            self.warnings.push(error.clone());
        }
        self.prepared.push(PreparedEntry {
            source_name: element.source_name.clone(),
            properties,
            image: prepared,
        });
    }
    pub fn prepared(&self, element: &Element) -> Result<Arc<PreparedImage>, String> {
        let properties = transformation_properties(&element.attributes);
        self.prepared
            .iter()
            .find(|entry| {
                entry.source_name == element.source_name && entry.properties == properties
            })
            .map(|entry| entry.image.clone())
            .unwrap_or_else(|| Err("image assets were not prepared".into()))
    }
    pub fn get(&self, element: &Element) -> Result<&ImageAsset, String> {
        self.entries
            .get(&(
                element.source_name.clone(),
                text(&element.attributes, "src"),
            ))
            .ok_or_else(|| "image assets were not supplied to layout".to_owned())?
            .as_deref()
            .map_err(Clone::clone)
    }
    /// Enters the picture that an element shows.
    pub fn enter(&self, element: &Element, state: &mut impl Hasher) {
        self.get(element).map(|asset| asset.identity).hash(state);
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedImage {
    /// Stands for the picture and what is done to it.
    pub identity: u64,
    pub raster: RasterImage,
    /// Geometry extent can differ from decoded pixels for a GIF subframe.
    pub raster_width: u32,
    pub raster_height: u32,
    pub original_width: u32,
    pub original_height: u32,
    pub(crate) jpeg: Option<(Arc<[u8]>, u8)>,
}
fn prepare(
    asset: &ImageAsset,
    attributes: &Properties,
    identity: u64,
) -> Result<PreparedImage, String> {
    let mut prepared = transforms::prepare(&asset.raster, attributes, identity)?;
    if transforms::is_identity(attributes) {
        prepared.original_width = asset.natural_width;
        prepared.original_height = asset.natural_height;
        prepared.raster_width = asset.natural_width;
        prepared.raster_height = asset.natural_height;
        if let Some(components) = asset.jpeg_components {
            prepared.jpeg = Some((asset.original.clone(), components));
        }
    }
    Ok(prepared)
}
pub(crate) use crate::properties::{boolean, number, object, text};

/// The text that stands in place of a picture that cannot be shown.
pub(crate) fn replacement(attributes: &Properties) -> String {
    let names = ["alt", "src"].map(|name| text(attributes, name));
    let name = names.into_iter().find(|name| !name.is_empty());
    format!("[image: {}]", name.unwrap_or_default())
}
pub(crate) fn image_alignment(attributes: &Properties) -> String {
    let direct = text(attributes, "alignment");
    if !direct.is_empty() {
        return direct;
    }
    if let Some(placement) = object(attributes, "placement") {
        let compact = text(placement, "align");
        if !compact.is_empty() {
            return compact;
        }
        if let Some(horizontal) = object(placement, "horizontal") {
            let alignment = text(horizontal, "alignment");
            if matches!(alignment.as_str(), "left" | "center" | "right") {
                return alignment;
            }
        }
    }
    String::new()
}

fn transformation_properties(attributes: &Properties) -> Properties {
    attributes
        .iter()
        .filter(|(name, _)| {
            matches!(
                name.as_str(),
                "src" | "crop" | "flip_horizontal" | "flip_vertical" | "effects" | "opacity"
            )
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}
