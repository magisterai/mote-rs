//! Header/footer text uses full-width story bands independently of body columns.
use super::{
    DocumentTextPlan, LayoutError, LayoutStyleResolver, PlacedTextLine, TextLine,
    spacing::collapsed_spacing, tolerances::FIT_TOLERANCE,
};
use crate::{
    measurement::TextMeasurer,
    model::{Content, Document, Element, ElementKind, HeaderFooter, Section, Unit, Value},
};
struct StoryLine {
    line: TextLine,
    leading: f64,
    trailing: f64,
}
impl StoryLine {
    fn height(&self) -> f64 {
        self.line.height + self.leading + self.trailing
    }
}

pub(super) fn place(
    plan: &mut DocumentTextPlan,
    sections: &[Section],
    document: &Document,
    measurer: &mut TextMeasurer<'_>,
    reference_pages: &std::collections::BTreeMap<String, usize>,
    layered: &[bool],
) -> Result<(), LayoutError> {
    let mut styles = LayoutStyleResolver::new(document);
    styles.reference_pages = reference_pages.clone();
    styles.measure_font_line_heights(measurer);
    let total = plan.pages.len().max(1);
    for (index, page) in plan.pages.iter_mut().enumerate() {
        if page.is_left_empty {
            continue;
        }
        let geometry = page.geometry.unwrap_or(plan.geometry);
        let body = page.operations.len();
        let section = &sections[page.section_index];
        for (header, story) in [(true, &section.header), (false, &section.footer)] {
            let place = (geometry, page.page_number, total);
            let (lines, is_whole) = placed(story, header, place, &styles, measurer)?;
            if !is_whole {
                let name = if header { "header" } else { "footer" };
                plan.warnings.push(format!(
                    "{name} content exceeds its reserved area; trailing lines are omitted"
                ));
            }
            for mut line in lines {
                for fragment in &mut line.line.fragments {
                    fragment.anchors.clear();
                }
                page.push_line(line);
            }
        }
        // Word paints the header and the footer first, so that a drawing of the
        // page covers them, even one that lies behind the text.
        if layered.get(index) == Some(&true) {
            page.operations.rotate_left(body);
        }
    }
    Ok(())
}

/// The lines of a header or a footer at their places on a page, whose number and
/// the number of all pages are given, and whether they are all of its lines.
fn placed(
    story: &HeaderFooter,
    is_header: bool,
    (geometry, page_number, total): (super::PageGeometry, usize, usize),
    styles: &LayoutStyleResolver<'_>,
    measurer: &mut TextMeasurer<'_>,
) -> Result<(Vec<PlacedTextLine>, bool), LayoutError> {
    let style_name = if is_header { "Header" } else { "Footer" };
    let mut lines = measure(
        &story.content,
        style_name,
        geometry,
        page_number,
        total,
        styles,
        measurer,
    )?;
    let available = if is_header {
        geometry.margin_top - geometry.header_space
    } else {
        geometry.margin_bottom - geometry.footer_space
    };
    let count = fitting_line_count(&lines, available);
    let is_whole = count == lines.len();
    lines.truncate(count);
    let height: f64 = lines.iter().map(StoryLine::height).sum();
    let mut top = if is_header {
        geometry.header_space
    } else {
        geometry.height - geometry.footer_space - height
    };
    let place = |mut line: StoryLine| {
        let height = line.height();
        line.line
            .translate(geometry.margin_left, top + line.leading);
        let placed = PlacedTextLine {
            top: top + line.leading,
            line: line.line,
        };
        top += height;
        placed
    };
    Ok((lines.into_iter().map(place).collect(), is_whole))
}

/// Where the lines of a header or a footer stand on a page.
pub(crate) fn baselines(
    story: &HeaderFooter,
    is_header: bool,
    place: (super::PageGeometry, usize, usize),
    document: &Document,
    measurer: &mut TextMeasurer<'_>,
) -> Result<Vec<f64>, LayoutError> {
    let mut styles = LayoutStyleResolver::new(document);
    styles.measure_font_line_heights(measurer);
    let (lines, _) = placed(story, is_header, place, &styles, measurer)?;
    Ok(lines.iter().map(|line| line.line.baseline).collect())
}

/// Word begins the body below a header taller than its margin and ends it above
/// such a footer, as its export of the headers-and-footers probe shows. The
/// function raises the height of each story of each section to the height of
/// its lines on the first page of the section, so that the page geometry
/// reserves the story.
pub(super) fn reserve_heights(
    sections: &mut [Section],
    total: usize,
    styles: &LayoutStyleResolver<'_>,
    measurer: &mut TextMeasurer<'_>,
) -> Result<(), LayoutError> {
    for section in sections {
        let geometry = super::PageGeometry::from_section(section)?;
        let start = crate::properties::number(&section.page_numbering, "start")
            .unwrap_or(1.0)
            .max(1.0) as usize;
        for (story, style_name) in [
            (&mut section.header, "Header"),
            (&mut section.footer, "Footer"),
        ] {
            let measured: f64 = measure(
                &story.content,
                style_name,
                geometry,
                start,
                total,
                styles,
                measurer,
            )?
            .iter()
            .map(StoryLine::height)
            .sum();
            let declared = story
                .properties
                .get("height")
                .and_then(super::style_values::points)
                .unwrap_or(0.0);
            if measured > declared {
                // The page geometry holds whole twips, so the height rises to
                // the next whole twip lest the last line lose its room.
                story.properties.insert(
                    "height".into(),
                    Value::Length {
                        value: (measured * 20.0).ceil() / 20.0,
                        unit: Unit::Point,
                    },
                );
            }
        }
    }
    Ok(())
}

fn fitting_line_count(lines: &[StoryLine], available: f64) -> usize {
    let mut height = 0.0;
    lines
        .iter()
        .take_while(|line| {
            height += line.height();
            height <= available + FIT_TOLERANCE
        })
        .count()
}

pub(super) fn footer_heights(
    section: &Section,
    geometry: super::PageGeometry,
    total: usize,
    styles: &LayoutStyleResolver<'_>,
    measurer: &mut TextMeasurer<'_>,
) -> Result<Vec<f64>, LayoutError> {
    let declared = section
        .footer
        .properties
        .get("height")
        .and_then(super::style_values::points)
        .unwrap_or(0.0);
    let start = crate::properties::number(&section.page_numbering, "start")
        .unwrap_or(1.0)
        .max(1.0) as usize;
    (0..total.max(1))
        .map(|index| {
            let lines = measure(
                &section.footer.content,
                "Footer",
                geometry,
                start + index,
                total.max(1),
                styles,
                measurer,
            )?;
            let count = fitting_line_count(&lines, geometry.margin_bottom - geometry.footer_space);
            Ok(declared.max(lines[..count].iter().map(StoryLine::height).sum()))
        })
        .collect()
}

fn measure(
    content: &[Content],
    style_name: &str,
    geometry: super::PageGeometry,
    page_number: usize,
    total: usize,
    styles: &LayoutStyleResolver<'_>,
    measurer: &mut TextMeasurer<'_>,
) -> Result<Vec<StoryLine>, LayoutError> {
    let mut content = content.to_vec();
    super::fields::resolve(&mut content, page_number, total, None, &Default::default());
    let mut lines: Vec<StoryLine> = Vec::new();
    for child in &content {
        let mut paragraph = match child {
            Content::Element(element) if element.kind == ElementKind::Paragraph => element.clone(),
            _ => Element {
                source_name: None,
                source_location: None,
                kind: ElementKind::Paragraph,
                attributes: Default::default(),
                children: vec![child.clone()],
            },
        };
        if crate::properties::text(&paragraph.attributes, "style").is_empty() {
            paragraph
                .attributes
                .insert("style".into(), Value::String(style_name.into()));
        }
        let mut style = styles.paragraph(&paragraph);
        style.indent_left = 0.0;
        style.indent_right = 0.0;
        style.first_line = 0.0;
        let runs = super::resolve_inline(&paragraph.children, &style.text, styles);
        let before = style.spacing_before;
        let after = style.spacing_after;
        let borders = styles.borders(&paragraph);
        let paragraph = super::paragraphs::plan_resolved_paragraph(
            style,
            borders,
            &runs,
            geometry.content_width(),
            measurer,
            false,
        )?;
        let count = paragraph.lines.len();
        for (index, line) in paragraph.lines.into_iter().enumerate() {
            let leading = if index == 0 { before } else { 0.0 };
            let trailing = if index + 1 == count { after } else { 0.0 };
            // The space after the paragraph above already lies below its last
            // line, so the line takes only the excess of the collapsed space.
            let leading = if let Some(previous) = lines.last() {
                collapsed_spacing(previous.trailing, leading) - previous.trailing
            } else {
                leading
            };
            lines.push(StoryLine {
                line,
                leading,
                trailing,
            });
        }
    }
    Ok(lines)
}
