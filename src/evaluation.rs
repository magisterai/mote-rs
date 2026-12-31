//! Evaluation of content directives and their formatting attributes.

use crate::diagnostics::{Diagnostic, Span};
use crate::model::{Content, Document, Element, ElementKind, Properties, Value};
use crate::syntax::{Call, Node, NodeKind, SyntaxTree};
use std::borrow::Cow;

mod attributes;
mod bindings;
mod charts;
mod configuration;
mod constructors;
mod control;
mod data;
mod declarations;
mod defaults;
mod drawings;
mod expressions;
mod functions;
mod helpers;
mod images;
mod imports;
mod notes;
mod presentation;
mod presentation_layouts;
mod references;
mod scripting;
mod sections;
mod tables;
use sections::EvaluationState;
mod values;

use expressions::{evaluate_helper, value_as_text};

#[derive(Clone, Copy)]
struct EvaluationContext<'source> {
    source: &'source str,
    preserve_space: bool,
}

/// Inputs and opt-in scripting settings for one compilation.
#[derive(Clone, Copy)]
pub struct EvaluationOptions<'resolver> {
    pub asset_resolver: Option<&'resolver dyn crate::source::AssetResolver>,
    pub source_name: Option<&'resolver std::ffi::OsStr>,
    pub enable_lua: bool,
    /// Shared wall-clock budget starting at first Lua use. None disables it.
    pub lua_timeout: Option<std::time::Duration>,
    /// The time in seconds at which the document is rendered. The binding
    /// `time` holds it, or zero where none is given.
    pub time: Option<f64>,
    /// The date that the binding `today` holds, as `YYYY-MM-DD`. None takes
    /// the local calendar date of the compilation.
    pub today: Option<&'resolver str>,
    /// The directories searched, in order, for an import that is not found
    /// beside its source. Each is a root reference for the asset resolver. The
    /// library that Mote carries is searched after them.
    pub import_paths: &'resolver [&'resolver str],
}
impl Default for EvaluationOptions<'_> {
    fn default() -> Self {
        Self {
            asset_resolver: None,
            source_name: None,
            enable_lua: false,
            lua_timeout: Some(std::time::Duration::from_secs(10)),
            time: None,
            today: None,
            import_paths: &[],
        }
    }
}

pub fn evaluate(tree: &SyntaxTree) -> Result<Document, Diagnostic> {
    evaluate_with_options(tree, EvaluationOptions::default())
}

/// Evaluate with source-relative resources, snapshotted for this evaluation.
pub fn evaluate_with_assets(
    tree: &SyntaxTree,
    resolver: &dyn crate::source::AssetResolver,
    source_name: Option<&std::ffi::OsStr>,
) -> Result<Document, Diagnostic> {
    evaluate_with_options(
        tree,
        EvaluationOptions {
            asset_resolver: Some(resolver),
            source_name,
            ..Default::default()
        },
    )
}

pub fn evaluate_with_options(
    tree: &SyntaxTree,
    options: EvaluationOptions<'_>,
) -> Result<Document, Diagnostic> {
    evaluate_at(tree, &options, options.time)
}

fn evaluate_at(
    tree: &SyntaxTree,
    options: &EvaluationOptions<'_>,
    time: Option<f64>,
) -> Result<Document, Diagnostic> {
    let assets = options
        .asset_resolver
        .map(crate::source::CachingAssetResolver::new);
    let mut state = evaluation_state(
        options,
        assets
            .as_ref()
            .map(|resolver| resolver as &dyn crate::source::AssetResolver),
        time,
    )?;
    state.source = std::sync::Arc::new(crate::source::SourceFile {
        name: options.source_name.unwrap_or_default().to_owned(),
        text: tree.source.clone(),
    });
    let mut document = evaluate_with_state(tree, state)?;
    document.time = time;
    Ok(document)
}

fn evaluation_state<'resolver>(
    options: &EvaluationOptions<'_>,
    assets: Option<&'resolver dyn crate::source::AssetResolver>,
    time: Option<f64>,
) -> Result<EvaluationState<'resolver>, Diagnostic> {
    let mut state = EvaluationState::default();
    state.assets = assets;
    state.enable_lua = options.enable_lua;
    state.lua_timeout = options.lua_timeout;
    state.import_paths = options
        .import_paths
        .iter()
        .map(|path| (*path).to_owned())
        .collect();
    state
        .bindings
        .set("time".into(), Value::Number(time.unwrap_or(0.0)));
    let today = match &options.today {
        Some(today) => helpers::date(
            Value::String((*today).to_owned()),
            crate::diagnostics::Span { start: 0, end: 0 },
        )
        .map_err(|error| {
            Diagnostic::new(
                error.span,
                "the today option must be a valid ISO calendar date (YYYY-MM-DD)",
            )
        })?,
        None => {
            let date = time::OffsetDateTime::now_local()
                .unwrap_or_else(|_| time::OffsetDateTime::now_utc())
                .date();
            Value::Date(format!(
                "{:04}-{:02}-{:02}",
                date.year(),
                u8::from(date.month()),
                date.day()
            ))
        }
    };
    state.bindings.set("today".into(), today);
    Ok(state)
}

fn evaluate_with_state(
    tree: &SyntaxTree,
    mut document: EvaluationState<'_>,
) -> Result<Document, Diagnostic> {
    notes::collect_definitions(&tree.nodes, &mut document);
    append_source(tree, &mut document)?;
    finish_document(document)
}

/// The sources are evaluated in order in one scope; repeated sources are evaluated again.
pub fn evaluate_sources_with_options(
    sources: &[crate::source::SourceFile],
    options: EvaluationOptions<'_>,
) -> Result<Document, Diagnostic> {
    evaluate_sources_at(sources, &options, options.time)
}

fn evaluate_sources_at(
    sources: &[crate::source::SourceFile],
    options: &EvaluationOptions<'_>,
    time: Option<f64>,
) -> Result<Document, Diagnostic> {
    let assets = options
        .asset_resolver
        .map(crate::source::CachingAssetResolver::new);
    let mut document = evaluation_state(
        options,
        assets
            .as_ref()
            .map(|resolver| resolver as &dyn crate::source::AssetResolver),
        time,
    )?;
    let mut parsed_sources = Vec::with_capacity(sources.len());
    for source in sources {
        document.source = std::sync::Arc::new(source.clone());
        let tree = if options.enable_lua {
            crate::syntax::parse_with_lua(&source.text)
        } else {
            crate::syntax::parse(&source.text)
        }
        .map_err(|error| document.locate(error))?;
        notes::collect_definitions(&tree.nodes, &mut document);
        parsed_sources.push((document.source.clone(), tree));
    }
    for (source, tree) in parsed_sources {
        document.source = source;
        append_source(&tree, &mut document)?;
    }
    let mut document = finish_document(document)?;
    document.time = time;
    Ok(document)
}

fn append_source(tree: &SyntaxTree, document: &mut EvaluationState<'_>) -> Result<(), Diagnostic> {
    let content = evaluate_nodes(
        &tree.nodes,
        ContentMode::Document,
        EvaluationContext {
            source: &tree.source,
            preserve_space: false,
        },
        document,
    )
    .map_err(|error| document.locate(error))?;
    document.content.extend(content);
    Ok(())
}

fn finish_document(mut document: EvaluationState<'_>) -> Result<Document, Diagnostic> {
    for style in document.styles.values() {
        let parent = style
            .properties
            .get("based_on")
            .map(Value::to_text)
            .unwrap_or_default();
        if parent == style.name {
            return Err(Diagnostic::new(
                style.span,
                format!("style {:?} cannot be based on itself", style.name),
            ));
        }
    }
    for (name, diagnostic) in std::mem::take(&mut document.style_references) {
        if !style_is_known(&document, &name) {
            document.warnings.push(diagnostic);
        }
    }
    references::validate(&document)?;
    crate::presentation::layouts::validate(&document).map_err(|message| {
        Diagnostic::new(
            Span {
                start: 0,
                end: document.source.text.len(),
            },
            message,
        )
    })?;
    let mut document = document.finish();
    drawings::connect(&mut document.content)?;
    for section in &mut document.sections {
        drawings::connect(&mut section.content)?;
        for content in section.story_contents_mut() {
            drawings::connect(content)?;
        }
    }
    Ok(document)
}

/// Built-in Word styles count as declared.
fn style_is_known(document: &Document, name: &str) -> bool {
    document.find_style(name).is_some()
        || crate::docx::builtin_styles::canonical_name(name).is_some()
}

#[derive(Clone, Copy, PartialEq)]
enum ContentMode {
    Document,
    Block,
    Inline,
    MarkdownItem,
    ListBody,
    Structural,
    Flow,
    Any,
}

impl ContentMode {
    fn is_block(self) -> bool {
        matches!(self, Self::Document | Self::Block)
    }
}

/// A soft break also absorbs the indentation around it and vanishes at body edges. The nodes are
/// borrowed but for the texts that lose their blanks, since a body may hold most of a document.
fn collapse_soft_line_breaks(nodes: &[Node]) -> Vec<Cow<'_, Node>> {
    let is_soft_break = |node: &Node| matches!(node.kind, NodeKind::LineBreak { hard: false });
    let is_blank = |node: &Node| matches!(&node.kind, NodeKind::Text(text) if text.trim_matches([' ', '\t']).is_empty());
    let mut collapsed: Vec<Cow<'_, Node>> = Vec::with_capacity(nodes.len());
    let mut after_soft_break = false;
    for node in nodes {
        if is_soft_break(node) {
            if let Some(last) = collapsed.last_mut()
                && let NodeKind::Text(text) = &last.kind
                && text.ends_with([' ', '\t'])
            {
                let text = text.trim_end_matches([' ', '\t']).into();
                *last = Cow::Owned(Node {
                    kind: NodeKind::Text(text),
                    span: last.span,
                });
            }
            while collapsed.last().is_some_and(|node| is_blank(node)) {
                collapsed.pop();
            }
            if !collapsed.is_empty() && !after_soft_break {
                collapsed.push(Cow::Borrowed(node));
            }
            after_soft_break = true;
            continue;
        }
        if after_soft_break && let NodeKind::Text(text) = &node.kind {
            let remainder = text.trim_start_matches([' ', '\t']);
            if remainder.is_empty() {
                continue;
            }
            collapsed.push(Cow::Owned(Node {
                kind: NodeKind::Text(remainder.into()),
                span: node.span,
            }));
            after_soft_break = false;
            continue;
        }
        after_soft_break = false;
        collapsed.push(Cow::Borrowed(node));
    }
    if collapsed.last().is_some_and(|node| is_soft_break(node)) {
        collapsed.pop();
    }
    collapsed
}

fn evaluate_nodes(
    nodes: &[Node],
    mode: ContentMode,
    context: EvaluationContext<'_>,
    document: &mut EvaluationState<'_>,
) -> Result<Vec<Content>, Diagnostic> {
    let nodes = if context.preserve_space {
        nodes.iter().map(Cow::Borrowed).collect()
    } else {
        collapse_soft_line_breaks(nodes)
    };
    let mut result = Vec::new();
    let mut paragraph = Vec::new();
    let mut skip_declaration_trivia = false;
    let mut captured = 0;
    for node in nodes.iter().map(|node| &**node) {
        if let NodeKind::Set(call) = &node.kind {
            if mode.is_block() {
                flush_paragraph(&mut paragraph, &mut result, &document.bindings);
                let pending = result.split_off(captured);
                result.extend(group_adjacent_list_items(pending, &document.bindings));
                if mode == ContentMode::Document {
                    document.append_content(&result[captured..]);
                    captured = result.len();
                }
            }
            if mode == ContentMode::Flow {
                result = normalize_block_content(result, &document.bindings)?;
            }
            defaults::evaluate(call, node.span, document)?;
            skip_declaration_trivia = true;
            continue;
        }
        if let NodeKind::Call(call) = &node.kind
            && call.name == "import"
        {
            if mode.is_block() {
                flush_paragraph(&mut paragraph, &mut result, &document.bindings);
            }
            imports::evaluate(call, node.span, document)?;
            skip_declaration_trivia = true;
            continue;
        }
        if let NodeKind::FunctionDefinition {
            name,
            parameters,
            body,
        } = &node.kind
        {
            functions::define(name, parameters, body, node.span, context, document)?;
            skip_declaration_trivia = true;
            continue;
        }
        if let NodeKind::Call(call) = &node.kind
            && let Some(function) = document.bindings.function(&call.name)
        {
            let value = functions::evaluate(&function, call, node.span, context, document)?;
            skip_declaration_trivia = value == Value::Nil;
            for child in scripting::function_result_content(value) {
                append_evaluated_content(
                    child,
                    mode,
                    node.span,
                    &mut paragraph,
                    &mut result,
                    &document.bindings,
                )?;
            }
            continue;
        }
        if let NodeKind::Call(call) = &node.kind
            && matches!(call.name.as_str(), "header" | "footer" | "section")
        {
            if mode.is_block() {
                flush_paragraph(&mut paragraph, &mut result, &document.bindings);
            }
            if mode == ContentMode::Document {
                document.append_content(&result[captured..]);
            }
            if call.name == "section" {
                let content = sections::evaluate_section(call, node.span, context, document)?;
                result.extend(content);
            } else {
                sections::evaluate_story(call, node.span, context, document)?;
            }
            captured = result.len();
            skip_declaration_trivia = true;
            continue;
        }
        if skip_declaration_trivia
            && (mode.is_block() || mode == ContentMode::Flow)
            && (matches!(
                node.kind,
                NodeKind::LineBreak { .. } | NodeKind::ParagraphBreak
            ) || matches!(&node.kind, NodeKind::Text(text) if text.trim().is_empty()))
        {
            skip_declaration_trivia = false;
            continue;
        }
        skip_declaration_trivia = false;
        if mode.is_block()
            && let NodeKind::Call(call) = &node.kind
            && matches!(
                call.name.as_str(),
                "document" | "metadata" | "font" | "style" | "layout"
            )
        {
            flush_paragraph(&mut paragraph, &mut result, &document.bindings);
        }
        if let NodeKind::Call(call) = &node.kind
            && call.name == "layout"
        {
            presentation_layouts::evaluate(call, node.span, context, document)?;
            skip_declaration_trivia = true;
            continue;
        }
        if let NodeKind::Call(call) = &node.kind
            && matches!(call.name.as_str(), "document" | "metadata")
        {
            configuration::evaluate(call, node.span, document)?;
            skip_declaration_trivia = true;
            continue;
        }
        if let NodeKind::Call(call) = &node.kind
            && matches!(call.name.as_str(), "font" | "style")
        {
            declarations::evaluate_declaration(call, node.span, document)?;
            skip_declaration_trivia = true;
            continue;
        }
        if matches!(node.kind, NodeKind::FootnoteDefinition { .. }) {
            skip_declaration_trivia = true;
            continue;
        }
        if let NodeKind::Call(call) = &node.kind
            && call.name == "let"
        {
            bindings::evaluate(call, node.span, document)?;
            skip_declaration_trivia = true;
            continue;
        }
        if matches!(
            node.kind,
            NodeKind::Conditional { .. } | NodeKind::Iteration { .. }
        ) {
            if let Some(children) = control::evaluate(node, mode, context, document)? {
                for child in children {
                    append_evaluated_content(
                        child,
                        mode,
                        node.span,
                        &mut paragraph,
                        &mut result,
                        &document.bindings,
                    )?;
                }
            } else {
                skip_declaration_trivia = true;
            }
            continue;
        }
        if mode.is_block() && matches!(node.kind, NodeKind::ParagraphBreak) {
            flush_paragraph(&mut paragraph, &mut result, &document.bindings);
            continue;
        }
        if !context.preserve_space
            && matches!(node.kind, NodeKind::LineBreak { hard: true })
            && !context
                .source
                .get(node.span.start..node.span.end)
                .is_some_and(|source| source.starts_with('\\'))
        {
            let preceding = if mode.is_block() {
                &mut paragraph
            } else {
                &mut result
            };
            if let Some(Content::Text(text)) = preceding.last_mut() {
                text.truncate(text.trim_end_matches(' ').len());
            }
        }
        let mut content = match &node.kind {
            NodeKind::FootnoteDefinition { .. }
            | NodeKind::Set(_)
            | NodeKind::FunctionDefinition { .. }
            | NodeKind::Conditional { .. }
            | NodeKind::Iteration { .. } => unreachable!(),
            NodeKind::FootnoteReference(name) => {
                notes::markdown_reference(name, node.span, context, document)?
            }
            NodeKind::Divider => Content::Element(
                Element {
                    source_name: None,
                    source_location: None,
                    kind: ElementKind::Divider,
                    attributes: Properties::new(),
                    children: Vec::new(),
                }
                .into(),
            ),
            NodeKind::PageBreak => Content::Element(
                Element {
                    source_name: None,
                    source_location: None,
                    kind: ElementKind::Break,
                    attributes: Properties::from([("type".into(), Value::String("page".into()))]),
                    children: Vec::new(),
                }
                .into(),
            ),
            NodeKind::Table(rows) => tables::evaluate_markdown(rows, context, document)?,
            NodeKind::Text(text) => Content::Text(text.clone()),
            NodeKind::LineBreak { hard } => Content::Text(
                if *hard || context.preserve_space {
                    "\n"
                } else {
                    " "
                }
                .into(),
            ),
            NodeKind::ParagraphBreak => Content::Text(if context.preserve_space {
                normalize_line_endings(
                    context
                        .source
                        .get(node.span.start..node.span.end)
                        .unwrap_or("\n\n"),
                )
            } else {
                "\n\n".into()
            }),
            NodeKind::Heading {
                level,
                marker,
                body,
            } => Content::Element(
                Element {
                    source_name: None,
                    source_location: None,
                    kind: ElementKind::Heading,
                    attributes: Properties::from([
                        ("level".into(), Value::Number(*level as f64)),
                        ("marker".into(), Value::String(marker.clone())),
                    ]),
                    children: evaluate_nodes(body, ContentMode::Inline, context, document)?,
                }
                .into(),
            ),
            NodeKind::Strong(body) => Content::Element(
                Element {
                    source_name: None,
                    source_location: None,
                    kind: ElementKind::Strong,
                    attributes: Properties::new(),
                    children: evaluate_nodes(body, ContentMode::Inline, context, document)?,
                }
                .into(),
            ),
            NodeKind::Emphasis(body) => Content::Element(
                Element {
                    source_name: None,
                    source_location: None,
                    kind: ElementKind::Emphasis,
                    attributes: Properties::new(),
                    children: evaluate_nodes(body, ContentMode::Inline, context, document)?,
                }
                .into(),
            ),
            NodeKind::CodeFence { text, language } => Content::Element(
                Element {
                    source_name: None,
                    source_location: None,
                    kind: ElementKind::Raw,
                    attributes: {
                        let mut attributes =
                            Properties::from([("preserve_space".into(), Value::Boolean(true))]);
                        if !language.is_empty() {
                            attributes.insert("language".into(), Value::String(language.clone()));
                        }
                        attributes
                    },
                    children: vec![Content::Text(normalize_line_endings(text))],
                }
                .into(),
            ),
            NodeKind::Code(text) => Content::Element(
                Element {
                    source_name: None,
                    source_location: None,
                    kind: ElementKind::Code,
                    attributes: Properties::new(),
                    children: vec![Content::Text(text.clone())],
                }
                .into(),
            ),
            NodeKind::ListItem {
                marker,
                checked,
                body,
            } => Content::Element(
                Element {
                    source_name: None,
                    source_location: None,
                    kind: ElementKind::ListItem,
                    attributes: {
                        let mut attributes =
                            Properties::from([("marker".into(), Value::String(marker.clone()))]);
                        if let Some(checked) = checked {
                            attributes.insert("checked".into(), Value::Boolean(*checked));
                        }
                        attributes
                    },
                    children: evaluate_nodes(body, ContentMode::MarkdownItem, context, document)?,
                }
                .into(),
            ),
            NodeKind::Blockquote(body) => Content::Element(
                Element {
                    source_name: None,
                    source_location: None,
                    kind: ElementKind::Blockquote,
                    attributes: Properties::new(),
                    children: evaluate_nodes(body, ContentMode::Block, context, document)?,
                }
                .into(),
            ),
            NodeKind::Image {
                source,
                title,
                label,
            } => {
                let children = evaluate_nodes(label, ContentMode::Inline, context, document)?;
                fn content_text(content: &[Content]) -> String {
                    content
                        .iter()
                        .map(|node| match node {
                            Content::Text(text) => text.clone(),
                            Content::Element(element) => content_text(&element.children),
                        })
                        .collect()
                }
                let mut attributes =
                    Properties::from([("src".into(), Value::String(source.clone()))]);
                let alternative = content_text(&children);
                if !alternative.is_empty() {
                    attributes.insert("alt".into(), Value::String(alternative));
                }
                if !title.is_empty() {
                    attributes.insert("title".into(), Value::String(title.clone()));
                }
                Content::Element(
                    Element {
                        source_name: None,
                        source_location: None,
                        kind: ElementKind::Image,
                        attributes,
                        children: Vec::new(),
                    }
                    .into(),
                )
            }
            NodeKind::Call(call) if matches!(call.name.as_str(), "json" | "csv") => {
                if !call.bodies.is_empty() {
                    return Err(Diagnostic::new(
                        node.span,
                        format!("{} does not accept a body", call.name),
                    ));
                }
                let value = evaluate_helper(&call.name, &call.arguments, node.span, document)?;
                if value == Value::Nil {
                    skip_declaration_trivia = true;
                    continue;
                }
                Content::Text(value.to_text())
            }
            NodeKind::Call(call) => evaluate_call(call, node.span, context, document)?,
            NodeKind::Reference(name) => {
                let value = if document.enable_lua {
                    scripting::evaluate(name, node.span, document)?
                } else {
                    document.bindings.resolve(name, node.span)?
                };
                if value == Value::Nil {
                    skip_declaration_trivia = true;
                    continue;
                }
                for child in scripting::value_content(value) {
                    append_evaluated_content(
                        child,
                        mode,
                        node.span,
                        &mut paragraph,
                        &mut result,
                        &document.bindings,
                    )?;
                }
                continue;
            }
        };
        if !matches!(
            node.kind,
            NodeKind::Call(_) | NodeKind::Reference(_) | NodeKind::Table(_)
        ) && let Content::Element(element) = &mut content
        {
            element.source_name = document.source_name().map(ToOwned::to_owned);
            element.attributes = document
                .bindings
                .element_attributes(element.kind, &element.attributes);
        }
        if let Content::Element(element) = &mut content
            && element.source_location.is_none()
        {
            element.source_location = Some(crate::diagnostics::SourceLocation {
                source: document.source.clone(),
                span: node.span,
            });
        }
        append_evaluated_content(
            content,
            mode,
            node.span,
            &mut paragraph,
            &mut result,
            &document.bindings,
        )?;
    }
    if mode.is_block() {
        flush_paragraph(&mut paragraph, &mut result, &document.bindings);
    }
    if mode == ContentMode::Document {
        document.append_content(&result[captured..]);
    }
    if mode.is_block() {
        Ok(group_adjacent_list_items(result, &document.bindings))
    } else {
        Ok(result)
    }
}

fn append_evaluated_content(
    mut content: Content,
    mode: ContentMode,
    span: Span,
    paragraph: &mut Vec<Content>,
    result: &mut Vec<Content>,
    bindings: &bindings::Bindings,
) -> Result<(), Diagnostic> {
    if matches!(&content, Content::Element(element) if element.is_block() || element.kind.is_table_part())
    {
        if mode == ContentMode::Inline {
            return Err(Diagnostic::new(
                span,
                "inline content cannot contain a block element",
            ));
        }
        flush_paragraph(paragraph, result, bindings);
        result.push(content);
    } else if mode.is_block() {
        if let Content::Text(text) = &mut content {
            if text.trim().is_empty() {
                if text.contains("\n\n") {
                    flush_paragraph(paragraph, result, bindings);
                } else if !paragraph.is_empty() {
                    paragraph.push(content);
                }
                return Ok(());
            }
            if paragraph.is_empty() {
                *text = text.trim_start_matches([' ', '\t', '\r', '\n']).to_owned();
            } else if matches!(paragraph.last(), Some(Content::Text(previous)) if previous.ends_with('\n'))
            {
                *text = text.trim_start_matches([' ', '\t']).to_owned();
            }
        }
        paragraph.push(content);
    } else {
        result.push(content);
    }
    Ok(())
}

/// Whether an item stands somewhere in some content that no list holds yet.
fn has_loose_items(content: &[Content]) -> bool {
    content.iter().any(|node| match node {
        Content::Element(element) => match element.kind {
            ElementKind::ListItem => true,
            ElementKind::List | ElementKind::OrderedList => false,
            _ => has_loose_items(&element.children),
        },
        Content::Text(_) => false,
    })
}

fn group_adjacent_list_items(content: Vec<Content>, bindings: &bindings::Bindings) -> Vec<Content> {
    let mut result = Vec::new();
    // A list goes on with items of its kind whose numbers end alike.
    let mut current_list: Option<Element> = None;
    let mut current_kind = None;
    for mut node in content {
        // Explicit containers have already validated their item-only bodies.
        match &mut node {
            Content::Element(element)
                if !matches!(element.kind, ElementKind::List | ElementKind::OrderedList)
                    && has_loose_items(&element.children) =>
            {
                element.children =
                    group_adjacent_list_items(std::mem::take(&mut element.children), bindings);
            }
            _ => {}
        }
        let list_kind = match &node {
            Content::Element(element) if element.kind == ElementKind::ListItem => {
                let marker = crate::properties::text(&element.attributes, "marker");
                let sign = crate::numbering::markdown_number(&marker).map(|(_, sign)| sign);
                let kind = if marker.starts_with(|first: char| first.is_ascii_digit()) {
                    ElementKind::OrderedList
                } else {
                    ElementKind::List
                };
                Some((kind, sign == Some(')')))
            }
            _ => None,
        };
        if current_kind != list_kind
            && let Some(list) = current_list.take()
        {
            result.push(Content::Element(list.into()));
        }
        current_kind = list_kind;
        if let Some((kind, _)) = list_kind {
            current_list
                .get_or_insert_with(|| Element {
                    source_name: None,
                    source_location: None,
                    kind,
                    attributes: bindings.element_defaults(kind),
                    children: Vec::new(),
                })
                .children
                .push(node);
        } else {
            result.push(node);
        }
    }
    if let Some(list) = current_list {
        result.push(Content::Element(list.into()));
    }
    result
}

fn flush_paragraph(
    buffer: &mut Vec<Content>,
    result: &mut Vec<Content>,
    bindings: &bindings::Bindings,
) {
    if let Some(Content::Text(text)) = buffer.first_mut() {
        *text = text.trim_start_matches([' ', '\t', '\r', '\n']).to_owned();
    }
    if matches!(buffer.last(), Some(Content::Text(text)) if text.trim().is_empty()) {
        while matches!(buffer.last(), Some(Content::Text(text)) if text.trim().is_empty()) {
            buffer.pop();
        }
    } else if let Some(Content::Text(text)) = buffer.last_mut() {
        text.truncate(text.trim_end_matches([' ', '\t', '\r', '\n']).len());
    }
    buffer.retain(|node| !matches!(node, Content::Text(text) if text.is_empty()));
    if !buffer.is_empty() {
        result.push(Content::Element(
            Element {
                source_name: None,
                source_location: None,
                kind: ElementKind::Paragraph,
                attributes: bindings.element_defaults(ElementKind::Paragraph),
                children: std::mem::take(buffer),
            }
            .into(),
        ));
    }
}

fn evaluate_call(
    call: &Call,
    span: Span,
    context: EvaluationContext<'_>,
    document: &mut EvaluationState<'_>,
) -> Result<Content, Diagnostic> {
    if let Some(signature) = constructors::Signature::find(&call.name) {
        return constructors::evaluate(signature, call, span, context, document);
    }
    if !call.bodies.is_empty() {
        let root = call.name.split('.').next().unwrap_or_default();
        let message = if document.bindings.resolve_bound_path(root).is_some() {
            format!(
                "unsupported directive: {name}; {root} is a value, which takes no bracketed body. An indexed element is bound in an expression first, as in #let(first = {root}.0), or #let(first = {root}[1]) with Lua enabled",
                name = call.name
            )
        } else {
            format!("unsupported directive: {}", call.name)
        };
        return Err(Diagnostic::new(span, message));
    }
    Ok(Content::Text(value_as_text(
        &evaluate_helper(&call.name, &call.arguments, span, document)?,
        span,
    )?))
}

fn normalize_line_endings(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn normalize_preserved_content(content: &mut [Content]) {
    for node in content {
        match node {
            Content::Text(text) => *text = normalize_line_endings(text),
            Content::Element(element) => normalize_preserved_content(&mut element.children),
        }
    }
}

fn evaluate_body(
    nodes: &[Node],
    mode: ContentMode,
    context: EvaluationContext<'_>,
    state: &mut EvaluationState<'_>,
) -> Result<Vec<Content>, Diagnostic> {
    state.bindings.enter();
    let result = evaluate_nodes(nodes, mode, context, state).and_then(|content| {
        if mode == ContentMode::Flow && state.bindings.local_defaults_changed() {
            normalize_block_content(content, &state.bindings)
        } else {
            Ok(content)
        }
    });
    state.bindings.leave();
    result
}

fn normalize_block_content(
    content: Vec<Content>,
    bindings: &bindings::Bindings,
) -> Result<Vec<Content>, Diagnostic> {
    let mut paragraph = Vec::new();
    let mut result = Vec::new();
    for child in content {
        append_evaluated_content(
            child,
            ContentMode::Block,
            Span { start: 0, end: 0 },
            &mut paragraph,
            &mut result,
            bindings,
        )?;
    }
    flush_paragraph(&mut paragraph, &mut result, bindings);
    Ok(group_adjacent_list_items(result, bindings))
}
