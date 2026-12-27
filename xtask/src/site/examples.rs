//! The rendered output of the Mote examples of a page: each example is compiled
//! through the library and painted as PNG, so that a reader sees beside the
//! source what it produces.
//!
//! Painting is slow beside the rest of the generation, so a manifest records the
//! digest of each example with the number of its images, and an example whose
//! source is unchanged keeps the images already published. The images depend
//! on the renderer and on the fonts of the machine as well, which the digest
//! cannot see; `cargo site --repaint` paints every example again.
//!
//! A page of a document is cropped to its marks, since an example of a few
//! lines would otherwise show a page of blank paper. A page without a body, such
//! as a slide or a cover, is kept whole.

use mote::{
    evaluation::EvaluationOptions,
    render::{self, PngOptions},
    source::{CachingAssetResolver, FileAssetResolver},
};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

/// The examples are painted at twice the size at which they are shown: a page
/// at 96 dots to the inch, so that its text matches the text about it, and a
/// slide, which is reduced to the column in any case, at 72.
const PAGE_DOTS_PER_INCH: u32 = 192;
const SLIDE_DOTS_PER_INCH: u32 = 144;
/// The blank paper kept about the marks of a cropped page, in pixels.
const PADDING: usize = 36;
/// A channel at or above this value counts as blank paper.
const PAPER: u8 = 248;
/// An example of many pages shows its first pages alone.
const MAXIMUM_PAGES: usize = 6;

const MANIFEST: &str = "assets/examples/manifest.json";

pub(crate) struct Examples {
    files: FileAssetResolver,
    output: PathBuf,
    repaint: bool,
    /// The digest and the number of images of each published example.
    published: BTreeMap<String, (String, usize)>,
    manifest: BTreeMap<String, (String, usize)>,
    images: BTreeMap<String, Vec<u8>>,
    problems: Vec<String>,
}

/// The images of one example, as paths within the site.
pub(crate) struct Rendered {
    pub images: Vec<String>,
    pub slides: bool,
}

impl Examples {
    /// The assets that the examples name are those of the agent skill fixtures.
    pub fn new(repository: &Path, output: &Path, repaint: bool) -> Result<Self, String> {
        let files = FileAssetResolver::new(repository.join("tests/fixtures/skill"))
            .map_err(|error| error.to_string())?;
        let published = fs::read_to_string(output.join(MANIFEST))
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|value| {
                value.as_object().map(|entries| {
                    entries
                        .iter()
                        .filter_map(|(name, entry)| {
                            Some((
                                name.clone(),
                                (
                                    entry["digest"].as_str()?.to_owned(),
                                    entry["images"].as_u64()? as usize,
                                ),
                            ))
                        })
                        .collect()
                })
            })
            .unwrap_or_default();
        Ok(Self {
            files,
            output: output.to_path_buf(),
            repaint,
            published,
            manifest: BTreeMap::new(),
            images: BTreeMap::new(),
            problems: Vec::new(),
        })
    }

    /// Renders one example. A failure is recorded as a problem of the site,
    /// and the example is then shown without output.
    pub fn render(&mut self, name: &str, lua: bool, source: &str) -> Rendered {
        let slides = ["#presentation", "#document(body = false"]
            .iter()
            .any(|declaration| source.contains(declaration));
        let digest = format!(
            "{:x}",
            Sha256::digest(format!(
                "{PAGE_DOTS_PER_INCH} {SLIDE_DOTS_PER_INCH} {PADDING} {MAXIMUM_PAGES} {lua}\n{source}"
            ))
        );
        let path = |index: usize| format!("assets/examples/{name}-{}.png", index + 1);
        let pages = match self.published.get(name) {
            Some((published, count)) if !self.repaint && *published == digest => (0..*count)
                .map(|index| fs::read(self.output.join(path(index))).ok())
                .collect::<Option<Vec<_>>>(),
            _ => None,
        };
        let pages = match pages
            .map(Ok)
            .unwrap_or_else(|| self.paint(lua, slides, source))
        {
            Ok(pages) => pages,
            Err(problem) => {
                self.problems.push(format!("{name}: {problem}"));
                Vec::new()
            }
        };
        self.manifest.insert(name.to_owned(), (digest, pages.len()));
        let images = pages
            .into_iter()
            .enumerate()
            .map(|(index, bytes)| {
                self.images.insert(path(index), bytes);
                path(index)
            })
            .collect();
        Rendered { images, slides }
    }

    /// Returns every image with the manifest that describes them.
    pub fn finish(mut self) -> (BTreeMap<String, Vec<u8>>, Vec<String>) {
        let manifest: serde_json::Map<String, serde_json::Value> = self
            .manifest
            .iter()
            .map(|(name, (digest, images))| {
                (
                    name.clone(),
                    serde_json::json!({ "digest": digest, "images": images }),
                )
            })
            .collect();
        let mut text = serde_json::to_string_pretty(&manifest).expect("the manifest serializes");
        text.push('\n');
        self.images.insert(MANIFEST.to_owned(), text.into_bytes());
        (self.images, self.problems)
    }

    fn paint(&self, lua: bool, slides: bool, source: &str) -> Result<Vec<Vec<u8>>, String> {
        let resolver = CachingAssetResolver::new(&self.files);
        let document = mote::compile_with_options(
            source,
            EvaluationOptions {
                enable_lua: lua,
                asset_resolver: Some(&resolver),
                ..Default::default()
            },
        )
        .map_err(|error| error.to_string())?;
        let planned =
            render::plan(&document, &resolver, None).map_err(|error| error.to_string())?;
        let painted = render::paint_png(
            &planned.output,
            &PngOptions {
                dots_per_inch: if slides {
                    SLIDE_DOTS_PER_INCH
                } else {
                    PAGE_DOTS_PER_INCH
                },
                ..Default::default()
            },
        )
        .map_err(|error| error.to_string())?;
        let mut pages = Vec::new();
        let whole = planned.output.pages.iter().map(|page| page.without_body);
        for (page, whole) in painted.output.iter().zip(whole).take(MAXIMUM_PAGES) {
            if whole {
                pages.push(page.bytes.clone());
            } else if let Some(cropped) = crop(&page.bytes)? {
                pages.push(cropped);
            }
        }
        Ok(pages)
    }
}

/// Crops a page to its marks, or returns None for a page of blank paper.
fn crop(bytes: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("oversized PNG")?];
    let info = reader
        .next_frame(&mut pixels)
        .map_err(|error| error.to_string())?;
    pixels.truncate(info.buffer_size());
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return Err("a painted page is an RGBA image of eight bits".into());
    }
    let (width, height) = (info.width as usize, info.height as usize);
    let marked = |column: usize, row: usize| {
        let pixel = &pixels[(row * width + column) * 4..][..4];
        pixel[3] > 0 && pixel[..3].iter().any(|channel| *channel < PAPER)
    };
    let rows: Vec<usize> = (0..height)
        .filter(|row| (0..width).any(|column| marked(column, *row)))
        .collect();
    let (Some(&top), Some(&bottom)) = (rows.first(), rows.last()) else {
        return Ok(None);
    };
    let columns: Vec<usize> = (0..width)
        .filter(|column| (top..=bottom).any(|row| marked(*column, row)))
        .collect();
    let (left, right) = (columns[0], columns[columns.len() - 1]);
    let top = top.saturating_sub(PADDING);
    let left = left.saturating_sub(PADDING);
    let bottom = (bottom + PADDING).min(height - 1);
    let right = (right + PADDING).min(width - 1);
    let mut cropped = Vec::with_capacity((bottom - top + 1) * (right - left + 1) * 3);
    for row in top..=bottom {
        for column in left..=right {
            let pixel = &pixels[(row * width + column) * 4..][..4];
            // The paper is white, and a transparent pixel shows it.
            let alpha = u16::from(pixel[3]);
            cropped.extend(
                pixel[..3].iter().map(|channel| {
                    ((u16::from(*channel) * alpha + 255 * (255 - alpha)) / 255) as u8
                }),
            );
        }
    }
    let mut output = Vec::new();
    let mut encoder = png::Encoder::new(
        &mut output,
        (right - left + 1) as u32,
        (bottom - top + 1) as u32,
    );
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_compression(png::Compression::High);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&cropped))
        .map_err(|error| error.to_string())?;
    Ok(Some(output))
}
