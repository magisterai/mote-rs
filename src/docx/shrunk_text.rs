//! The text of the shapes that shrinks to its frame. Word draws it in the size that it states,
//! which is therefore the one that the layout finds.
use super::Error;
use crate::{
    drawings::{LINE_SPACING_REDUCTION, SCALE},
    formatting::StyleResolver,
    layout::{
        LayoutStyleResolver, LineSpacing,
        drawing_text::Shrinking,
        drawings::text::{ShapeText, prepare},
        overflow::text_fit,
    },
    measurement::TextMeasurer,
    model::{Content, Document, Element, ElementKind, Properties, Section, Unit, Value},
    properties::text,
};
use std::borrow::Cow;

/// Returns the document with the sizes of such text. The pages without a body have a writer of
/// their own.
pub(super) fn stated<'document>(
    document: &'document Document,
    measurer: &mut TextMeasurer<'_>,
) -> Result<Cow<'document, Document>, Error> {
    let stories = document.sections.iter().flat_map(Section::stories);
    let mut contents = stories
        .map(|story| &story.content)
        .chain(document.sections.iter().map(|section| &section.content))
        .chain([&document.content]);
    if !contents.any(|content| has_shrinking_text(content)) {
        return Ok(Cow::Borrowed(document));
    }
    let mut output = document.clone();
    let mut styles = LayoutStyleResolver::new(document);
    styles.measure_font_line_heights(measurer);
    let mut writer = Writer {
        styles,
        measurer,
        has_changed: false,
    };
    if document.sections.is_empty() && document.body() {
        writer.content(&mut output.content)?;
    }
    for section in &mut output.sections {
        if section.body.unwrap_or(document.body()) {
            writer.content(&mut section.content)?;
            for content in section.story_contents_mut() {
                writer.content(content)?;
            }
        }
    }
    Ok(if writer.has_changed {
        Cow::Owned(output)
    } else {
        Cow::Borrowed(document)
    })
}

fn has_shrinking_text(content: &[Content]) -> bool {
    content.iter().any(|node| {
        matches!(node, Content::Element(element)
            if shrinks(element) || has_shrinking_text(&element.children))
    })
}

fn shrinks(element: &Element) -> bool {
    element.kind == ElementKind::Shape && text_fit(element) == "shrink"
}

struct Writer<'scope, 'document, 'fonts> {
    styles: LayoutStyleResolver<'document>,
    measurer: &'scope mut TextMeasurer<'fonts>,
    has_changed: bool,
}

impl Writer<'_, '_, '_> {
    fn content(&mut self, content: &mut [Content]) -> Result<(), Error> {
        for node in content {
            let Content::Element(element) = node else {
                continue;
            };
            if shrinks(element) {
                self.shape(element)?;
            } else {
                self.content(&mut element.children)?;
            }
        }
        Ok(())
    }

    fn shape(&mut self, element: &mut Element) -> Result<(), Error> {
        let shrinking = prepare(element, &self.styles, self.measurer)
            .map_err(|error| Error::InvalidValue(error.to_string()))?
            .shrinking;
        if shrinking == Shrinking::NONE {
            return Ok(());
        }
        self.has_changed = true;
        let shrunk = Shrunk {
            document: self.styles.document,
            text: ShapeText::of(element, self.styles.document),
            shrinking,
        };
        let is_block = |node: &Content| matches!(node, Content::Element(node) if node.is_block());
        if !element.children.iter().any(is_block) {
            let children = std::mem::take(&mut element.children);
            element.children = vec![made(ElementKind::Paragraph, children)];
        }
        let plain = shrunk.plain_size(&made(ElementKind::Paragraph, Vec::new()));
        for child in &mut element.children {
            shrunk.block(child, plain);
        }
        let fields = element.attributes.entry("text".into());
        if let Value::Object(fields) = fields.or_insert_with(|| Value::Object(Properties::new())) {
            fields.remove(SCALE);
            fields.remove(LINE_SPACING_REDUCTION);
            fields.insert("size".into(), points(plain));
        }
        Ok(())
    }
}

struct Shrunk<'document> {
    document: &'document Document,
    text: ShapeText<'document>,
    shrinking: Shrinking,
}

impl Shrunk<'_> {
    /// The size of plain text in a block once it has shrunk.
    fn plain_size(&self, block: &Content) -> f64 {
        self.plain(block).map_or(0.0, |(size, _)| size)
    }

    fn plain(&self, block: &Content) -> Option<(f64, LineSpacing)> {
        let Content::Element(block) = block else {
            return None;
        };
        let mut block = block.clone();
        block.children = vec![Content::Text("x".into())];
        // An item has the text of a paragraph.
        if block.kind == ElementKind::ListItem {
            block.kind = ElementKind::Paragraph;
        }
        let paragraphs = self.text.paragraphs(&[Content::Element(block)]);
        let paragraph = paragraphs.first()?;
        let size = paragraph.runs.first()?.style.measurement.size_points;
        Some((
            self.shrinking.size(size),
            self.shrinking.line_spacing(paragraph.style.line_spacing),
        ))
    }

    /// Gives a block the sizes that differ from the plain one of its shape.
    fn block(&self, node: &mut Content, plain: f64) {
        let look = self.plain(node);
        let Content::Element(block) = node else {
            return;
        };
        let mut inline = Vec::new();
        let mut children = Vec::new();
        for mut child in std::mem::take(&mut block.children) {
            if matches!(&child, Content::Element(child) if child.is_block()) {
                self.finish(&mut inline, &mut children, look, plain);
                self.block(&mut child, plain);
                children.push(child);
            } else {
                self.inline(&mut child);
                inline.push(child);
            }
        }
        let has_text = !inline.is_empty();
        self.finish(&mut inline, &mut children, look, plain);
        block.children = children;
        if has_text
            && self.shrinking.reduction > 0.0
            && let Some((_, LineSpacing::Multiple(multiple))) = look
        {
            let line = Properties::from([
                ("rule".into(), Value::String("multiple".into())),
                ("value".into(), Value::Number(multiple)),
            ]);
            block.attributes.remove("line_spacing");
            let spacing = block.attributes.entry("spacing".into());
            let spacing = spacing.or_insert_with(|| Value::Object(Properties::new()));
            if let Value::Object(spacing) = spacing {
                spacing.insert("line".into(), Value::Object(line));
            }
        }
    }

    /// Puts the text before another block into a span if its size is not the plain one.
    fn finish(
        &self,
        inline: &mut Vec<Content>,
        children: &mut Vec<Content>,
        look: Option<(f64, LineSpacing)>,
        plain: f64,
    ) {
        let text = std::mem::take(inline);
        match look {
            Some((size, _)) if size != plain && !text.is_empty() => {
                let mut span = made(ElementKind::Span, text);
                if let Content::Element(span) = &mut span {
                    span.attributes.insert("size".into(), points(size));
                }
                children.push(span);
            }
            _ => children.extend(text),
        }
    }

    /// Shrinks the sizes that a part of a text states, or that its style does.
    fn inline(&self, node: &mut Content) {
        let Content::Element(element) = node else {
            return;
        };
        let style = text(&element.attributes, "style");
        let of_style = || {
            let style = StyleResolver::new(self.document).resolve_style(&style);
            style.run.get("size").cloned()
        };
        let stated = element.attributes.get("size").cloned().or_else(of_style);
        if let Some(size) = crate::drawings::length_in_drawing_units(stated.as_ref()) {
            let size = size as f64 / 12700.0;
            let size = points(self.shrinking.size(size));
            element.attributes.insert("size".into(), size);
        }
        element
            .children
            .iter_mut()
            .for_each(|child| self.inline(child));
    }
}

fn points(value: f64) -> Value {
    Value::Length {
        value,
        unit: Unit::Point,
    }
}

fn made(kind: ElementKind, children: Vec<Content>) -> Content {
    Content::Element(
        Element {
            source_name: None,
            source_location: None,
            kind,
            attributes: Properties::new(),
            children,
        }
        .into(),
    )
}
