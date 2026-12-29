//! Evaluated content, independent of output format and layout.

use crate::shared::Shared;
use std::collections::BTreeMap;

pub type Properties = BTreeMap<String, Value>;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    String(String),
    Number(f64),
    Boolean(bool),
    Nil,
    Object(Properties),
    Array(Vec<Value>),
    Color(String),
    Date(String),
    Length { value: f64, unit: Unit },
    Content(Vec<Content>),
    Element(Box<Element>),
}

impl Value {
    /// Textual representation used when a property explicitly requests coercion.
    pub fn to_text(&self) -> String {
        match self {
            Self::String(text) | Self::Color(text) | Self::Date(text) => text.clone(),
            Self::Number(number) => number.to_string(),
            Self::Boolean(boolean) => boolean.to_string(),
            Self::Nil => String::new(),
            Self::Content(content) => content.iter().map(Content::to_text).collect(),
            Self::Element(element) => element.children.iter().map(Content::to_text).collect(),
            Self::Length { value, unit } => format!("{value}{}", unit.as_text()),
            Self::Array(values) => values
                .iter()
                .map(Self::to_text)
                .collect::<Vec<_>>()
                .join(", "),
            Self::Object(fields) => format!(
                "{{{}}}",
                fields
                    .iter()
                    .map(|(name, value)| format!("{name}: {}", value.to_text()))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Point,
    Inch,
    Centimetre,
    Millimetre,
    Twip,
}

impl Unit {
    pub fn as_text(self) -> &'static str {
        match self {
            Self::Point => "pt",
            Self::Inch => "in",
            Self::Centimetre => "cm",
            Self::Millimetre => "mm",
            Self::Twip => "twip",
        }
    }

    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "pt" => Self::Point,
            "in" | "inch" => Self::Inch,
            "cm" => Self::Centimetre,
            "mm" => Self::Millimetre,
            "twip" => Self::Twip,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document {
    /// Authored document arguments, with later arguments replacing earlier ones.
    pub properties: Properties,
    /// Authored descriptive values, kept separate from layout configuration.
    pub metadata: Properties,
    /// Normalized geometry, merged by field across document declarations.
    pub page: Properties,
    pub margin: Properties,
    pub columns: ColumnConfiguration,
    /// Retained default_* and language arguments; output support is separate.
    pub defaults: Properties,
    pub content: Vec<Content>,
    /// Resolved imported sources in first-encounter order.
    pub imports: Vec<std::ffi::OsString>,
    /// The source whose directory the picture of the background is relative to.
    pub background_source_name: Option<std::ffi::OsString>,
    /// Authored layouts in stable order; replacement retains the original index.
    pub layouts: Vec<PresentationLayout>,
    /// What is noted of the document, outside all sections. No output prints it.
    pub notes: Vec<Content>,
    /// Resolved section snapshots; empty means one implicit document section.
    pub sections: Vec<Section>,
    pub fonts: BTreeMap<String, FontDeclaration>,
    pub styles: BTreeMap<String, StyleDeclaration>,
    /// Non-fatal evaluation diagnostics, kept separate from JSON inspection.
    pub warnings: Vec<crate::diagnostics::Diagnostic>,
    /// The time in seconds at which the document is rendered. Without one the
    /// effects of slide objects are ignored.
    pub time: Option<f64>,
}

/// A link's screen tip is its `tooltip`, or else its `title`, as a Markdown link
/// title is in HTML.
pub fn link_tooltip(attributes: &Properties) -> Option<String> {
    ["tooltip", "title"]
        .into_iter()
        .filter_map(|name| attributes.get(name))
        .map(Value::to_text)
        .find(|text| !text.trim().is_empty())
}

/// Style references ignore case and every character other than an ASCII letter or digit.
pub fn normalize_style_name(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

impl Document {
    /// Whether the text of the document flows through its pages, unless a
    /// section states otherwise.
    pub fn body(&self) -> bool {
        self.properties.get("body") != Some(&Value::Boolean(false))
    }
    /// An exact name takes precedence over a normalized match.
    pub fn find_style(&self, name: &str) -> Option<(&str, &StyleDeclaration)> {
        if let Some((identity, declaration)) = self.styles.get_key_value(name) {
            return Some((identity, declaration));
        }
        let normalized = normalize_style_name(name);
        if normalized.is_empty() {
            return None;
        }
        self.styles
            .iter()
            .find(|(identity, _)| normalize_style_name(identity) == normalized)
            .map(|(identity, declaration)| (identity.as_str(), declaration))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresentationLayout {
    pub source_name: Option<std::ffi::OsString>,
    pub name: String,
    pub based_on: String,
    pub properties: Properties,
    pub slots: Vec<PresentationLayoutSlot>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct PresentationLayoutSlot {
    pub name: String,
    /// Empty inherits the parent's kind, or becomes content for a new slot.
    pub kind: String,
    /// None inherits; Some(false) explicitly makes an inherited slot optional.
    pub required: Option<bool>,
    pub remove: bool,
    pub properties: Properties,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Section {
    pub explicit: bool,
    /// Whether text flows through the pages of the section and makes as many as
    /// it needs. Nothing inherits what the document states.
    pub body: Option<bool>,
    pub properties: Properties,
    pub section_properties: Properties,
    /// May be synthesized when returning from a continuous explicit section.
    pub start: String,
    pub page_numbering: Properties,
    pub page: Properties,
    pub margin: Properties,
    pub columns: ColumnConfiguration,
    pub header: HeaderFooter,
    pub footer: HeaderFooter,
    pub content: Vec<Content>,
    /// The source whose directory the picture of the background is relative to.
    pub background_source_name: Option<std::ffi::OsString>,
    /// What is noted of a section through which text flows. Those of a page
    /// without a body stand among its content.
    pub notes: Vec<Content>,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HeaderFooter {
    /// Identity of an authored story declaration, retained through inheritance.
    pub declaration_id: usize,
    pub properties: Properties,
    pub content: Vec<Content>,
    /// What the first page of the section shows in its place.
    pub first: Option<Box<HeaderFooter>>,
    /// What the pages with an even number show in its place.
    pub even: Option<Box<HeaderFooter>>,
}

impl HeaderFooter {
    /// What a page shows, which is the first of its section or has the number.
    pub fn on_page(&self, is_first: bool, number: usize) -> &Self {
        let first = self.first.as_deref().filter(|_| is_first);
        let even = self.even.as_deref().filter(|_| number.is_multiple_of(2));
        first.or(even).unwrap_or(self)
    }

    /// What the several pages show.
    pub fn all(&self) -> impl Iterator<Item = &Self> {
        let others = [self.first.as_deref(), self.even.as_deref()];
        std::iter::once(self).chain(others.into_iter().flatten())
    }

    pub fn all_mut(&mut self) -> impl Iterator<Item = (&mut Properties, &mut Vec<Content>)> {
        let others = [self.first.as_deref_mut(), self.even.as_deref_mut()];
        let others = others.into_iter().flatten();
        std::iter::once((&mut self.properties, &mut self.content))
            .chain(others.map(|other| (&mut other.properties, &mut other.content)))
    }
}

impl Section {
    /// The headers and the footers of all pages.
    pub fn stories(&self) -> impl Iterator<Item = &HeaderFooter> {
        self.header.all().chain(self.footer.all())
    }

    pub fn story_contents_mut(&mut self) -> impl Iterator<Item = &mut Vec<Content>> {
        let stories = self.header.all_mut().chain(self.footer.all_mut());
        stories.map(|(_, content)| content)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ColumnConfiguration {
    /// Parsed count, separate from its authored numeric or string property.
    pub count: Option<i64>,
    pub properties: Properties,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FontDeclaration {
    pub source_name: Option<std::ffi::OsString>,
    pub name: String,
    pub properties: Properties,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StyleDeclaration {
    pub name: String,
    pub kind: StyleKind,
    pub properties: Properties,
    pub span: crate::diagnostics::Span,
    pub source_location: Option<crate::diagnostics::SourceLocation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyleKind {
    Paragraph,
    Character,
    Table,
}

impl StyleKind {
    pub fn as_text(self) -> &'static str {
        match self {
            Self::Paragraph => "paragraph",
            Self::Character => "character",
            Self::Table => "table",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    Text(String),
    Element(Shared<Element>),
}

#[derive(Debug, Clone)]
pub struct Element {
    /// Logical source owning resource references; omitted from authored JSON.
    pub source_name: Option<std::ffi::OsString>,
    /// Diagnostic provenance; excluded from authored JSON and content equality.
    pub source_location: Option<crate::diagnostics::SourceLocation>,
    pub kind: ElementKind,
    pub attributes: Properties,
    pub children: Vec<Content>,
}

impl PartialEq for Element {
    fn eq(&self, other: &Self) -> bool {
        self.source_name == other.source_name
            && self.kind == other.kind
            && self.attributes == other.attributes
            && self.children == other.children
    }
}

impl Element {
    /// Whether this element is what is sought, or one within it is. What alters elements asks
    /// first, since an element that is altered no longer shares its value.
    pub(crate) fn holds(&self, is_sought: &impl Fn(&Self) -> bool) -> bool {
        is_sought(self)
            || self
                .children
                .iter()
                .any(|child| matches!(child, Content::Element(element) if element.holds(is_sought)))
    }
}

impl From<Element> for Content {
    fn from(element: Element) -> Self {
        Self::Element(element.into())
    }
}

impl Content {
    pub fn to_text(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Element(element) => element.children.iter().map(Self::to_text).collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementKind {
    Paragraph,
    Heading,
    Span,
    Link,
    Image,
    Shape,
    Chart,
    Slide,
    Box,
    Line,
    Group,
    Table,
    Row,
    Cell,
    Strong,
    Emphasis,
    Underline,
    Strike,
    Highlight,
    SmallCaps,
    Subscript,
    Superscript,
    Code,
    Raw,
    DefinitionList,
    Term,
    Definition,
    Footnote,
    Endnote,
    PageNumber,
    Math,
    Checkbox,
    Field,
    Comment,
    Bookmark,
    Label,
    Reference,
    Figure,
    Caption,
    LineBreak,
    Tab,
    Break,
    Divider,
    /// The headings of the document with their pages.
    Contents,
    /// What is said while a page without a body is shown.
    Notes,
    List,
    OrderedList,
    ListItem,
    Blockquote,
}

impl ElementKind {
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        [
            Self::Paragraph,
            Self::Heading,
            Self::Span,
            Self::Link,
            Self::Image,
            Self::Shape,
            Self::Chart,
            Self::Slide,
            Self::Box,
            Self::Line,
            Self::Group,
            Self::Table,
            Self::Row,
            Self::Cell,
            Self::Strong,
            Self::Emphasis,
            Self::Underline,
            Self::Strike,
            Self::Highlight,
            Self::SmallCaps,
            Self::Subscript,
            Self::Superscript,
            Self::Code,
            Self::Raw,
            Self::DefinitionList,
            Self::Term,
            Self::Definition,
            Self::Footnote,
            Self::Endnote,
            Self::PageNumber,
            Self::Math,
            Self::Checkbox,
            Self::Field,
            Self::Comment,
            Self::Bookmark,
            Self::Label,
            Self::Reference,
            Self::Figure,
            Self::Caption,
            Self::LineBreak,
            Self::Tab,
            Self::Break,
            Self::Divider,
            Self::Contents,
            Self::Notes,
            Self::List,
            Self::OrderedList,
            Self::ListItem,
            Self::Blockquote,
        ]
        .into_iter()
        .find(|kind| kind.as_text() == name)
    }

    pub fn as_text(self) -> &'static str {
        match self {
            Self::Paragraph => "paragraph",
            Self::Heading => "heading",
            Self::Span => "span",
            Self::Link => "link",
            Self::Image => "image",
            Self::Shape => "shape",
            Self::Chart => "chart",
            Self::Slide => "slide",
            Self::Box => "box",
            Self::Line => "line",
            Self::Group => "group",
            Self::Table => "table",
            Self::Row => "row",
            Self::Cell => "cell",
            Self::Strong => "strong",
            Self::Emphasis => "emphasis",
            Self::Underline => "underline",
            Self::Strike => "strike",
            Self::Highlight => "highlight",
            Self::SmallCaps => "small_caps",
            Self::Subscript => "subscript",
            Self::Superscript => "superscript",
            Self::Code => "code",
            Self::Raw => "raw",
            Self::DefinitionList => "definition_list",
            Self::Term => "term",
            Self::Definition => "definition",
            Self::Bookmark => "bookmark",
            Self::Label => "label",
            Self::Reference => "ref",
            Self::Figure => "figure",
            Self::Caption => "caption",
            Self::Footnote => "footnote",
            Self::Endnote => "endnote",
            Self::PageNumber => "page_number",
            Self::Math => "math",
            Self::Checkbox => "checkbox",
            Self::Field => "field",
            Self::Comment => "comment",
            Self::Contents => "contents",
            Self::LineBreak => "line_break",
            Self::Tab => "tab",
            Self::Break => "break",
            Self::Divider => "divider",
            Self::Notes => "notes",
            Self::List => "list",
            Self::OrderedList => "ordered_list",
            Self::ListItem => "list_item",
            Self::Blockquote => "blockquote",
        }
    }

    pub fn is_table_part(self) -> bool {
        matches!(self, Self::Row | Self::Cell)
    }

    pub fn is_block(self) -> bool {
        !matches!(
            self,
            Self::Row
                | Self::Cell
                | Self::Link
                | Self::Span
                | Self::Strong
                | Self::Emphasis
                | Self::Underline
                | Self::Strike
                | Self::Highlight
                | Self::SmallCaps
                | Self::Subscript
                | Self::Superscript
                | Self::Code
                | Self::Bookmark
                | Self::Label
                | Self::Reference
                | Self::Footnote
                | Self::Endnote
                | Self::PageNumber
                | Self::Math
                | Self::Checkbox
                | Self::Field
                | Self::Comment
                | Self::LineBreak
                | Self::Tab
        )
    }
}

impl Content {
    /// Whether the node begins a new page.
    pub(crate) fn is_page_break(&self) -> bool {
        matches!(self, Self::Element(element)
            if element.kind == ElementKind::Break
                && !matches!(element.attributes.get("type").map(Value::to_text).as_deref(), Some("column" | "line")))
    }
    /// Whether the node is more than space between others.
    pub(crate) fn is_meaningful(&self) -> bool {
        !matches!(self, Self::Text(text) if text.trim().is_empty())
    }
}

/// Wrap consecutive inline nodes in paragraphs while retaining existing blocks.
pub(crate) fn wrap_block_content(content: &[Content]) -> Vec<Content> {
    let mut result = Vec::new();
    let mut inline = Vec::new();
    for node in content {
        if matches!(node, Content::Element(element) if element.is_block()) {
            if !inline.is_empty() {
                result.push(Content::Element(
                    Element {
                        source_name: None,
                        source_location: None,
                        kind: ElementKind::Paragraph,
                        attributes: Properties::new(),
                        children: std::mem::take(&mut inline),
                    }
                    .into(),
                ));
            }
            result.push(node.clone());
        } else {
            inline.push(node.clone());
        }
    }
    if !inline.is_empty() {
        result.push(Content::Element(
            Element {
                source_name: None,
                source_location: None,
                kind: ElementKind::Paragraph,
                attributes: Properties::new(),
                children: inline,
            }
            .into(),
        ));
    }
    result
}

impl Element {
    /// Some content kinds select their flow category through normalized attributes.
    pub fn is_block(&self) -> bool {
        if self.kind == ElementKind::Math {
            crate::properties::text(&self.attributes, "display") == "block"
        } else {
            self.kind.is_block()
        }
    }
}
