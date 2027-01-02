//! Native text geometry shared by output painters.

mod around;
mod blocks;
pub(crate) mod border_lines;
mod captions;
pub(crate) mod charts;
mod columns;
mod decorations;
mod dividers;
mod document;
pub(crate) mod drawing_text;
pub(crate) mod drawings;
pub(crate) mod fields;
pub(crate) mod lists;
mod notes;
mod numbering;
pub(crate) use numbering::HeadingNumbers;
pub(crate) mod overflow;
pub(crate) mod presentation;
mod reductions;
pub(crate) mod references;
mod sections;
mod signs;
mod slide_lines;
mod spacing;
pub(crate) mod stories;
mod structure;
mod tables;
mod tolerances;
pub use decorations::{DecorationKind, HighlightRectangle, TextDecoration, Wave};
pub(crate) use structure::{ItemPlace, Meaning, Outline, TableParts};
pub use structure::{Part, Role};
mod flow;
mod page;
mod page_alignment;
pub use document::plan_document_text;
pub use page::{DocumentTextPlan, PlacedTextLine, TextPage};
mod geometry;
mod images;
mod inline;
pub(crate) use document::plan_document_with_images;
pub use images::PositionedImage;
mod lines;
mod memory;
mod widows;
pub use flow::{
    FlowAdvance, FlowArea, FlowCursor, FlowOptions, FlowStep, LinePlacement, ParagraphFlow,
    plan_paragraph_flow,
};
pub use geometry::PageGeometry;
pub use widows::minimum_start_height;
mod style_values;
pub(crate) mod styles;
pub(crate) use dividers::Divider;
pub use inline::resolve_inline;
pub(crate) use slide_lines::share_above as slide_share_above;
pub use styles::{BorderSide, LayoutStyleResolver, ParagraphBorders, ParagraphStyle};
pub(crate) use styles::{SLIDE_LINE_HEIGHT, tab_interval};
pub(crate) use tables::column_widths as table_column_widths;
mod painting;
mod paragraphs;
pub use crate::text_effects::{Capitalization, TextShadow};
pub use painting::{
    Gradient, GradientArea, LineCap, ListMarker, ListMarkerKind, PageOperation, PaintedPath,
    PathPaint, PathStroke, Rule, RuleRole,
};
mod placement;
mod wrapping;

pub use crate::drawings::line_course;
pub use crate::drawings::wrap::outline;
pub use crate::math::typesetting::{Formula, FormulaGlyph, FormulaRule};
use crate::{
    measurement::{FontSelection, FontVariant, MeasurementError, MeasurementStyle, Spacing},
    shared::Shared,
};
pub use lines::plan_text;
pub use memory::LayoutMemory;
pub use paragraphs::{LineFrame, ParagraphText, plan_paragraph_text};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub measurement: MeasurementStyle,
    /// The size is that of the deck, and neither the text nor its frame states it.
    pub implicit_size: bool,
    pub word_line_height: Option<f64>,
    /// The depth below the baseline that Word gives a single line, as a
    /// multiple of the font size.
    pub word_line_descent: Option<f64>,
    pub color: String,
    pub highlight: Option<String>,
    pub underline: bool,
    pub underline_style: String,
    pub underline_color: String,
    pub subscript: bool,
    pub strike: bool,
    pub double_strike: bool,
    pub small_caps: bool,
    pub superscript: bool,
    /// The distance of the baseline of a script above that of its line, negative
    /// below it.
    pub rise: f64,
    pub code: bool,
    pub spacing: Spacing,
    pub capitalization: Capitalization,
    /// The opacity from 0 to 255.
    pub alpha: u8,
    pub shadow: Option<TextShadow>,
    /// The size in points that the text states, where it is drawn at a lesser size as
    /// a script or in small capitals.
    pub stated_size: Option<f64>,
    /// The text is the bullet or the number of a list item of a drawing.
    pub list_marker: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            measurement: MeasurementStyle {
                font: "Helvetica".into(),
                size_points: 11.0,
                variant: FontVariant::Regular,
            },
            implicit_size: false,
            word_line_height: None,
            word_line_descent: None,
            color: "111827".into(),
            highlight: None,
            underline: false,
            underline_style: String::new(),
            underline_color: String::new(),
            subscript: false,
            strike: false,
            double_strike: false,
            small_caps: false,
            superscript: false,
            rise: 0.0,
            code: false,
            spacing: Spacing::default(),
            capitalization: Capitalization::default(),
            alpha: 255,
            shadow: None,
            stated_size: None,
            list_marker: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurrentPageField {
    pub identifier: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextRun {
    pub text: String,
    pub style: Shared<TextStyle>,
    pub preserve_space: bool,
    pub synthetic_tab: bool,
    /// Invisible spacing used by generated numbering separators.
    pub fixed_advance: Option<f64>,
    pub link: Option<String>,
    /// The screen tip of a link, shown on hover and read by assistive software.
    pub tooltip: Option<String>,
    pub internal_target: Option<String>,
    pub anchors: Vec<String>,
    pub current_page_field: Option<CurrentPageField>,
    pub footnote_number: Option<usize>,
    /// Retains editable mathematics; line layout typesets it when a math font
    /// is available, and otherwise measures its source text.
    pub math: Option<Shared<crate::model::Element>>,
    pub formula: Option<std::sync::Arc<Formula>>,
    /// The state of a checkbox, which the run draws in place of its text.
    pub checkbox: Option<bool>,
    /// A picture within the text, which the layout loads from its element.
    pub image: Option<Shared<crate::model::Element>>,
    pub picture: Option<std::sync::Arc<LinePicture>>,
    /// The width of each mark of a text that leads to a tab stop.
    pub leader: Option<f64>,
}

/// A picture that stands on the baseline of a line of text.
#[derive(Debug, Clone, PartialEq)]
pub struct LinePicture {
    pub width: f64,
    pub height: f64,
    /// What draws the picture, from its upper left corner at zero.
    pub operations: Vec<PageOperation>,
}

impl TextRun {
    pub fn new(text: impl Into<String>, style: impl Into<Shared<TextStyle>>) -> Self {
        Self {
            text: text.into(),
            style: style.into(),
            preserve_space: false,
            synthetic_tab: false,
            fixed_advance: None,
            link: None,
            tooltip: None,
            internal_target: None,
            anchors: Vec::new(),
            current_page_field: None,
            footnote_number: None,
            math: None,
            formula: None,
            checkbox: None,
            image: None,
            picture: None,
            leader: None,
        }
    }
    fn with_text(&self, text: &str) -> Self {
        Self {
            text: text.into(),
            ..self.clone()
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Alignment {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineSpacing {
    Multiple(f64),
    Exact(f64),
    AtLeast(f64),
}

impl Default for LineSpacing {
    fn default() -> Self {
        Self::Multiple(1.15)
    }
}

impl TextStyle {
    /// Returns the size that the text states, by which Word measures its line.
    pub(crate) fn full_size(&self) -> f64 {
        self.stated_size.unwrap_or(self.measurement.size_points)
    }
    pub(crate) fn is_script(&self) -> bool {
        self.superscript || self.subscript
    }

    /// Returns the depth of a single Word line below its baseline. A font
    /// without a measured depth takes that of Helvetica, in proportion to its
    /// line height.
    pub(crate) fn word_descent(&self) -> f64 {
        let size = self.full_size();
        match (self.word_line_descent, self.word_line_height) {
            (Some(descent), _) if descent >= 0.0 => size * descent,
            (_, Some(scale)) if scale > 0.0 => size * scale * styles::DESCENT_SHARE,
            _ => size * 1.18 * 1.02 * styles::DESCENT_SHARE,
        }
    }

    /// Returns the rise of a single Word line above its baseline, which
    /// includes the line gap of the font.
    pub(crate) fn word_ascent(&self) -> f64 {
        LineSpacing::Multiple(1.0).height(self) - self.word_descent()
    }
}

impl LineSpacing {
    pub(crate) fn height(self, style: &TextStyle) -> f64 {
        let size = style.full_size();
        match self {
            Self::Multiple(multiple) => match style.word_line_height {
                Some(scale) if scale > 0.0 => size * scale * multiple,
                _ => size * 1.18 * multiple * 1.02,
            },
            Self::Exact(points) => points,
            Self::AtLeast(points) => points.max(Self::Multiple(1.0).height(style)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TabAlignment {
    Left,
    Center,
    Right,
    Decimal,
}

/// Positions are measured from the text column, not the indented line frame.
#[derive(Debug, Clone, PartialEq)]
pub struct TabStop {
    pub position: f64,
    pub alignment: TabAlignment,
    pub leader: Option<char>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LineOptions {
    pub width: f64,
    pub first_indent: f64,
    pub alignment: Alignment,
    pub base_style: Shared<TextStyle>,
    pub base_line_height: Option<f64>,
    pub spacing: LineSpacing,
    pub layout_kerning: bool,
    pub no_wrap: bool,
    /// None keeps the fixed-width tab of drawing text.
    pub tab_stops: Option<Vec<TabStop>>,
    /// The left indent: the line frame's offset from the text column.
    pub tab_origin: f64,
    /// The distance between the tab stops behind the stated ones.
    pub tab_interval: f64,
    /// Places an exact line's baseline as Word does rather than as PowerPoint does.
    pub word_exact_baseline: bool,
    /// Places a baseline a whole number of points below its line, as PowerPoint does.
    pub whole_point_baseline: bool,
    /// The font of the mark that ends a line of a slide. It has the size of the
    /// text before it, and shares in the height of the line.
    pub mark_font: Option<String>,
    /// The frames of the first lines, where objects beside the text narrow them. Each is measured
    /// from the left indent.
    pub pieces: Vec<LineFrame>,
}

impl LineOptions {
    /// The frame of a line, measured from the left indent.
    pub(crate) fn frame(&self, line: usize) -> LineFrame {
        self.pieces.get(line).copied().unwrap_or_else(|| {
            let x = if line == 0 { self.first_indent } else { 0.0 };
            LineFrame {
                x,
                width: (self.width - x).max(1.0),
            }
        })
    }
}

impl Default for LineOptions {
    fn default() -> Self {
        Self {
            width: 468.0,
            first_indent: 0.0,
            alignment: Alignment::Left,
            base_style: Shared::default(),
            base_line_height: None,
            spacing: LineSpacing::default(),
            layout_kerning: false,
            no_wrap: false,
            tab_stops: None,
            tab_origin: 0.0,
            tab_interval: styles::TAB_INTERVAL,
            word_exact_baseline: false,
            whole_point_baseline: false,
            mark_font: None,
            pieces: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineBreak {
    Final,
    Soft,
    Hard,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextFragment {
    pub text: String,
    pub x: f64,
    pub baseline: f64,
    pub top: f64,
    pub height: f64,
    pub width: f64,
    pub advance: f64,
    /// How the letters follow each other, in the painters as in the layout.
    pub spacing: Spacing,
    pub style: Shared<TextStyle>,
    pub font: Shared<FontSelection>,
    pub missing_codepoints: Vec<char>,
    pub link: Option<String>,
    pub tooltip: Option<String>,
    pub internal_target: Option<String>,
    pub anchors: Vec<String>,
    pub current_page_field: Option<CurrentPageField>,
    pub footnote_number: Option<usize>,
    /// A typeset equation, painted in place of the fragment's text, which
    /// holds the equation's characters for text extraction.
    pub formula: Option<std::sync::Arc<Formula>>,
    /// The state of a checkbox, painted in place of the fragment's text.
    pub checkbox: Option<bool>,
    /// A picture on the baseline, painted in place of the fragment's text.
    pub picture: Option<std::sync::Arc<LinePicture>>,
    /// The width of each mark of a text that leads to a tab stop.
    pub leader: Option<f64>,
}

impl TextFragment {
    /// Returns the outline stroke width that emboldens a fragment whose font
    /// file has no bold weight, as Word and PowerPoint embolden it.
    pub fn synthetic_bold(&self) -> Option<f64> {
        if !styles::emphasis(self.style.measurement.variant).0 {
            return None;
        }
        let bytes = self.font.bytes.as_ref()?;
        let face = ttf_parser::Face::parse(bytes, 0).ok()?;
        (face.weight().to_number() < 600).then_some(self.style.measurement.size_points * 0.04)
    }

    /// Returns the vertical positions of the highest and of the lowest point of the
    /// fragment's glyph outlines, or nothing for a fragment without a visible
    /// glyph. An equation reaches its ascent and its descent. A glyph whose
    /// outline cannot be read is taken to reach the baseline only, so that a part
    /// which the text may not use is never reported as cut off.
    pub(crate) fn outline(&self) -> Option<[f64; 2]> {
        if self.text.trim().is_empty() {
            return None;
        }
        if self.formula.is_some() {
            return Some([self.top, self.top + self.height]);
        }
        let mut reach = [self.baseline; 2];
        let Some(face) = self
            .font
            .bytes
            .as_ref()
            .and_then(|bytes| ttf_parser::Face::parse(bytes, 0).ok())
        else {
            return Some(reach);
        };
        let scale = self.style.measurement.size_points / f64::from(face.units_per_em());
        for character in self.text.chars() {
            if let Some(bounds) = face
                .glyph_index(character)
                .and_then(|glyph| face.glyph_bounding_box(glyph))
            {
                reach[0] = reach[0].min(self.baseline - f64::from(bounds.y_max) * scale);
                reach[1] = reach[1].max(self.baseline - f64::from(bounds.y_min) * scale);
            }
        }
        Some(reach)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextLine {
    pub x: f64,
    pub baseline: f64,
    pub height: f64,
    /// The space at the foot of the line that a page or column need not hold:
    /// the space that a line multiple above one adds beneath the descender in
    /// a Word document. The line fits wherever the rest of its height fits.
    pub trailing_space: f64,
    pub width: f64,
    pub line_break: LineBreak,
    pub fragments: Vec<TextFragment>,
    /// Where the text goes on beyond each object that parts the line.
    pub further_pieces: Vec<f64>,
    pub highlights: Vec<HighlightRectangle>,
    pub decorations: Vec<TextDecoration>,
}
impl TextLine {
    /// Whether the line holds nothing that is seen or clicked.
    pub(crate) fn is_blank(&self) -> bool {
        self.fragments.is_empty()
    }
    pub(crate) fn translate(&mut self, horizontal: f64, vertical: f64) {
        self.x += horizontal;
        self.baseline += vertical;
        for fragment in &mut self.fragments {
            fragment.x += horizontal;
            fragment.baseline += vertical;
            fragment.top += vertical;
        }
        for start in &mut self.further_pieces {
            *start += horizontal;
        }
        for highlight in &mut self.highlights {
            highlight.x += horizontal;
            highlight.top += vertical;
        }
        for decoration in &mut self.decorations {
            decoration.start += horizontal;
            decoration.end += horizontal;
            decoration.y += vertical;
        }
    }
}

#[derive(Debug)]
pub enum LayoutError {
    Unsupported(String),
    InvalidGeometry(&'static str),
    Measurement(MeasurementError),
}

impl fmt::Display for LayoutError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(message) => formatter.write_str(message),
            Self::InvalidGeometry(message) => formatter.write_str(message),
            Self::Measurement(error) => error.fmt(formatter),
        }
    }
}
impl std::error::Error for LayoutError {}
impl From<MeasurementError> for LayoutError {
    fn from(error: MeasurementError) -> Self {
        Self::Measurement(error)
    }
}
