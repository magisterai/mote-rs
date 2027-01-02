//! Native PDF and PNG painters for resolved document geometry.
mod fonts;
mod pdf;
mod png;
mod shadows;
mod support;
pub use pdf::{PdfOptions, paint_pdf, paint_pdf_with_options};
pub use png::{PngOptions, RasterPage, paint_png};

use crate::{
    contents,
    layout::{DocumentTextPlan, LayoutError, LayoutMemory, plan_document_with_images},
    measurement::{FontResolver, MeasurementError, SystemFontResolver, TextMeasurer},
    model::Document,
    presentation::pages,
    source::AssetResolver,
};
use std::{ffi::OsStr, fmt};

#[derive(Debug)]
pub enum RenderError {
    Layout(LayoutError),
    Measurement(MeasurementError),
    Invalid(String),
    Io(std::io::Error),
}
impl fmt::Display for RenderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Layout(error) => error.fmt(formatter),
            Self::Measurement(error) => error.fmt(formatter),
            Self::Invalid(message) => formatter.write_str(message),
            Self::Io(error) => error.fmt(formatter),
        }
    }
}
impl std::error::Error for RenderError {}
impl From<LayoutError> for RenderError {
    fn from(error: LayoutError) -> Self {
        Self::Layout(error)
    }
}
impl From<MeasurementError> for RenderError {
    fn from(error: MeasurementError) -> Self {
        Self::Measurement(error)
    }
}
impl From<std::io::Error> for RenderError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Debug)]
pub struct Rendered<T> {
    pub output: T,
    pub warnings: Vec<String>,
}

pub fn plan(
    document: &Document,
    resolver: &dyn AssetResolver,
    source_name: Option<&OsStr>,
) -> Result<Rendered<DocumentTextPlan>, RenderError> {
    let fonts = SystemFontResolver::new();
    plan_with_fonts(document, resolver, source_name, Some(&fonts))
}

/// Passing no font resolver makes layout independent of installed font discovery.
pub fn plan_with_fonts(
    document: &Document,
    resolver: &dyn AssetResolver,
    source_name: Option<&OsStr>,
    fonts: Option<&dyn FontResolver>,
) -> Result<Rendered<DocumentTextPlan>, RenderError> {
    let memory = &mut LayoutMemory::default();
    plan_with_memory(document, resolver, source_name, fonts, memory)
}

/// Plans a document that is planned time and again as it is edited. What is as it was is taken from
/// the memory, which belongs to one document, one resolver of its files and one of its fonts.
pub fn plan_with_memory(
    document: &Document,
    resolver: &dyn AssetResolver,
    source_name: Option<&OsStr>,
    fonts: Option<&dyn FontResolver>,
    memory: &mut LayoutMemory,
) -> Result<Rendered<DocumentTextPlan>, RenderError> {
    crate::charts::validate_document(document)
        .map_err(|error| RenderError::Invalid(error.to_string()))?;
    let document = &*pages::with_font(document);
    if !contents::is_stated(document) {
        return plan_filled(document, resolver, source_name, fonts, memory);
    }
    // The numbers in the contents are those of the pages that the layout with the
    // contents has made. Another number seldom moves a line.
    let mut pages = std::mem::take(&mut memory.contents);
    for _ in 0..CONTENTS_PASSES {
        let filled = contents::resolve(document, &pages, contents::Unplaced::Awaited);
        let mut rendered = plan_filled(&filled.document, resolver, source_name, fonts, memory)?;
        let found = contents::pages(&rendered.output);
        rendered.warnings.extend(filled.warnings);
        if found == pages {
            memory.contents = pages;
            return Ok(rendered);
        }
        pages = found;
    }
    Err(RenderError::Invalid(
        "the page numbers of the contents do not settle".into(),
    ))
}

const CONTENTS_PASSES: usize = 8;

/// Plans a document whose contents are filled in.
fn plan_filled(
    document: &Document,
    resolver: &dyn AssetResolver,
    source_name: Option<&OsStr>,
    fonts: Option<&dyn FontResolver>,
    memory: &mut LayoutMemory,
) -> Result<Rendered<DocumentTextPlan>, RenderError> {
    let document = &*crate::text_effects::resolved(document, false);
    let (document, contained) = crate::containment::contained(document);
    let document = &*document;
    let mut measurer = TextMeasurer::new(document, resolver, source_name);
    if let Some(fonts) = fonts {
        measurer = measurer.with_font_resolver(fonts);
    }
    let mut measurer = measurer.with_memory(std::mem::take(memory));
    let parts = pages::parts(document);
    let whole = pages::sections(document);
    let sections = parts.as_deref().unwrap_or(&whole);
    let mut images =
        crate::media::ImageCatalog::load(sections, resolver, source_name, &measurer.memory.images);
    for section in sections.iter() {
        if section.body != Some(false) {
            images.prepare_all(&section.content);
        }
        for story in section.stories() {
            images.prepare_all(&story.content);
        }
    }
    // A page without a body that states its number is planned again once the
    // text before it has made its pages.
    let (mut numbers, mut total) = (Vec::new(), 1);
    let (pages, mut output) = loop {
        let pages = match &parts {
            Some(parts) => crate::layout::presentation::plan_pages(
                document,
                parts,
                &numbers,
                total,
                &mut measurer,
                resolver,
                source_name,
            )?,
            None => DocumentTextPlan::default(),
        };
        let output =
            plan_document_with_images(document, parts.as_deref(), &pages, &mut measurer, &images)?;
        let planned = pages::numbers(parts.as_deref().unwrap_or_default(), &output);
        if planned == numbers && total == output.pages.len() || planned.is_empty() {
            break (pages, output);
        }
        (numbers, total) = (planned, output.pages.len());
    };
    let stated = |properties, name| crate::properties::first_text(properties, &[name]);
    output.title = stated(&document.metadata, "title");
    output.language = stated(&document.defaults, "language");
    let painted = lay_backgrounds(
        document,
        sections,
        &mut output.pages,
        &mut measurer,
        resolver,
        source_name,
    )?;
    let mut warnings = match &parts {
        _ if measurer.memory.is_silent => Default::default(),
        Some(parts) => support::warnings(&pages::text_of(document, parts)),
        None => support::warnings(document),
    };
    warnings.extend(contained);
    warnings.extend(pages.warnings);
    warnings.extend(painted);
    warnings.extend(
        images
            .warnings
            .into_iter()
            .map(|warning| format!("{warning}; emitted placeholder text")),
    );
    warnings.extend(output.warnings.iter().cloned());
    warnings.extend(measurer.take_warnings());
    *memory = measurer.into_memory();
    for fragment in output
        .pages
        .iter()
        .flat_map(|page| page.text_lines())
        .flat_map(|line| &line.fragments)
    {
        if let Some(reason) = &fragment.font.substitution {
            warnings.insert(format!(
                "font {:?} {} was substituted: {reason}",
                fragment.style.measurement.font,
                fragment.font.variant.as_text()
            ));
        }
        for character in &fragment.missing_codepoints {
            warnings.insert(format!(
                "font {:?} {} replaces missing glyph U+{:04X} with '?'",
                fragment.font.family,
                fragment.font.variant.as_text(),
                *character as u32
            ));
        }
    }
    Ok(Rendered {
        output,
        warnings: warnings.into_iter().collect(),
    })
}

/// Lays the background of each section behind the pages of its text, and returns
/// the warnings of what could not be painted.
fn lay_backgrounds(
    document: &Document,
    sections: &[crate::model::Section],
    pages: &mut [crate::layout::TextPage],
    measurer: &mut TextMeasurer<'_>,
    resolver: &dyn AssetResolver,
    source_name: Option<&OsStr>,
) -> Result<Vec<String>, RenderError> {
    let backdrops = pages::backdrops(document, sections);
    let stated: Vec<_> = backdrops.iter().flatten().cloned().collect();
    if stated.is_empty() {
        return Ok(Vec::new());
    }
    let planned = crate::layout::presentation::plan_pages(
        document,
        &stated,
        &[],
        1,
        measurer,
        resolver,
        source_name,
    )?;
    let mut backgrounds = planned.pages.into_iter();
    let backgrounds: Vec<_> = backdrops
        .iter()
        .map(|backdrop| backdrop.as_ref().and_then(|_| backgrounds.next()))
        .collect();
    for page in pages
        .iter_mut()
        .filter(|page| !page.without_body && !page.is_left_empty)
    {
        if let Some(Some(background)) = backgrounds.get(page.section_index) {
            page.lay_upon(background.clone());
        }
    }
    Ok(planned.warnings)
}

/// Returns the numbers of the pages without a body, where one of them states its
/// number, and the number of all pages.
pub(crate) fn page_numbers(
    document: &Document,
    parts: &[crate::model::Section],
    resolver: &dyn AssetResolver,
    source_name: Option<&OsStr>,
    fonts: Option<&dyn FontResolver>,
) -> Result<(Vec<usize>, usize), RenderError> {
    if !pages::state_numbers(parts) {
        return Ok((Vec::new(), 1));
    }
    let plan = plan_with_fonts(document, resolver, source_name, fonts)?.output;
    Ok((pages::numbers(parts, &plan), plan.pages.len()))
}

/// Plans a document as PPTX divides it: one that is text alone consists of slides
/// there, and any other is planned as it is.
pub fn plan_slides(
    document: &Document,
    resolver: &dyn AssetResolver,
    source_name: Option<&OsStr>,
    fonts: Option<&dyn FontResolver>,
) -> Result<Rendered<DocumentTextPlan>, RenderError> {
    plan_with_fonts(&pages::slides_of(document), resolver, source_name, fonts)
}

/// Returns the time in seconds at which the animation of a document ends:
/// the latest end of an effect or of the stated duration of a slide.
pub fn animation_end(document: &Document) -> f64 {
    crate::presentation::animation::end(document)
}

pub fn emit_pdf(
    document: &Document,
    resolver: &dyn AssetResolver,
    source_name: Option<&OsStr>,
) -> Result<Rendered<Vec<u8>>, RenderError> {
    let planned = plan(document, resolver, source_name)?;
    Ok(Rendered {
        output: paint_pdf(&planned.output)?,
        warnings: planned.warnings,
    })
}

pub fn emit_png(
    document: &Document,
    resolver: &dyn AssetResolver,
    source_name: Option<&OsStr>,
    options: &PngOptions,
) -> Result<Rendered<Vec<RasterPage>>, RenderError> {
    let planned = plan(document, resolver, source_name)?;
    let mut painted = paint_png(&planned.output, options)?;
    painted.warnings.extend(planned.warnings);
    painted.warnings.sort();
    painted.warnings.dedup();
    Ok(painted)
}

fn color(value: &str) -> Result<[u8; 3], RenderError> {
    if value.len() != 6 {
        return Err(RenderError::Invalid(format!(
            "invalid paint color: {value:?}"
        )));
    }
    let number = u32::from_str_radix(value, 16)
        .map_err(|_| RenderError::Invalid(format!("invalid paint color: {value:?}")))?;
    Ok([(number >> 16) as u8, (number >> 8) as u8, number as u8])
}

fn validate_plan(plan: &DocumentTextPlan) -> Result<(), RenderError> {
    for geometry in
        std::iter::once(plan.geometry).chain(plan.pages.iter().filter_map(|page| page.geometry))
    {
        if !geometry.width.is_finite()
            || !geometry.height.is_finite()
            || geometry.width <= 0.0
            || geometry.height <= 0.0
            || geometry.width > 14400.0
            || geometry.height > 14400.0
        {
            return Err(RenderError::Invalid(
                "painted page dimensions must be positive and at most 14,400 points".into(),
            ));
        }
    }
    if plan.pages.len() > i32::MAX as usize {
        return Err(RenderError::Invalid("too many pages".into()));
    }
    for page in &plan.pages {
        let mut seen = vec![false; page.lines.len()];
        let mut clip_depth = 0usize;
        let mut rotation_clips = Vec::new();
        let mut part_depth = 0usize;
        for operation in &page.operations {
            match operation {
                crate::layout::PageOperation::PushRotation { degrees, center } => {
                    if !degrees.is_finite()
                        || center.iter().any(|value| !value.is_finite())
                        || rotation_clips.len() >= 16
                    {
                        return Err(RenderError::Invalid(
                            "invalid or excessively nested page rotation".into(),
                        ));
                    }
                    rotation_clips.push(clip_depth);
                }
                crate::layout::PageOperation::PopRotation => {
                    if rotation_clips.pop() != Some(clip_depth) {
                        return Err(RenderError::Invalid("unbalanced page rotation".into()));
                    }
                }
                crate::layout::PageOperation::PushLayer { matrix, opacity } => {
                    if matrix.iter().any(|value| !value.is_finite())
                        || !(0.0..=1.0).contains(opacity)
                        || rotation_clips.len() >= 16
                    {
                        return Err(RenderError::Invalid(
                            "invalid or excessively nested page layer".into(),
                        ));
                    }
                    rotation_clips.push(clip_depth);
                }
                crate::layout::PageOperation::BeginPart(_) => part_depth += 1,
                crate::layout::PageOperation::EndPart => {
                    part_depth = part_depth
                        .checked_sub(1)
                        .ok_or_else(|| RenderError::Invalid("unbalanced parts of a page".into()))?;
                }
                crate::layout::PageOperation::PopLayer => {
                    if rotation_clips.pop() != Some(clip_depth) {
                        return Err(RenderError::Invalid("unbalanced page layer".into()));
                    }
                }
                crate::layout::PageOperation::Path(path) => {
                    if path.points.len() < if path.closed { 3 } else { 2 }
                        || path.further.iter().any(|contour| contour.len() < 3)
                        || std::iter::once(&path.points)
                            .chain(&path.further)
                            .flatten()
                            .flatten()
                            .any(|value| !value.is_finite())
                    {
                        return Err(RenderError::Invalid("invalid painted path geometry".into()));
                    }
                    if let Some(fill) = &path.fill {
                        color(&fill.color)?;
                    }
                    if let Some(stroke) = &path.stroke {
                        color(&stroke.paint.color)?;
                        if !stroke.width.is_finite()
                            || stroke.width <= 0.0
                            || stroke
                                .dash
                                .iter()
                                .any(|value| !value.is_finite() || *value <= 0.0)
                        {
                            return Err(RenderError::Invalid("invalid painted path stroke".into()));
                        }
                    }
                }

                crate::layout::PageOperation::PaintedRectangle {
                    bounds,
                    fill,
                    stroke,
                } => {
                    if bounds.iter().any(|value| !value.is_finite())
                        || bounds[2] <= 0.0
                        || bounds[3] <= 0.0
                    {
                        return Err(RenderError::Invalid(
                            "invalid painted rectangle geometry".into(),
                        ));
                    }
                    if let Some(fill) = fill {
                        color(&fill.color)?;
                    }
                    if let Some(stroke) = stroke {
                        color(&stroke.paint.color)?;
                        if !stroke.width.is_finite()
                            || stroke.width <= 0.0
                            || stroke
                                .dash
                                .iter()
                                .any(|value| !value.is_finite() || *value <= 0.0)
                        {
                            return Err(RenderError::Invalid(
                                "invalid painted rectangle stroke".into(),
                            ));
                        }
                    }
                }
                crate::layout::PageOperation::PushClip(bounds) => {
                    if !bounds.iter().all(|value| value.is_finite())
                        || bounds[2] <= 0.0
                        || bounds[3] <= 0.0
                    {
                        return Err(RenderError::Invalid("invalid page clip".into()));
                    }
                    clip_depth += 1;
                }
                crate::layout::PageOperation::PopClip => {
                    if rotation_clips
                        .last()
                        .is_some_and(|depth| clip_depth <= *depth)
                    {
                        return Err(RenderError::Invalid(
                            "page clip crosses a rotation boundary".into(),
                        ));
                    }
                    clip_depth = clip_depth
                        .checked_sub(1)
                        .ok_or_else(|| RenderError::Invalid("unbalanced page clip".into()))?;
                }
                crate::layout::PageOperation::Stroke { rule, dash, .. } => {
                    if !rule
                        .start
                        .iter()
                        .chain(&rule.end)
                        .chain([&rule.width])
                        .all(|value| value.is_finite())
                        || rule.width <= 0.0
                        || dash.iter().any(|value| !value.is_finite() || *value <= 0.0)
                    {
                        return Err(RenderError::Invalid("invalid patterned rule".into()));
                    }
                    color(&rule.color)?;
                }
                crate::layout::PageOperation::OutlineRectangle {
                    bounds,
                    width,
                    color: color_value,
                } => {
                    if !bounds.iter().chain([width]).all(|value| value.is_finite())
                        || bounds[2] <= 0.0
                        || bounds[3] <= 0.0
                        || *width <= 0.0
                    {
                        return Err(RenderError::Invalid("invalid rectangle outline".into()));
                    }
                    color(color_value)?;
                }
                crate::layout::PageOperation::Image(image) => {
                    let raster = &image.image.raster;
                    let byte_count = u64::from(raster.width)
                        .checked_mul(u64::from(raster.height))
                        .and_then(|pixels| pixels.checked_mul(4));
                    if !image
                        .bounds
                        .iter()
                        .chain(&image.clip)
                        .chain([&image.rotation])
                        .all(|value| value.is_finite())
                        || image.bounds[2] <= 0.0
                        || image.bounds[3] <= 0.0
                        || image.clip[2] <= 0.0
                        || image.clip[3] <= 0.0
                        || raster.width == 0
                        || raster.height == 0
                        || byte_count != Some(raster.pixels.len() as u64)
                    {
                        return Err(RenderError::Invalid("invalid positioned image".into()));
                    }
                }
                crate::layout::PageOperation::Text(index) => {
                    let Some(visited) = seen.get_mut(*index) else {
                        return Err(RenderError::Invalid(
                            "page operation refers to a missing text line".into(),
                        ));
                    };
                    if *visited {
                        return Err(RenderError::Invalid("page repeats a text line".into()));
                    }
                    *visited = true;
                }
                crate::layout::PageOperation::Rectangle(rectangle) => {
                    if ![
                        rectangle.x,
                        rectangle.top,
                        rectangle.width,
                        rectangle.height,
                    ]
                    .iter()
                    .all(|value| value.is_finite())
                        || rectangle.width <= 0.0
                        || rectangle.height <= 0.0
                    {
                        return Err(RenderError::Invalid("invalid page rectangle".into()));
                    }
                    color(&rectangle.color)?;
                }
                crate::layout::PageOperation::Rule(rule) => {
                    if !rule
                        .start
                        .iter()
                        .chain(&rule.end)
                        .chain([&rule.width])
                        .all(|value| value.is_finite())
                        || rule.width <= 0.0
                    {
                        return Err(RenderError::Invalid("invalid page rule".into()));
                    }
                    color(&rule.color)?;
                }
                crate::layout::PageOperation::ListMarker(marker) => {
                    if !marker
                        .slot
                        .iter()
                        .chain([&marker.baseline, &marker.font_size])
                        .all(|value| value.is_finite())
                        || marker.slot[2] <= 0.0
                        || marker.slot[3] <= 0.0
                        || marker.font_size <= 0.0
                    {
                        return Err(RenderError::Invalid("invalid list marker slot".into()));
                    }
                }
            }
        }
        if !rotation_clips.is_empty() {
            return Err(RenderError::Invalid("unbalanced page rotation".into()));
        }
        if clip_depth != 0 {
            return Err(RenderError::Invalid("unbalanced page clip".into()));
        }
        if seen.iter().any(|visited| !visited) {
            return Err(RenderError::Invalid("page omits a text line".into()));
        }
    }
    for line in plan.pages.iter().flat_map(|page| page.text_lines()) {
        if ![line.x, line.baseline, line.height, line.width]
            .iter()
            .all(|value| value.is_finite())
            || line.height <= 0.0
            || line.width < 0.0
        {
            return Err(RenderError::Invalid(
                "invalid painted text line geometry".into(),
            ));
        }
        for fragment in &line.fragments {
            if ![
                fragment.x,
                fragment.baseline,
                fragment.width,
                fragment.style.measurement.size_points,
            ]
            .iter()
            .all(|value| value.is_finite())
                || fragment.style.measurement.size_points <= 0.0
            {
                return Err(RenderError::Invalid(
                    "invalid painted text fragment geometry".into(),
                ));
            }
            color(&fragment.style.color)?;
        }
        for rectangle in &line.highlights {
            if ![
                rectangle.x,
                rectangle.top,
                rectangle.width,
                rectangle.height,
            ]
            .iter()
            .all(|value| value.is_finite())
                || rectangle.width < 0.0
                || rectangle.height < 0.0
            {
                return Err(RenderError::Invalid(
                    "invalid painted rectangle geometry".into(),
                ));
            }
            color(&rectangle.color)?;
        }
        for stroke in &line.decorations {
            if ![stroke.start, stroke.end, stroke.y, stroke.width]
                .iter()
                .all(|value| value.is_finite())
                || stroke.width <= 0.0
            {
                return Err(RenderError::Invalid(
                    "invalid painted stroke geometry".into(),
                ));
            }
            color(&stroke.color)?;
        }
    }
    Ok(())
}
