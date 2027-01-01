//! Section capture and story declarations, independent of output formatting.
use super::{
    ContentMode, EvaluationContext, evaluate_body, expressions::evaluate_named_arguments, values::*,
};
use crate::{
    diagnostics::{Diagnostic, Span},
    model::{Content, Document, ElementKind, HeaderFooter, Properties, Section, Value},
    syntax::Call,
};
use std::ops::{Deref, DerefMut};

/// The pages of a section that show a header or a footer.
#[derive(Clone, Copy)]
pub(super) enum StoryPages {
    First,
    Even,
    Other,
}

/// The headers or the footers that a section or the document declares.
#[derive(Default)]
struct Declared {
    first: Option<HeaderFooter>,
    even: Option<HeaderFooter>,
    other: Option<HeaderFooter>,
}
impl Declared {
    fn set(&mut self, pages: StoryPages, story: HeaderFooter) {
        let place = match pages {
            StoryPages::First => &mut self.first,
            StoryPages::Even => &mut self.even,
            StoryPages::Other => &mut self.other,
        };
        *place = Some(story);
    }

    /// What a section shows, which leaves the first page of the document to no
    /// section after it.
    fn resolve(self, inherited: &mut Self) -> HeaderFooter {
        let first = inherited.first.take();
        let other = self.other.or_else(|| inherited.other.clone());
        let even = self.even.or_else(|| inherited.even.clone());
        HeaderFooter {
            first: self.first.or(first).map(Box::new),
            even: even.map(Box::new),
            ..other.unwrap_or_default()
        }
    }
}
#[derive(Default)]
struct StoryCapture {
    header: Declared,
    footer: Declared,
}
#[derive(Default)]
pub(super) struct EvaluationState<'resolver> {
    pub assets: Option<&'resolver dyn crate::source::AssetResolver>,
    pub source: std::sync::Arc<crate::source::SourceFile>,
    pub imported: std::collections::BTreeSet<std::ffi::OsString>,
    pub importing: Vec<std::ffi::OsString>,
    pub import_paths: Vec<String>,
    document: Document,
    pub bindings: super::bindings::Bindings,
    pub enable_lua: bool,
    pub lua_timeout: Option<std::time::Duration>,
    pub lua: std::cell::OnceCell<std::rc::Rc<super::scripting::Runtime>>,
    pub markdown_notes: std::collections::BTreeMap<String, super::notes::Definition>,
    pub labels: Vec<super::references::NamedLocation>,
    pub references: Vec<super::references::NamedLocation>,
    pub story_declaration: Option<usize>,
    pub style_references: Vec<(String, Diagnostic)>,
    inherited: StoryCapture,
    captures: Vec<StoryCapture>,
    new_implicit_section: bool,
    declared_sections: bool,
}
impl Deref for EvaluationState<'_> {
    type Target = Document;
    fn deref(&self) -> &Document {
        &self.document
    }
}
impl DerefMut for EvaluationState<'_> {
    fn deref_mut(&mut self) -> &mut Document {
        &mut self.document
    }
}
impl EvaluationState<'_> {
    pub fn warn(&mut self, diagnostic: Diagnostic) {
        let diagnostic = self.locate(diagnostic);
        self.warnings.push(diagnostic);
    }
    pub fn locate(&self, diagnostic: Diagnostic) -> Diagnostic {
        if self.source_name().is_some() {
            diagnostic.with_source(self.source.clone())
        } else {
            diagnostic
        }
    }
    pub fn source_name(&self) -> Option<&std::ffi::OsStr> {
        (!self.source.name.is_empty()).then_some(self.source.name.as_os_str())
    }
    pub fn append_content(&mut self, content: &[Content]) {
        if content.is_empty() {
            return;
        }
        if self.document.sections.is_empty() || self.new_implicit_section {
            let continuous = self
                .document
                .sections
                .last()
                .is_some_and(|section| section.explicit && section.start == "continuous");
            self.document.sections.push(Section {
                page: self.document.page.clone(),
                margin: self.document.margin.clone(),
                columns: self.document.columns.clone(),
                start: if continuous {
                    "continuous".into()
                } else {
                    String::new()
                },
                ..Default::default()
            });
            self.new_implicit_section = false;
        }
        let section = self.document.sections.last_mut().unwrap();
        // A section without anything to show is left out, and takes no header.
        let is_empty = !section.content.iter().any(Content::is_meaningful);
        if is_empty && content.iter().any(Content::is_meaningful) {
            section.header = Declared::default().resolve(&mut self.inherited.header);
            section.footer = Declared::default().resolve(&mut self.inherited.footer);
        }
        section.content.extend_from_slice(content);
    }
    pub(super) fn set_story(&mut self, header: bool, pages: StoryPages, story: HeaderFooter) {
        self.declared_sections = true;
        let is_inherited = self.captures.is_empty();
        let capture = self.captures.last_mut().unwrap_or(&mut self.inherited);
        let declared = if header {
            &mut capture.header
        } else {
            &mut capture.footer
        };
        declared.set(pages, story);
        let has_content = |section: &Section| !section.content.is_empty();
        if is_inherited && self.document.sections.last().is_some_and(has_content) {
            self.new_implicit_section = true;
        }
    }
    pub fn finish(mut self) -> Document {
        if self.declared_sections {
            for section in &mut self.document.sections {
                section.content = super::group_adjacent_list_items(
                    std::mem::take(&mut section.content),
                    &self.bindings,
                );
            }
            end_sections(&mut self.document);
            if self.document.sections.is_empty() {
                // A document that holds nothing else has one page, with its header and its footer.
                self.document.sections.push(Section {
                    page: self.document.page.clone(),
                    margin: self.document.margin.clone(),
                    columns: self.document.columns.clone(),
                    header: Declared::default().resolve(&mut self.inherited.header),
                    footer: Declared::default().resolve(&mut self.inherited.footer),
                    ..Default::default()
                });
            }
            self.document.sections.iter_mut().for_each(share_pages);
        } else {
            self.document.sections.clear();
        }
        take_notes(&mut self.document);
        self.document
    }
}

/// Notes belong to what holds them: to a page without a body, among whose
/// content they stay, to a section through which text flows, or else to the
/// document.
fn take_notes(document: &mut Document) {
    let body = document.body();
    let is_notes = |node: &mut Content| matches!(node, Content::Element(element) if element.kind == ElementKind::Notes);
    for section in &mut document.sections {
        if section.body.unwrap_or(body) {
            let notes = section.content.extract_if(.., is_notes);
            if section.explicit {
                section.notes.extend(notes);
            } else {
                document.notes.extend(notes);
            }
        }
    }
    if document.sections.is_empty() && body {
        document
            .notes
            .extend(document.content.extract_if(.., is_notes));
    }
}

/// A page break that ends a section makes no empty page where the next section
/// begins one of its own, or where a directive ends the section.
fn end_sections(document: &mut Document) {
    let count = document.sections.len();
    for index in 0..count {
        let continues = document
            .sections
            .get(index + 1)
            .is_some_and(|next| matches!(next.start.as_str(), "continuous" | "next_column"));
        let section = &mut document.sections[index];
        if continues || !section.explicit && index + 1 == count {
            continue;
        }
        let last = section.content.iter().rposition(Content::is_meaningful);
        if let Some(last) = last.filter(|last| section.content[*last].is_page_break()) {
            section.content.remove(last);
        }
    }
    document
        .sections
        .retain(|section| section.explicit || section.content.iter().any(Content::is_meaningful));
}
/// Word has a first page and even pages for the header and the footer together, and
/// one height and one distance for all pages of a section.
fn share_pages(section: &mut Section) {
    let has_first = section.stories().any(|story| story.first.is_some());
    let has_even = section.stories().any(|story| story.even.is_some());
    if !has_first && !has_even {
        return;
    }
    for story in [&mut section.header, &mut section.footer] {
        let mut other = story.clone();
        (other.first, other.even) = (None, None);
        let other = Box::new(other);
        if has_first {
            story.first.get_or_insert_with(|| other.clone());
        }
        if has_even {
            story.even.get_or_insert(other);
        }
        let stated = |name| {
            story
                .all()
                .filter_map(move |story| story.properties.get(name))
        };
        let height = stated("height")
            .max_by_key(|height| crate::drawings::length_in_drawing_units(Some(height)))
            .cloned();
        let distance = stated("distance").next().cloned();
        for (properties, _) in story.all_mut() {
            for (name, value) in [("height", &height), ("distance", &distance)] {
                if let Some(value) = value {
                    properties.insert(name.into(), value.clone());
                }
            }
        }
    }
}
fn check_body(call: &Call, span: Span) -> Result<(), Diagnostic> {
    if call.bodies.len() != 1
        || call
            .arguments
            .iter()
            .any(|argument| argument.name.is_none())
    {
        return Err(Diagnostic::new(
            span,
            format!("{} requires one body and named arguments", call.name),
        ));
    }
    Ok(())
}
pub(super) fn evaluate_story(
    call: &Call,
    span: Span,
    context: EvaluationContext<'_>,
    state: &mut EvaluationState<'_>,
) -> Result<(), Diagnostic> {
    check_body(call, span)?;
    let arguments = evaluate_named_arguments(&call.arguments, state)?;
    let (pages, properties) = story_properties(&call.name, arguments, span)?;
    let previous_story = state.story_declaration.replace(span.start + 1);
    let content = evaluate_body(&call.bodies[0], ContentMode::Block, context, state);
    state.story_declaration = previous_story;
    let content = content?;
    state.set_story(
        call.name == "header",
        pages,
        HeaderFooter {
            declaration_id: span.start + 1,
            properties,
            content,
            ..Default::default()
        },
    );
    Ok(())
}
pub(super) fn story_properties(
    directive: &str,
    arguments: std::collections::BTreeMap<String, super::expressions::EvaluatedArgument>,
    span: Span,
) -> Result<(StoryPages, Properties), Diagnostic> {
    for (name, argument) in &arguments {
        if !matches!(
            name.as_str(),
            "pages" | "properties" | "height" | "distance"
        ) {
            return Err(Diagnostic::new(
                argument.span,
                format!("unknown {directive} argument {name:?}"),
            ));
        }
    }
    let pages = match arguments.get("pages") {
        None => StoryPages::Other,
        Some(argument) => {
            let name = format!("{directive} pages");
            let value = argument.value.clone();
            match normalize_enum(value, argument.span, &name, &["first", "even"])? {
                Value::String(pages) if pages == "first" => StoryPages::First,
                _ => StoryPages::Even,
            }
        }
    };
    let mut properties = arguments
        .get("properties")
        .map(|argument| require_object(argument.value.clone(), argument.span, "properties"))
        .transpose()?
        .unwrap_or_default();
    for name in ["height", "distance"] {
        if let Some(argument) = arguments.get(name) {
            properties.insert(name.into(), argument.value.clone());
        }
        if let Some(value) = properties.get(name).cloned() {
            properties.insert(name.into(), normalize_measure(value, span, name)?);
        }
    }
    Ok((pages, properties))
}
pub(super) fn evaluate_section(
    call: &Call,
    span: Span,
    context: EvaluationContext<'_>,
    state: &mut EvaluationState<'_>,
) -> Result<Vec<Content>, Diagnostic> {
    check_body(call, span)?;
    state.declared_sections = true;
    let arguments = evaluate_named_arguments(&call.arguments, state)?;
    let mut properties: Properties = arguments
        .iter()
        .map(|(name, argument)| (name.clone(), argument.value.clone()))
        .collect();
    for name in crate::presentation::pages::PAGE_ARGUMENTS {
        if let Some(argument) = arguments.get(name) {
            let (value, span) = (argument.value.clone(), argument.span);
            let value = super::presentation::normalize(
                crate::model::ElementKind::Slide,
                name,
                value,
                span,
            )?;
            properties.insert(name.into(), value);
        }
    }
    for name in properties.keys() {
        super::configuration::reject_flat_property(name, span)?;
        if matches!(
            name.as_str(),
            "break"
                | "vertical_alignment"
                | "restart_page_numbering"
                | "page_number_start"
                | "page_number_format"
        ) || name.starts_with("section_")
            || name.starts_with("page_number_")
            || name.starts_with("page_numbering_")
        {
            return Err(Diagnostic::new(
                span,
                format!("{name} must be supplied in properties or page_numbering"),
            ));
        }
    }
    let mut section = Section {
        explicit: true,
        properties: properties.clone(),
        page: state.page.clone(),
        margin: state.margin.clone(),
        columns: state.columns.clone(),
        ..Default::default()
    };
    if properties.contains_key("background") {
        section.background_source_name = state.source_name().map(ToOwned::to_owned);
    }
    if let Some(argument) = arguments.get("body") {
        let value = normalize_boolean(argument.value.clone(), argument.span, "body")?;
        section.body = Some(value == Value::Boolean(true));
        section.properties.insert("body".into(), value);
    }
    if let Some(value) = properties.get("page") {
        section
            .page
            .extend(super::configuration::normalize_geometry(
                "page",
                value.clone(),
                span,
            )?);
    }
    if let Some(value) = properties.get("margin") {
        section
            .margin
            .extend(super::configuration::normalize_geometry(
                "margin",
                value.clone(),
                span,
            )?);
    }
    if let Some(value) = properties.get("columns") {
        super::configuration::apply_columns(&mut section.columns, value.clone(), span)?;
    }
    if let Some(value) = properties.get("properties") {
        section.section_properties = require_object(value.clone(), span, "properties")?;
        for (name, value) in &mut section.section_properties {
            *value = match name.as_str() {
                "break" => {
                    return Err(Diagnostic::new(
                        span,
                        "use properties.start instead of properties.break",
                    ));
                }
                "start" => normalize_enum(
                    value.clone(),
                    span,
                    "section start",
                    &[
                        "next_page",
                        "continuous",
                        "even_page",
                        "odd_page",
                        "next_column",
                    ],
                )?,
                "vertical_alignment" => {
                    let value = if value.to_text() == "both" {
                        Value::String("justified".into())
                    } else {
                        value.clone()
                    };
                    normalize_enum(
                        value,
                        span,
                        "vertical alignment",
                        &["top", "center", "bottom", "justified"],
                    )?
                }
                _ => value.clone(),
            };
        }
        section.start = section
            .section_properties
            .get("start")
            .map(Value::to_text)
            .unwrap_or_default();
    }
    if let Some(value) = properties.get("page_numbering") {
        section.page_numbering = require_object(value.clone(), span, "page_numbering")?;
        for (name, value) in &mut section.page_numbering {
            *value = match name.as_str() {
                "restart" => normalize_boolean(value.clone(), span, "page_numbering.restart")?,
                "start" => normalize_integer(value.clone(), span, "page_numbering.start", 0)?,
                "format" => Value::String(value.to_text()),
                _ => value.clone(),
            };
        }
    }
    state.captures.push(StoryCapture::default());
    let content = evaluate_body(&call.bodies[0], ContentMode::Block, context, state)?;
    let capture = state.captures.pop().unwrap();
    section.header = capture.header.resolve(&mut state.inherited.header);
    section.footer = capture.footer.resolve(&mut state.inherited.footer);
    section.content = content.clone();
    state.document.sections.push(section);
    state.new_implicit_section = true;
    Ok(content)
}
