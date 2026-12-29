//! Resolves shape-specific text bounds before shared drawing-text fitting.
use super::geometry;
use crate::{
    drawings::paragraphs::{self, DrawingParagraph},
    layout::{LayoutError, LayoutStyleResolver, TextStyle, drawing_text::FittedText},
    measurement::TextMeasurer,
    model::{Content, Document, Element, ElementKind, Properties},
    properties::text,
};
/// What the text of a shape in a document has where it states nothing.
pub(crate) struct ShapeText<'document> {
    styles: LayoutStyleResolver<'document>,
    attributes: Properties,
    base: TextStyle,
    defaults: Properties,
}
impl<'document> ShapeText<'document> {
    pub fn of(element: &Element, document: &'document Document) -> Self {
        let styles = LayoutStyleResolver::for_shape_of_document(document);
        let attributes = crate::drawings::text_attributes(&element.attributes);
        let mut base = TextStyle::default();
        base.measurement.font = "Aptos".into();
        base.measurement.size_points = 18.0;
        base.color = "000000".into();
        base = styles.inline(
            &Element {
                source_name: None,
                source_location: None,
                kind: ElementKind::Span,
                attributes: attributes.clone(),
                children: Vec::new(),
            },
            &base,
        );
        // Word writes the shape's text formatting on every run of the text box, so it
        // overrides the paragraph style rather than being overridden by it.
        let mut defaults = paragraphs::paragraph_defaults(&attributes);
        for name in [
            "font",
            "size",
            "color",
            "highlight",
            "bold",
            "italic",
            "underline",
            "small_caps",
            "strike",
            "double_strike",
            "capitalization",
            "letter_spacing",
            "opacity",
            "shadow",
        ] {
            if let Some(value) = attributes.get(name) {
                defaults.entry(name.into()).or_insert_with(|| value.clone());
            }
        }
        Self {
            styles,
            attributes,
            base,
            defaults,
        }
    }

    pub fn paragraphs(&self, content: &[Content]) -> Vec<DrawingParagraph> {
        let states_font = ["font", "style"]
            .iter()
            .any(|name| !text(&self.attributes, name).is_empty());
        paragraphs::resolve(
            content,
            &self.base,
            &self.defaults,
            &Properties::new(),
            (!states_font).then_some("Aptos"),
            &self.styles,
        )
    }
}

pub(crate) fn prepare(
    element: &Element,
    flow_styles: &LayoutStyleResolver<'_>,
    measurer: &mut TextMeasurer<'_>,
) -> Result<FittedText, LayoutError> {
    let shape_text = ShapeText::of(element, flow_styles.document);
    let mut paragraphs = shape_text.paragraphs(&element.children);
    // Word lays out the text of a shape as it lays out body text.
    for paragraph in &mut paragraphs {
        paragraph.style.word_exact_baseline = true;
        flow_styles.apply_word_line_metrics(&mut paragraph.style.text);
        paragraph.style.line_height = paragraph.style.line_spacing.height(&paragraph.style.text);
        for run in &mut paragraph.runs {
            flow_styles.apply_word_line_metrics(&mut run.style);
        }
    }
    let mut bounds = geometry::text_rectangle(&element.attributes);
    // Word keeps the text clear of the inner half of the shape's outline.
    let inset = crate::properties::object(&element.attributes, "border")
        .and_then(geometry::stroke)
        .map_or(0.0, |stroke| stroke.width / 2.0);
    bounds = [
        bounds[0] + inset,
        bounds[1] + inset,
        (bounds[2] - 2.0 * inset).max(0.0),
        (bounds[3] - 2.0 * inset).max(0.0),
    ];
    crate::layout::drawing_text::fit(&paragraphs, bounds, &shape_text.attributes, measurer)
}
