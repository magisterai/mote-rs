mod fonts;
mod images;
mod paths;
mod properties;
mod structure;
use super::{RenderError, Rendered, color, fonts::RasterFonts, shadows, validate_plan};
use crate::{
    layout::{
        DocumentTextPlan, HighlightRectangle, ListMarker, ListMarkerKind, PageOperation, Rule,
        TextFragment, TextLine,
    },
    measurement::glyphs,
};
use flate2::{Compression, write::ZlibEncoder};
use pdf_writer::{Content, Filter, Name, Pdf, Rect, Ref, Str, TextStr};
use std::io::Write;
use structure::{Marking, Painted, Structure};

#[derive(Debug, Clone, Default)]
pub struct PdfOptions {
    /// Embed Helvetica, Times and Courier, which a PDF otherwise only names and
    /// a reader supplies.
    pub embed_core_fonts: bool,
}

pub fn paint_pdf(plan: &DocumentTextPlan) -> Result<Vec<u8>, RenderError> {
    Ok(paint_pdf_with_options(plan, &PdfOptions::default())?.output)
}

pub fn paint_pdf_with_options(
    plan: &DocumentTextPlan,
    options: &PdfOptions,
) -> Result<Rendered<Vec<u8>>, RenderError> {
    validate_plan(plan)?;
    let mut document = Pdf::new();
    document.set_version(1, 7);
    let mut objects = Objects::default();
    let mut warnings = Vec::new();
    let mut outlines = RasterFonts::default();
    let catalog = objects.allocate();
    let page_tree = objects.allocate();
    let fonts = fonts::Fonts::write(plan, &mut document, &mut objects, options, &mut warnings)?;
    let page_ids: Vec<_> = (0..plan.pages.len().max(1))
        .map(|_| objects.allocate())
        .collect();
    let mut structure = Structure::default();
    let destinations = crate::layout::references::destinations(&plan.pages);
    // An empty source still produces a useful, valid one-page PDF.
    for page_index in 0..plan.pages.len().max(1) {
        let geometry = plan
            .pages
            .get(page_index)
            .and_then(|page| page.geometry)
            .unwrap_or(plan.geometry);
        let page_id = page_ids[page_index];
        let content_id = objects.allocate();

        let mut content = Content::new();
        let mut marking = Marking::new(&mut structure, page_index);
        let mut page_images: Vec<(String, Ref)> = Vec::new();
        let mut paints = paths::Paints::default();
        // A layer of full opacity is a transformation of the content about
        // it. A fainter one is a transparency group, so that its parts fade
        // together and do not show through one another.
        let mut layers: Vec<Option<FaintLayer>> = Vec::new();
        if let Some(page) = plan.pages.get(page_index) {
            for (place, operation) in page.operations.iter().enumerate() {
                match operation {
                    PageOperation::BeginPart(_) | PageOperation::EndPart => {}
                    // A mark neither begins nor ends within a state of the page.
                    PageOperation::PushRotation { .. }
                    | PageOperation::PopRotation
                    | PageOperation::PushLayer { .. }
                    | PageOperation::PopLayer
                    | PageOperation::PushClip(_)
                    | PageOperation::PopClip => marking.close(&mut content),
                    PageOperation::Image(image) => {
                        if image.link.is_some() {
                            marking.picture_link(place);
                        }
                        marking.mark(&mut content, Painted::Content);
                    }
                    PageOperation::ListMarker(_) => marking.mark(&mut content, Painted::Content),
                    // The shadow of a text and its ground are no part of it.
                    _ => marking.mark(&mut content, Painted::Area),
                }
                match operation {
                    PageOperation::BeginPart(part) => marking.begin_part(part),
                    PageOperation::EndPart => marking.end_part(),
                    PageOperation::PushLayer { matrix, opacity } => {
                        let [first, second, third, fourth, horizontal, vertical] = *matrix;
                        let height = geometry.height;
                        let matrix = [
                            first,
                            -second,
                            -third,
                            fourth,
                            third * height + horizontal,
                            height - fourth * height - vertical,
                        ]
                        .map(|value| ((value * 100000.0).round() / 100000.0) as f32);
                        if *opacity >= 1.0 {
                            content.save_state().transform(matrix);
                            layers.push(None);
                        } else {
                            let reference = objects.allocate();
                            marking.begin_stream(&mut content, reference);
                            layers.push(Some(FaintLayer {
                                parent: std::mem::replace(&mut content, Content::new()),
                                matrix,
                                opacity: *opacity,
                                reference,
                            }));
                        }
                    }
                    PageOperation::PopLayer => {
                        match layers.pop().expect("validated layer nesting") {
                            None => {
                                content.restore_state();
                            }
                            Some(FaintLayer {
                                parent,
                                matrix,
                                opacity,
                                reference,
                            }) => {
                                let key = marking.end_stream(&mut content);
                                let layer = std::mem::replace(&mut content, parent);
                                let bytes = compress(&layer.finish())?;
                                let mut form = document.form_xobject(reference, &bytes);
                                form.filter(Filter::FlateDecode);
                                form.bbox(Rect::new(
                                    0.0,
                                    0.0,
                                    geometry.width as f32,
                                    geometry.height as f32,
                                ));
                                form.struct_parents(key);
                                form.group().transparency();
                                let mut resources = form.resources();
                                if !page_images.is_empty() {
                                    let mut images = resources.x_objects();
                                    for (name, reference) in &page_images {
                                        images.pair(Name(name.as_bytes()), *reference);
                                    }
                                }
                                paints.list(&mut resources);
                                let mut form_fonts = resources.fonts();
                                for font in &fonts.entries {
                                    form_fonts.pair(Name(font.resource.as_bytes()), font.reference);
                                }
                                drop(form_fonts);
                                drop(resources);
                                drop(form);
                                let alpha = (opacity * 255.0).round() as u8;
                                let state = paints.name(alpha, alpha, &mut document, &mut objects);
                                let name = format!("Layer{}", page_images.len() + 1);
                                content
                                    .save_state()
                                    .transform(matrix)
                                    .set_parameters(Name(state.as_bytes()))
                                    .x_object(Name(name.as_bytes()))
                                    .restore_state();
                                page_images.push((name, reference));
                            }
                        }
                    }
                    PageOperation::PushRotation { degrees, center } => {
                        let (sine, cosine) = degrees.to_radians().sin_cos();
                        let [horizontal, vertical] = [center[0], geometry.height - center[1]];
                        let matrix = [
                            cosine,
                            -sine,
                            sine,
                            cosine,
                            horizontal - cosine * horizontal - sine * vertical,
                            vertical + sine * horizontal - cosine * vertical,
                        ]
                        .map(|value| ((value * 100000.0).round() / 100000.0) as f32);
                        content.save_state().transform(matrix);
                    }
                    PageOperation::PopRotation => {
                        content.restore_state();
                    }

                    PageOperation::PaintedRectangle {
                        bounds,
                        fill,
                        stroke,
                    } => paths::draw_rectangle(
                        &mut content,
                        *bounds,
                        fill.as_ref(),
                        stroke.as_ref(),
                        geometry.height,
                        &mut document,
                        &mut objects,
                        &mut paints,
                    )?,
                    PageOperation::Path(path) => paths::draw(
                        &mut content,
                        path,
                        geometry.height,
                        &mut document,
                        &mut objects,
                        &mut paints,
                    )?,
                    PageOperation::PushClip(bounds) => {
                        content
                            .save_state()
                            .rect(
                                rounded(bounds[0]),
                                rounded(geometry.height - bounds[1]),
                                rounded(bounds[2]),
                                -rounded(bounds[3]),
                            )
                            .clip_nonzero()
                            .end_path();
                    }
                    PageOperation::PopClip => {
                        content.restore_state();
                    }
                    PageOperation::Stroke {
                        rule,
                        dash,
                        round_cap,
                    } => {
                        content
                            .save_state()
                            .set_dash_pattern(dash.iter().map(|value| rounded(*value)), 0.0)
                            .set_line_cap(if *round_cap {
                                pdf_writer::types::LineCapStyle::RoundCap
                            } else {
                                pdf_writer::types::LineCapStyle::ButtCap
                            });
                        paint_rule(&mut content, rule, geometry.height)?;
                        content.restore_state();
                    }
                    PageOperation::OutlineRectangle {
                        bounds,
                        width,
                        color: color_value,
                    } => {
                        let [red, green, blue] = color(color_value)?.map(|channel| {
                            ((f64::from(channel) / 255.0 * 1000.0).round() / 1000.0) as f32
                        });
                        content
                            .set_stroke_rgb(red, green, blue)
                            .set_line_width(rounded(*width))
                            .rect(
                                rounded(bounds[0]),
                                rounded(geometry.height - bounds[1]),
                                rounded(bounds[2]),
                                -rounded(bounds[3]),
                            )
                            .stroke();
                    }
                    PageOperation::Image(image) => {
                        let reference = images::write(image, &mut document, &mut objects)?;
                        let name = format!("Image{}", page_images.len() + 1);
                        images::paint(image, &mut content, &name, geometry.height);
                        page_images.push((name, reference));
                    }
                    PageOperation::Text(index) => {
                        let line = &page.lines[*index].line;
                        for (shadow, fragments) in shadows::shaded(&line.fragments) {
                            let shade = shadows::paint(
                                shadow,
                                fragments,
                                shadows::PDF_SCALE,
                                &mut outlines,
                            )?;
                            let Some(shade) = shade else { continue };
                            let image = shade.positioned(shadows::PDF_SCALE);
                            let reference = images::write(&image, &mut document, &mut objects)?;
                            let name = format!("Image{}", page_images.len() + 1);
                            images::paint(&image, &mut content, &name, geometry.height);
                            page_images.push((name, reference));
                        }
                        paint_line(
                            &mut content,
                            (*index, line),
                            &mut marking,
                            geometry.height,
                            &fonts,
                            "",
                            &mut |alpha| paints.name(alpha, alpha, &mut document, &mut objects),
                        )?
                    }
                    PageOperation::Rectangle(rectangle) => {
                        paint_rectangle(&mut content, rectangle, geometry.height)?
                    }
                    PageOperation::Rule(rule) => paint_rule(&mut content, rule, geometry.height)?,
                    PageOperation::ListMarker(marker) => paint_marker(
                        &mut content,
                        marker,
                        &mut marking,
                        geometry.height,
                        &fonts,
                        &mut |alpha| paints.name(alpha, alpha, &mut document, &mut objects),
                    )?,
                }
            }
        }
        let links = std::mem::take(&mut marking.links);
        let key = marking.end_stream(&mut content);
        let content_bytes = compress(&content.finish())?;
        document
            .stream(content_id, &content_bytes)
            .filter(Filter::FlateDecode);
        let mut annotations = Vec::new();
        if let Some(page) = plan.pages.get(page_index) {
            let mut rotations = Vec::new();
            for (place, operation) in page.operations.iter().enumerate() {
                match operation {
                    PageOperation::PushRotation { degrees, center } => {
                        rotations.push((*degrees, *center))
                    }
                    PageOperation::PopRotation => {
                        rotations.pop();
                    }
                    _ => {}
                }
                if let PageOperation::Image(image) = operation
                    && let Some(target) = &image.link
                {
                    let reference = objects.allocate();
                    annotations.push(reference);
                    let mut annotation = document.annotation(reference);
                    annotation
                        .subtype(pdf_writer::types::AnnotationType::Link)
                        .rect(images::annotation_bounds(
                            image,
                            geometry.height,
                            &rotations,
                        ))
                        .border(0.0, 0.0, 0.0, None)
                        .contents(TextStr(target));
                    if let Some(link) = links.get(&(usize::MAX, place)) {
                        let key = structure.annotation(*link, page_index, reference);
                        annotation.struct_parent(key);
                    }
                    annotation
                        .action()
                        .action_type(pdf_writer::types::ActionType::Uri)
                        .uri(Str(target.as_bytes()));
                }
            }
            for (line, placed) in page.lines.iter().enumerate() {
                let mut link = None;
                for (index, fragment) in placed.line.fragments.iter().enumerate() {
                    // The fragments of a link follow each other.
                    link = links.get(&(line, index)).copied().or(link);
                    if let Some(target) =
                        fragment.link.as_ref().or(fragment.internal_target.as_ref())
                    {
                        if fragment.advance <= 0.0 {
                            continue;
                        }
                        let reference = objects.allocate();
                        annotations.push(reference);
                        let mut annotation = document.annotation(reference);
                        annotation
                            .subtype(pdf_writer::types::AnnotationType::Link)
                            .rect(Rect::new(
                                rounded(fragment.x),
                                rounded(geometry.height - placed.top - placed.line.height),
                                rounded(fragment.x + fragment.advance),
                                rounded(geometry.height - placed.top),
                            ))
                            .border(0.0, 0.0, 0.0, None);
                        // Assistive software says what the link is.
                        let words = fragment.tooltip.as_ref().unwrap_or(target);
                        annotation.contents(TextStr(words));
                        if let Some(link) = link {
                            let key = structure.annotation(link, page_index, reference);
                            annotation.struct_parent(key);
                        } else {
                            structure.has_loose_links = true;
                        }
                        if fragment.internal_target.is_some() {
                            if let Some((destination_page, position)) = destinations.get(target) {
                                let destination_height = plan.pages[*destination_page]
                                    .geometry
                                    .unwrap_or(plan.geometry)
                                    .height;
                                annotation
                                    .action()
                                    .action_type(pdf_writer::types::ActionType::GoTo)
                                    .destination()
                                    .page(page_ids[*destination_page])
                                    .xyz(0.0, rounded(destination_height - position[1]), None);
                            }
                        } else {
                            annotation
                                .action()
                                .action_type(pdf_writer::types::ActionType::Uri)
                                .uri(Str(target.as_bytes()));
                        }
                    }
                }
            }
        }
        let mut page = document.page(page_id);
        if !annotations.is_empty() {
            page.annotations(annotations);
        }
        page.struct_parents(key)
            .tab_order(pdf_writer::types::TabOrder::StructureOrder)
            .parent(page_tree)
            .media_box(Rect::new(
                0.0,
                0.0,
                geometry.width as f32,
                geometry.height as f32,
            ))
            .contents(content_id);
        let mut resources = page.resources();
        if !page_images.is_empty() {
            let mut images = resources.x_objects();
            for (name, reference) in page_images {
                images.pair(Name(name.as_bytes()), reference);
            }
        }
        paints.list(&mut resources);
        let mut page_fonts = resources.fonts();
        for font in &fonts.entries {
            page_fonts.pair(Name(font.resource.as_bytes()), font.reference);
        }
    }
    document
        .pages(page_tree)
        .count(page_ids.len() as i32)
        .kids(page_ids.iter().copied());
    properties::write(
        plan,
        structure,
        properties::Written {
            catalog,
            page_tree,
            pages: &page_ids,
            is_embedded: fonts.are_embedded,
        },
        &mut document,
        &mut objects,
        &mut warnings,
    );
    Ok(Rendered {
        output: document.finish(),
        warnings,
    })
}
fn paint_line(
    content: &mut Content,
    (index, line): (usize, &TextLine),
    marking: &mut Marking,
    page_height: f64,
    fonts: &fonts::Fonts,
    actual_text_suffix: &str,
    opacity: &mut dyn FnMut(u8) -> String,
) -> Result<(), RenderError> {
    if !line.highlights.is_empty() {
        marking.mark(content, Painted::Area);
    }
    for rectangle in &line.highlights {
        paint_rectangle(content, rectangle, page_height)?;
    }
    let mut start = 0;
    for fragments in line.fragments.chunk_by(|first, second| {
        target(first) == target(second) && first.formula.is_none() && second.formula.is_none()
    }) {
        let first = &fragments[0];
        let own = if first.formula.is_some() {
            marking.formula(&first.text)
        } else if target(first).is_some() {
            marking.link(index, start)
        } else {
            None
        };
        match own {
            Some(element) => marking.mark_as(content, Some(element)),
            None => marking.mark(content, Painted::Content),
        }
        let above = start.checked_sub(1).map(|above| &line.fragments[above]);
        start += fragments.len();
        let ending = if start == line.fragments.len() {
            actual_text_suffix
        } else {
            ""
        };
        let spoken = actual_text(above, fragments) + ending;
        paint_fragments(content, fragments, &spoken, page_height, fonts, opacity)?;
    }
    if !line.decorations.is_empty() {
        marking.mark(content, Painted::Area);
    }
    for stroke in &line.decorations {
        let mut points = stroke.wave_points();
        if points.is_empty() {
            points = vec![[stroke.start, stroke.y], [stroke.end, stroke.y]];
        }
        let [red, green, blue] = color(&stroke.color)?
            .map(|channel| ((f64::from(channel) / 255.0 * 1000.0).round() / 1000.0) as f32);
        if stroke.alpha < 255 {
            let state = opacity(stroke.alpha);
            content.save_state().set_parameters(Name(state.as_bytes()));
        }
        content.set_dash_pattern(stroke.dash.iter().map(|value| rounded(*value)), 0.0);
        content
            .set_stroke_rgb(red, green, blue)
            .set_line_width(rounded(stroke.width))
            .move_to(rounded(points[0][0]), rounded(page_height - points[0][1]));
        for point in &points[1..] {
            content.line_to(rounded(point[0]), rounded(page_height - point[1]));
        }
        content.stroke();
        content.set_dash_pattern([], 0.0);
        if stroke.alpha < 255 {
            content.restore_state();
        }
    }
    Ok(())
}
/// A layer that is drawn as one picture, and the content about it.
struct FaintLayer {
    parent: Content,
    matrix: [f32; 6],
    opacity: f64,
    reference: Ref,
}
/// Where a fragment leads.
fn target(fragment: &TextFragment) -> Option<&String> {
    fragment.link.as_ref().or(fragment.internal_target.as_ref())
}
/// The text of some fragments with the spaces between them, where `above` is the one before them.
fn actual_text(above: Option<&TextFragment>, fragments: &[TextFragment]) -> String {
    let mut text = String::new();
    let mut previous = above;
    for fragment in fragments {
        if let Some(previous) = previous
            && !previous.text.ends_with(char::is_whitespace)
            && !fragment.text.starts_with(char::is_whitespace)
            && fragment.x - previous.x - previous.width > 0.5
        {
            text.push(' ');
        }
        text.extend(fragment.text.chars().map(crate::numbering::plain_sign));
        previous = Some(fragment);
    }
    text
}
fn paint_fragments(
    content: &mut Content,
    fragments: &[TextFragment],
    actual_text: &str,
    page_height: f64,
    fonts: &fonts::Fonts,
    opacity: &mut dyn FnMut(u8) -> String,
) -> Result<(), RenderError> {
    let preserve_actual_text = !actual_text.is_empty()
        && fragments
            .iter()
            .any(|fragment| fragment.font.bytes.is_some());
    if preserve_actual_text {
        content
            .begin_marked_content_with_properties(Name(b"Span"))
            .properties()
            .actual_text(TextStr(actual_text));
    }
    for fragment in fragments {
        if let Some(formula) = &fragment.formula {
            paint_formula(content, fragment, formula, page_height, fonts)?;
            continue;
        }
        if fragment.text.is_empty() {
            continue;
        }
        let font = fonts.find(&fragment.font)?;
        let [red, green, blue] = color(&fragment.style.color)?
            .map(|channel| ((f64::from(channel) / 255.0 * 1000.0).round() / 1000.0) as f32);
        let compact = font
            .selection
            .bytes
            .as_ref()
            .is_some_and(|bytes| bytes.starts_with(b"OTTO"));
        // Core and TrueType text uses hundredth-point PDF precision. CFF keeps
        // the precision of its independently positioned glyphs.
        let font_size = if compact {
            fragment.style.measurement.size_points as f32
        } else {
            rounded(fragment.style.measurement.size_points)
        };
        if fragment.style.alpha < 255 {
            let state = opacity(fragment.style.alpha);
            content.save_state().set_parameters(Name(state.as_bytes()));
        }
        content
            .set_fill_rgb(red, green, blue)
            .begin_text()
            .set_font(Name(font.resource.as_bytes()), font_size);
        let synthetic_bold = fragment.synthetic_bold();
        if let Some(width) = synthetic_bold {
            content
                .set_stroke_rgb(red, green, blue)
                .set_line_width(width as f32)
                .set_text_rendering_mode(pdf_writer::types::TextRenderingMode::FillStroke);
        }
        let baseline = if compact {
            (page_height - fragment.baseline) as f32
        } else {
            rounded(page_height - fragment.baseline)
        };
        if let Some(bytes) = &font.selection.bytes {
            let face = ttf_parser::Face::parse(bytes, 0)
                .map_err(|_| RenderError::Invalid("invalid PDF font".into()))?;
            if face.tables().cff.is_some() {
                for placement in glyphs::placements(
                    &face,
                    &fragment.text,
                    fragment.style.measurement.size_points,
                    1.0,
                    fragment.spacing,
                )? {
                    let code = font.code(placement.character)?;
                    content
                        .set_text_matrix([
                            1.0,
                            0.0,
                            0.0,
                            1.0,
                            (fragment.x + placement.offset) as f32,
                            baseline,
                        ])
                        .show(Str(&code.to_be_bytes()));
                }
            } else {
                // A reader advances by the font's widths alone, so the kerning
                // that the layout applied is restored with positioning offsets.
                content.set_text_matrix([1.0, 0.0, 0.0, 1.0, rounded(fragment.x), baseline]);
                let units = f64::from(face.units_per_em());
                let mut positioned = content.show_positioned();
                let mut items = positioned.items();
                let mut encoded = Vec::new();
                let mut position = 0.0;
                for placement in glyphs::placements(
                    &face,
                    &fragment.text,
                    fragment.style.measurement.size_points,
                    1.0,
                    fragment.spacing,
                )? {
                    let shift = placement.offset - position;
                    if shift.abs() > 0.001 {
                        if !encoded.is_empty() {
                            items.show(Str(&encoded));
                            encoded.clear();
                        }
                        items.adjust((-shift * 1000.0 / f64::from(font_size)) as f32);
                    }
                    encoded.extend(font.code(placement.character)?.to_be_bytes());
                    let width = (f64::from(face.glyph_hor_advance(placement.glyph).unwrap_or(0))
                        * 1000.0
                        / units)
                        .round();
                    position = placement.offset + width * f64::from(font_size) / 1000.0;
                }
                if !encoded.is_empty() {
                    items.show(Str(&encoded));
                }
            }
        } else {
            content.set_text_matrix([1.0, 0.0, 0.0, 1.0, rounded(fragment.x), baseline]);
            let added = f64::from(fragment.spacing.added) / 1000.0;
            if added != 0.0 {
                content.set_char_spacing(added as f32);
            }
            content.show(Str(&font.core_text(&fragment.text)?));
            if added != 0.0 {
                content.set_char_spacing(0.0);
            }
        }
        if synthetic_bold.is_some() {
            content.set_text_rendering_mode(pdf_writer::types::TextRenderingMode::Fill);
        }
        content.end_text();
        if fragment.style.alpha < 255 {
            content.restore_state();
        }
    }
    if preserve_actual_text {
        content.end_marked_content();
    }
    Ok(())
}
fn paint_formula(
    content: &mut Content,
    fragment: &TextFragment,
    formula: &crate::layout::Formula,
    page_height: f64,
    fonts: &fonts::Fonts,
) -> Result<(), RenderError> {
    let font = fonts.find(&formula.font)?;
    let text_font = formula
        .text_font
        .as_ref()
        .map(|text_font| fonts.find(text_font))
        .transpose()?;
    let [red, green, blue] = color(&fragment.style.color)?
        .map(|channel| ((f64::from(channel) / 255.0 * 1000.0).round() / 1000.0) as f32);
    content.set_fill_rgb(red, green, blue);
    if !formula.glyphs.is_empty() {
        content.begin_text();
        for glyph in &formula.glyphs {
            let font = match text_font {
                Some(text_font) if glyph.in_text_font => text_font,
                _ => font,
            };
            content
                .set_font(Name(font.resource.as_bytes()), glyph.size as f32)
                .set_text_matrix([
                    1.0,
                    0.0,
                    0.0,
                    1.0,
                    (fragment.x + glyph.x) as f32,
                    (page_height - fragment.baseline + glyph.rise) as f32,
                ])
                .show(Str(&font.glyph_code(glyph.glyph)?.to_be_bytes()));
        }
        content.end_text();
    }
    for rule in &formula.rules {
        content
            .rect(
                (fragment.x + rule.x) as f32,
                (page_height - fragment.baseline + rule.rise) as f32,
                rule.width as f32,
                rule.height as f32,
            )
            .fill_nonzero();
    }
    Ok(())
}
#[derive(Default)]
struct Objects {
    next: i32,
}
impl Objects {
    fn allocate(&mut self) -> Ref {
        self.next += 1;
        Ref::new(self.next)
    }
}
fn compress(bytes: &[u8]) -> Result<Vec<u8>, RenderError> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(bytes)?;
    Ok(encoder.finish()?)
}

fn rounded(value: f64) -> f32 {
    format!("{value:.2}")
        .parse()
        .expect("finite PDF coordinate")
}

fn paint_rectangle(
    content: &mut Content,
    rectangle: &HighlightRectangle,
    page_height: f64,
) -> Result<(), RenderError> {
    let [red, green, blue] = color(&rectangle.color)?
        .map(|channel| ((f64::from(channel) / 255.0 * 1000.0).round() / 1000.0) as f32);
    content
        .set_fill_rgb(red, green, blue)
        .rect(
            rounded(rectangle.x),
            rounded(page_height - rectangle.top),
            rounded(rectangle.width),
            -rounded(rectangle.height),
        )
        .fill_nonzero();
    Ok(())
}
fn paint_rule(content: &mut Content, rule: &Rule, page_height: f64) -> Result<(), RenderError> {
    let [red, green, blue] = color(&rule.color)?
        .map(|channel| ((f64::from(channel) / 255.0 * 1000.0).round() / 1000.0) as f32);
    content
        .set_stroke_rgb(red, green, blue)
        .set_line_width(rounded(rule.width))
        .move_to(rounded(rule.start[0]), rounded(page_height - rule.start[1]))
        .line_to(rounded(rule.end[0]), rounded(page_height - rule.end[1]))
        .stroke();
    Ok(())
}
fn paint_marker(
    content: &mut Content,
    marker: &ListMarker,
    marking: &mut Marking,
    page_height: f64,
    fonts: &fonts::Fonts,
    opacity: &mut dyn FnMut(u8) -> String,
) -> Result<(), RenderError> {
    let [red, green, blue] = color(&marker.color)?
        .map(|channel| ((f64::from(channel) / 255.0 * 1000.0).round() / 1000.0) as f32);
    content.set_fill_rgb(red, green, blue);
    match marker.kind {
        ListMarkerKind::Ordered => {
            if let Some(line) = &marker.text {
                paint_line(
                    content,
                    (usize::MAX, line),
                    marking,
                    page_height,
                    fonts,
                    " ",
                    opacity,
                )?;
            }
        }
        ListMarkerKind::Bullet if marker.glyph_bullet() => {
            if let Some(line) = &marker.text {
                paint_line(
                    content,
                    (usize::MAX, line),
                    marking,
                    page_height,
                    fonts,
                    " ",
                    opacity,
                )?;
            }
        }
        ListMarkerKind::Bullet => {
            let ([center_x, center_y], radius) = marker.bullet_disc();
            circle(content, center_x, page_height - center_y, radius);
        }
        ListMarkerKind::Task => {
            let spoken = if marker.checked { "☒" } else { "☐" };
            content
                .begin_marked_content_with_properties(Name(b"Span"))
                .properties()
                .actual_text(TextStr(spoken));
            for contour in marker.task_contours() {
                let [x, y] = contour[0];
                content.move_to(rounded(x), rounded(page_height - y));
                for [x, y] in &contour[1..] {
                    content.line_to(rounded(*x), rounded(page_height - y));
                }
                content.close_path();
            }
            content.fill_even_odd();
            content.end_marked_content();
        }
    }
    Ok(())
}
fn circle(content: &mut Content, horizontal: f64, vertical: f64, radius: f64) {
    // Six cubic segments retain the established circular marker contour.
    let step = std::f64::consts::TAU / 6.0;
    let tangent_scale = step / 3.0;
    let precise = |value: f64| {
        format!("{value:.5}")
            .parse::<f32>()
            .expect("finite marker coordinate")
    };
    content.move_to(rounded(horizontal + radius), rounded(vertical));
    for segment in 0..6 {
        let start = segment as f64 * step;
        let end = (segment + 1) as f64 * step;
        content.cubic_to(
            precise(horizontal + radius * (start.cos() - start.sin() * tangent_scale)),
            precise(vertical + radius * (start.sin() + start.cos() * tangent_scale)),
            precise(horizontal + radius * (end.cos() + end.sin() * tangent_scale)),
            precise(vertical + radius * (end.sin() - end.cos() * tangent_scale)),
            precise(horizontal + radius * end.cos()),
            precise(vertical + radius * end.sin()),
        );
    }
    content.fill_nonzero();
}
