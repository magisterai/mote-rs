//! What one layout leaves to the next one of the same document as it is edited: the blocks whose
//! content and surroundings are as they were, and what was measured and decoded for them.
use super::{blocks::Block, sections::Found, styles::LayoutStyleResolver, tables::Intrinsic};
use crate::{
    contents, fingerprint,
    kept::Kept,
    measurement::KnownFonts,
    media::{ImageCatalog, ImageMemory},
    model::{Content, Element, ElementKind, Properties},
};
use std::hash::{Hash, Hasher};

/// Belongs to one document, whose layouts all read the same files and the same fonts.
#[derive(Default)]
pub struct LayoutMemory {
    pub(crate) images: ImageMemory,
    pub(crate) fonts: KnownFonts,
    /// The pages that the last layout found, with which the next begins. They seldom change.
    pub(crate) contents: contents::Pages,
    pub(super) found: Found,
    /// Whether nobody reads what a layout warns of, which then is not gathered.
    pub(crate) is_silent: bool,
    blocks: Kept<KeptBlocks>,
    intrinsics: Kept<Intrinsic>,
}

/// The blocks of one element, and what is true of the flow behind them.
#[derive(Clone)]
pub(super) struct KeptBlocks {
    pub blocks: Vec<Block>,
    pub flow_start: bool,
}

impl LayoutMemory {
    /// A memory for a program that paints the pages itself, and asks for few of the pictures. They
    /// are decoded where their pixels are needed.
    pub fn for_a_canvas() -> Self {
        Self {
            images: ImageMemory::patient(),
            ..Self::default()
        }
    }

    /// A memory for another layout of the same document, which shares its pictures and leaves what
    /// there is to warn of to the first.
    pub fn beside(&self) -> Self {
        Self {
            images: self.images.clone(),
            is_silent: true,
            ..Self::default()
        }
    }

    /// Begins the next layout with the pages that another one of the same source has found.
    pub fn follow(&mut self, other: &Self) {
        self.contents.clone_from(&other.contents);
        self.found.clone_from(&other.found);
    }

    /// Forgets what the last two layouts have not asked for.
    pub(crate) fn end_layout(&mut self) {
        self.blocks.age();
        self.intrinsics.age();
        self.images.age();
    }

    pub(super) fn blocks(&mut self, key: u64) -> Option<KeptBlocks> {
        self.blocks.get(key)
    }

    pub(super) fn keep_blocks(&mut self, key: u64, blocks: KeptBlocks) {
        self.blocks.insert(key, blocks);
    }

    pub(super) fn intrinsic(&mut self, key: u64) -> Option<Intrinsic> {
        self.intrinsics.get(key)
    }

    pub(super) fn keep_intrinsic(&mut self, key: u64, intrinsic: Intrinsic) {
        self.intrinsics.insert(key, intrinsic);
    }
}

/// The key of some content that is laid out in a width, with what else `state` enters. There is none
/// where the content counts on: its numbers then depend on all that stands before it.
pub(super) fn key(
    content: Laid<'_>,
    width: f64,
    styles: &LayoutStyleResolver<'_>,
    images: &ImageCatalog,
    state: impl FnOnce(&mut fingerprint::State),
) -> Option<u64> {
    let mut counts = false;
    let mut hasher = fingerprint::begin();
    let mut visit = |element: &Element, hasher: &mut fingerprint::State| match element.kind {
        ElementKind::OrderedList | ElementKind::Caption => counts = true,
        ElementKind::Heading => counts |= element.attributes.contains_key("numbering"),
        ElementKind::Reference => styles.enter_references(hasher),
        ElementKind::Image => images.enter(element, hasher),
        _ => {}
    };
    match content {
        Laid::Element(element) => fingerprint::element(element, &mut hasher, &mut visit),
        Laid::Cell(content, attributes) => {
            fingerprint::content(content, &mut hasher, &mut visit);
            fingerprint::properties(attributes, &mut hasher);
        }
    }
    if counts {
        return None;
    }
    width.to_bits().hash(&mut hasher);
    styles.fingerprint().hash(&mut hasher);
    state(&mut hasher);
    Some(hasher.finish())
}

pub(super) enum Laid<'content> {
    Element(&'content Element),
    Cell(&'content [Content], &'content Properties),
}
