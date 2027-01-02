//! Resolves drawing paragraph, inline, and list semantics before measurement.
use crate::{
    layout::{
        ItemPlace, LayoutStyleResolver, LineSpacing, Meaning, ParagraphStyle, Role, TextRun,
        TextStyle, lists::ListGeometry,
    },
    measurement::FontVariant,
    model::{Content, Element, ElementKind, Properties, Unit, Value},
    numbering::NumberSigns,
    properties::{self, object, text},
    shared::Shared,
};

#[derive(Clone)]
pub(crate) struct DrawingParagraph {
    pub role: Role,
    pub style: ParagraphStyle,
    pub runs: Vec<TextRun>,
    pub task: Option<bool>,
    pub marker: Option<DrawingListMarker>,
}
impl DrawingParagraph {
    /// What the paragraph is, if the one above it stands at a place in the lists.
    pub fn meaning(&self, above: Option<ItemPlace>) -> Meaning {
        let item = self.marker.as_ref().map(|marker| ItemPlace {
            depth: marker.level,
            is_ordered: marker.ordered,
            begins_list: above.is_none_or(|above| {
                above.depth < marker.level
                    || above.depth == marker.level && above.is_ordered != marker.ordered
            }),
            begins_item: true,
        });
        Meaning {
            role: self.role.clone(),
            item,
        }
    }
}
#[derive(Clone)]
pub(crate) struct DrawingListMarker {
    pub level: usize,
    pub ordered: bool,
    pub number: u64,
    pub format: String,
    pub signs: NumberSigns,
    pub text: String,
    /// Its look in Word. PowerPoint gives it that of the first word.
    pub style: Shared<TextStyle>,
}
pub(crate) fn paragraph_defaults(attributes: &Properties) -> Properties {
    let mut result = object(attributes, "paragraph").cloned().unwrap_or_default();
    for name in [
        "alignment",
        "spacing",
        "spacing_before",
        "spacing_after",
        "line_spacing",
        "indent",
        "tabs",
        "list",
    ] {
        if let Some(value) = attributes.get(name) {
            result.entry(name.into()).or_insert_with(|| value.clone());
        }
    }
    result
}
fn inherited(defaults: &Properties, attributes: &Properties) -> Properties {
    let mut result = defaults.clone();
    result.extend(attributes.clone());
    result
}
fn resolve_runs(
    content: &[Content],
    base: &Shared<TextStyle>,
    styles: &LayoutStyleResolver<'_>,
) -> Vec<TextRun> {
    let mut output = Vec::new();
    for child in content {
        let element = match child {
            Content::Text(text) => {
                output.push(TextRun::new(text, base.clone()));
                continue;
            }
            Content::Element(element) => element,
        };
        let mut style = base.clone();
        match element.kind {
            ElementKind::Math => {
                let (bold, _) = crate::layout::styles::emphasis(style.measurement.variant);
                style.measurement.variant = FontVariant::from_emphasis(bold, true);
                let mut run = TextRun::new(text(&element.attributes, "source"), style);
                run.math = Some(element.clone());
                output.push(run);
                continue;
            }
            ElementKind::Strong
            | ElementKind::Emphasis
            | ElementKind::Span
            | ElementKind::Underline
            | ElementKind::Strike
            | ElementKind::Highlight
            | ElementKind::SmallCaps
            | ElementKind::Subscript
            | ElementKind::Superscript => style = styles.inline(element, &style),
            ElementKind::Code if styles.shape_of_document => style = styles.inline(element, &style),
            ElementKind::Code => {
                let font = if styles.document.fonts.contains_key("mono") {
                    "mono"
                } else {
                    "Courier New"
                };
                styles.apply_font(&mut style, font);
                if style.implicit_size || style.measurement.size_points <= 0.0 {
                    style.measurement.size_points = 14.0;
                    style.implicit_size = false;
                }
                style.code = true;
                let mut attributes = element.attributes.clone();
                if !attributes.contains_key("style") && styles.document.styles.contains_key("Code")
                {
                    attributes.insert("style".into(), Value::String("Code".into()));
                }
                style = styles.inline(
                    &Element {
                        source_name: None,
                        source_location: None,
                        kind: ElementKind::Span,
                        attributes,
                        children: Vec::new(),
                    },
                    &style,
                );
            }
            ElementKind::PageNumber => {
                output.push(crate::layout::fields::run(element, style));
                continue;
            }
            ElementKind::Tab | ElementKind::LineBreak => {
                let is_tab = element.kind == ElementKind::Tab;
                let mut run = TextRun::new(if is_tab { "\t" } else { "\n" }, style);
                run.synthetic_tab = is_tab;
                output.push(run);
                continue;
            }
            ElementKind::Link => style = styles.link(&style),
            _ => {}
        }
        let mut children = resolve_runs(&element.children, &style, styles);
        if element.kind == ElementKind::Code
            && properties::boolean(&element.attributes, "preserve_space")
        {
            for run in &mut children {
                run.preserve_space = true;
            }
        }
        if element.kind == ElementKind::Link {
            for run in &mut children {
                let url = text(&element.attributes, "url");
                match url
                    .strip_prefix('#')
                    .filter(|name| crate::contents::is_label(name))
                {
                    Some(label) => run.internal_target = Some(label.into()),
                    None => run.link = Some(url),
                }
                run.tooltip = crate::model::link_tooltip(&element.attributes);
            }
        }
        output.extend(children);
    }
    output
}
fn paragraph(
    content: &[Content],
    base: &Shared<TextStyle>,
    attributes: &Properties,
    implicit: &str,
    styles: &LayoutStyleResolver<'_>,
) -> DrawingParagraph {
    let mut style = styles.drawing_paragraph(base, attributes, implicit);
    let runs = resolve_runs(content, &style.text, styles);
    styles.hold_empty_span(&mut style, content);
    // The smallest text bears on the lines of a slide. Word measures each line by what it holds.
    let smallest = runs
        .iter()
        .filter(|run| !run.text.is_empty() && run.style.measurement.size_points > 0.0)
        .min_by(|first, second| {
            first
                .style
                .measurement
                .size_points
                .total_cmp(&second.style.measurement.size_points)
        });
    if let Some(run) = smallest
        && !styles.shape_of_document
        && run.style.measurement.size_points < style.text.measurement.size_points
    {
        style.text = run.style.clone();
        style.line_height = style.line_spacing.height(&style.text);
    }
    DrawingParagraph {
        role: Role::Paragraph,
        style,
        runs,
        task: None,
        marker: None,
    }
}
/// An element with a style, unless it names another.
fn styled(element: &Element, style: &str) -> Element {
    let mut element = element.clone();
    let named = element.attributes.entry("style".into());
    named.or_insert(Value::String(style.into()));
    element
}
/// The style of a text that names none. A slide has no common one.
fn common_style(styles: &LayoutStyleResolver<'_>) -> &'static str {
    if styles.shape_of_document {
        "Normal"
    } else {
        ""
    }
}
/// The style that a paragraph of a document has where it names none.
pub(crate) fn implicit_style(element: &Element) -> Option<String> {
    Some(match element.kind {
        ElementKind::Paragraph => "Normal".into(),
        ElementKind::Heading => {
            let level = properties::number(&element.attributes, "level").unwrap_or(1.0);
            format!("Heading{}", level.clamp(1.0, 6.0) as usize)
        }
        ElementKind::Blockquote => "BlockQuote".into(),
        ElementKind::Term => "DefinitionTerm".into(),
        ElementKind::Definition => "Definition".into(),
        _ => return None,
    })
}
/// Resolves the paragraphs of a text frame. The run formatting of the frame
/// is applied to each plain paragraph as direct formatting, so that it
/// overrides the `Normal` style and not the reverse.
pub(crate) fn resolve(
    content: &[Content],
    base: &Shared<TextStyle>,
    defaults: &Properties,
    frame_run: &Properties,
    heading_font: Option<&str>,
    styles: &LayoutStyleResolver<'_>,
) -> Vec<DrawingParagraph> {
    let mut output = Vec::new();
    let common = common_style(styles);
    let plain = |attributes: &Properties| {
        let mut result = frame_run.clone();
        result.extend(attributes.clone());
        result
    };
    for child in content {
        let element = match child {
            Content::Text(text) => {
                for part in text
                    .trim_matches('\n')
                    .split("\n\n")
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                {
                    output.push(paragraph(
                        &[Content::Text(part.into())],
                        base,
                        defaults,
                        common,
                        styles,
                    ));
                }
                continue;
            }
            Content::Element(element) => element,
        };
        let begun = output.len();
        let attributes = inherited(defaults, &element.attributes);
        if styles.shape_of_document
            && let Some(style) = implicit_style(element)
        {
            let base = styles.paragraph(&styled(element, &style)).text;
            output.push(paragraph(
                &element.children,
                &base,
                &attributes,
                &style,
                styles,
            ));
            output[begun].role = Meaning::of(element).role;
            continue;
        }
        match element.kind {
            ElementKind::Paragraph => output.push(paragraph(
                &element.children,
                base,
                &plain(&attributes),
                "Normal",
                styles,
            )),
            ElementKind::Heading => {
                let mut base = base.clone();
                let (_, italic) = crate::layout::styles::emphasis(base.measurement.variant);
                base.measurement.variant = FontVariant::from_emphasis(true, italic);
                base.implicit_size = false;
                let level =
                    properties::number(&element.attributes, "level").unwrap_or(1.0) as usize;
                base.measurement.size_points = match level {
                    2 => 28.0,
                    3 => 24.0,
                    _ => 36.0,
                };
                if let Some(font) = heading_font {
                    base.measurement.font = font.into();
                    base.word_line_height = Some(crate::layout::SLIDE_LINE_HEIGHT);
                    base.word_line_descent = None;
                }
                output.push(paragraph(
                    &element.children,
                    &base,
                    &attributes,
                    &format!("Heading{}", level.clamp(1, 9)),
                    styles,
                ));
            }
            ElementKind::Blockquote => {
                let mut base = base.clone();
                let (bold, _) = crate::layout::styles::emphasis(base.measurement.variant);
                base.measurement.variant = FontVariant::from_emphasis(bold, true);
                output.push(paragraph(
                    &element.children,
                    &base,
                    &attributes,
                    "BlockQuote",
                    styles,
                ));
            }
            ElementKind::Raw => {
                let mut result = if styles.shape_of_document {
                    let mut style = styles.paragraph(&styled(element, "Code"));
                    if defaults.contains_key("color") {
                        style.text.color = base.color.clone();
                    }
                    DrawingParagraph {
                        role: Role::Code,
                        runs: resolve_runs(&element.children, &style.text, styles),
                        style,
                        task: None,
                        marker: None,
                    }
                } else {
                    let mut base = base.clone();
                    base.measurement.size_points = 14.0;
                    base.implicit_size = false;
                    paragraph(&element.children, &base, &attributes, "Code", styles)
                };
                if properties::boolean(&element.attributes, "preserve_space") {
                    for run in &mut result.runs {
                        run.preserve_space = true;
                    }
                }
                output.push(result);
            }
            ElementKind::DefinitionList => output.extend(resolve(
                &element.children,
                base,
                defaults,
                frame_run,
                heading_font,
                styles,
            )),
            ElementKind::Term | ElementKind::Definition => {
                let mut base = base.clone();
                let implicit = if element.kind == ElementKind::Term {
                    let (_, italic) = crate::layout::styles::emphasis(base.measurement.variant);
                    base.measurement.variant = FontVariant::from_emphasis(true, italic);
                    "DefinitionTerm"
                } else {
                    "Definition"
                };
                output.push(paragraph(
                    &element.children,
                    &base,
                    &attributes,
                    implicit,
                    styles,
                ));
            }
            ElementKind::Math => {
                let mut attributes = attributes.clone();
                if element.is_block() && text(&attributes, "alignment").is_empty() {
                    attributes.insert("alignment".into(), Value::String("center".into()));
                }
                output.push(paragraph(
                    std::slice::from_ref(child),
                    base,
                    &attributes,
                    common,
                    styles,
                ));
            }
            ElementKind::Divider => output.push(paragraph(
                &[Content::Text("_".repeat(24))],
                base,
                defaults,
                common,
                styles,
            )),
            ElementKind::List | ElementKind::OrderedList => {
                output.extend(resolve_list(element, base, defaults, 0, styles))
            }
            _ if !element.is_block() => output.push(paragraph(
                std::slice::from_ref(child),
                base,
                defaults,
                common,
                styles,
            )),
            _ => {}
        }
        if let [only] = &mut output[begun..] {
            only.role = Meaning::of(element).role;
        }
    }
    output
}
fn resolve_list(
    element: &Element,
    base: &Shared<TextStyle>,
    defaults: &Properties,
    level: usize,
    styles: &LayoutStyleResolver<'_>,
) -> Vec<DrawingParagraph> {
    let ordered = element.kind == ElementKind::OrderedList;
    let format = text(&element.attributes, "format");
    let signs = NumberSigns::of(element);
    let mut number = crate::numbering::start(element);
    let mut output = Vec::new();
    for child in &element.children {
        let Content::Element(item) = child else {
            continue;
        };
        if item.kind != ElementKind::ListItem {
            continue;
        }
        let mut attributes = defaults.clone();
        if let Some(list) = object(defaults, "list") {
            attributes.extend(list.clone());
            if !list.contains_key("spacing")
                && ["spacing_before", "spacing_after", "line_spacing"]
                    .iter()
                    .any(|name| list.contains_key(*name))
            {
                attributes.remove("spacing");
            }
        }
        attributes.extend(element.attributes.clone());
        attributes.extend(item.attributes.clone());
        let stated = [
            object(defaults, "list"),
            Some(&element.attributes),
            Some(&item.attributes),
        ];
        let is_stated = |properties: &Properties| properties.contains_key("indent");
        if stated.into_iter().flatten().any(is_stated) || !is_stated(defaults) {
            // The marker of the first level lies at the edge of the text of a
            // slide. The themes of PowerPoint leave a bullet as much room.
            let room = if ordered { 26.0 } else { 18.0 };
            let mut geometry = ListGeometry::default();
            if !styles.shape_of_document {
                (geometry.left, geometry.hanging) = (room, room);
                geometry.level_indent = 27.0;
            }
            for properties in stated.into_iter().flatten() {
                geometry = geometry.apply(properties);
            }
            let geometry = geometry.item(&item.attributes, level);
            let mut indent = object(&attributes, "indent").cloned().unwrap_or_default();
            for (name, value) in [("left", geometry.left), ("hanging", geometry.hanging)] {
                let unit = Unit::Point;
                indent.insert(name.into(), Value::Length { value, unit });
            }
            attributes.insert("indent".into(), Value::Object(indent));
        }
        let children: Vec<_> = item
            .children
            .iter()
            .filter(|child| {
                !matches!(child, Content::Element(element)
                if matches!(element.kind, ElementKind::List | ElementKind::OrderedList))
            })
            .cloned()
            .collect();
        // An item of a document has the style of its text.
        let implicit = if styles.shape_of_document {
            "Normal"
        } else {
            ""
        };
        let mut paragraph = paragraph(&children, base, &attributes, implicit, styles);
        if styles.shape_of_document
            && !element.attributes.contains_key("spacing")
            && !item.attributes.contains_key("spacing")
        {
            paragraph.style.line_spacing = LineSpacing::default();
            paragraph.style.spacing_after = ListGeometry::default().after;
        }
        let marker = if ordered {
            signs.about(
                &crate::numbering::format_counter(number, &format)
                    .unwrap_or_else(|_| number.to_string()),
            )
        } else {
            let level = if styles.shape_of_document { level } else { 0 };
            crate::numbering::bullet(&item.attributes, &element.attributes)
                .unwrap_or_else(|| crate::numbering::bullet_of_level(level).into())
        };
        paragraph.marker = Some(DrawingListMarker {
            level,
            ordered,
            number,
            format: format.clone(),
            signs: signs.clone(),
            text: marker,
            style: styles.list_marker(&children, &paragraph.style.text),
        });
        if item.attributes.contains_key("checked") {
            paragraph.task = Some(properties::boolean(&item.attributes, "checked"));
        }
        output.push(paragraph);
        for child in &item.children {
            if let Content::Element(nested) = child
                && matches!(nested.kind, ElementKind::List | ElementKind::OrderedList)
            {
                output.extend(resolve_list(nested, base, defaults, level + 1, styles));
            }
        }
        number += 1;
    }
    output
}
