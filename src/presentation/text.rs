//! Shared text semantics for editable and native presentation boxes.
use super::Theme;
use crate::{
    drawings::paragraphs::{self, DrawingParagraph},
    layout::{LayoutError, LayoutStyleResolver, SLIDE_LINE_HEIGHT, TextStyle},
    model::{Content, Document, Element, ElementKind, Properties},
    properties::text,
};
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextDefaults {
    /// Leave theme defaults implicit in editable DrawingML.
    Inherited,
    /// Supply concrete theme fonts, sizes and colors for native measurement.
    Resolved,
}
pub(crate) fn resolve(
    document: &Document,
    content: &[Content],
    attributes: &Properties,
    theme: &Theme,
    defaults: TextDefaults,
) -> Result<Vec<DrawingParagraph>, LayoutError> {
    validate_content(content).map_err(LayoutError::Unsupported)?;
    let styles = LayoutStyleResolver::for_drawing_text(document);
    let native = defaults == TextDefaults::Resolved;
    let mut base = TextStyle::default();
    base.measurement.font = if native {
        theme.body.clone()
    } else {
        String::new()
    };
    let implicit = if native { 18.0 } else { 0.0 };
    base.measurement.size_points = theme.size.unwrap_or(implicit);
    base.implicit_size = native && theme.size.is_none();
    base.word_line_height = Some(SLIDE_LINE_HEIGHT);
    base.color = if native {
        theme.colors[0].clone()
    } else {
        String::new()
    };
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
    let heading = (text(attributes, "font").is_empty()
        && (native || text(attributes, "style").is_empty()))
    .then_some(if native {
        theme.heading.as_str()
    } else {
        "+mj-lt"
    });
    let frame_run: Properties = [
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
    ]
    .into_iter()
    .filter_map(|name| Some((name.to_owned(), attributes.get(name)?.clone())))
    .collect();
    let mut paragraphs = paragraphs::resolve(
        content,
        &base,
        &paragraphs::paragraph_defaults(attributes),
        &frame_run,
        heading,
        &styles,
    );
    for paragraph in &mut paragraphs {
        paragraph.style.mark_font = native.then(|| theme.body.clone());
        for run in &mut paragraph.runs {
            if run.link.is_some() || run.internal_target.is_some() {
                run.style.color = theme.colors[10].clone();
            }
        }
    }
    Ok(paragraphs)
}
pub(super) fn validate_content(content: &[Content]) -> Result<(), String> {
    for child in content {
        if let Content::Element(element) = child {
            if !matches!(
                element.kind,
                ElementKind::Paragraph
                    | ElementKind::Math
                    | ElementKind::Checkbox
                    | ElementKind::Field
                    | ElementKind::Comment
                    | ElementKind::Heading
                    | ElementKind::Span
                    | ElementKind::Strong
                    | ElementKind::Emphasis
                    | ElementKind::Underline
                    | ElementKind::Strike
                    | ElementKind::Highlight
                    | ElementKind::SmallCaps
                    | ElementKind::Subscript
                    | ElementKind::Superscript
                    | ElementKind::Code
                    | ElementKind::Raw
                    | ElementKind::DefinitionList
                    | ElementKind::Term
                    | ElementKind::Definition
                    | ElementKind::Divider
                    | ElementKind::Link
                    | ElementKind::LineBreak
                    | ElementKind::PageNumber
                    | ElementKind::Tab
                    | ElementKind::List
                    | ElementKind::OrderedList
                    | ElementKind::ListItem
                    | ElementKind::Blockquote
            ) {
                return Err(format!(
                    "presentation text boxes do not yet support {}",
                    element.kind.as_text()
                ));
            }
            validate_content(&element.children)?;
        }
    }
    Ok(())
}
