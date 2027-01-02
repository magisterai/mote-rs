use super::{LineSpacing, TabAlignment, TabStop, TextStyle, style_values as values};
use crate::{
    formatting::StyleResolver,
    measurement::FontVariant,
    model::{
        Document, Element, ElementKind, Properties, StyleDeclaration, StyleKind, Value,
        normalize_style_name,
    },
    shared::Shared,
};
use std::hash::{Hash, Hasher};

#[derive(Debug, Clone, PartialEq)]
pub struct BorderSide {
    /// The style of Word, such as `single` or `dashed`.
    pub style: String,
    /// The width of one line of the border.
    pub width: f64,
    pub space: f64,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParagraphBorders {
    pub top: Option<BorderSide>,
    pub right: Option<BorderSide>,
    pub bottom: Option<BorderSide>,
    pub left: Option<BorderSide>,
    /// The line between the paragraph and a neighbour with the same borders.
    pub between: Option<BorderSide>,
    /// The part of the space before the paragraph that lies below the line between it
    /// and the one above.
    pub space_below_between: f64,
}

/// Effective native paragraph properties. Pagination requests remain unplaced.
#[derive(Debug, Clone, PartialEq)]
pub struct ParagraphStyle {
    pub text: Shared<TextStyle>,
    pub alignment: String,
    pub spacing_before: f64,
    pub spacing_after: f64,
    pub keep_with_next: bool,
    pub keep_together: bool,
    pub page_break_before: bool,
    pub widow_control: bool,
    pub line_height: f64,
    pub line_spacing: LineSpacing,
    pub line_multiplier: f64,
    pub indent_left: f64,
    pub indent_right: f64,
    pub first_line: f64,
    pub fill: Option<String>,
    pub tab_stops: Vec<TabStop>,
    /// The distance between the stops behind the stated ones.
    pub tab_interval: f64,
    /// Word places the baseline of an exact line at four fifths of its height.
    pub word_exact_baseline: bool,
    /// PowerPoint places a baseline a whole number of points below its line.
    pub whole_point_baseline: bool,
    /// The font of the paragraph mark on a slide.
    pub mark_font: Option<String>,
}
/// The distance between the usual tab stops of a document that states none.
pub(super) const TAB_INTERVAL: f64 = 36.0;

/// The distance between the usual tab stops of a document, in points.
pub(crate) fn tab_interval(document: &Document) -> f64 {
    let stated = document.defaults.get("default_tab");
    stated.and_then(values::points).unwrap_or(TAB_INTERVAL)
}

impl Default for ParagraphStyle {
    fn default() -> Self {
        Self {
            text: Shared::default(),
            alignment: String::new(),
            spacing_before: 0.0,
            spacing_after: 8.0,
            keep_with_next: false,
            keep_together: false,
            page_break_before: false,
            widow_control: true,
            line_height: 0.0,
            line_spacing: LineSpacing::default(),
            line_multiplier: 1.15,
            indent_left: 0.0,
            indent_right: 0.0,
            first_line: 0.0,
            fill: None,
            tab_stops: Vec::new(),
            tab_interval: TAB_INTERVAL,
            word_exact_baseline: false,
            whole_point_baseline: false,
            mark_font: None,
        }
    }
}

pub struct LayoutStyleResolver<'document> {
    pub(crate) document: &'document Document,
    declarations: StyleResolver<'document>,
    /// Whether the text belongs to a Word document rather than to DrawingML,
    /// which neither takes Word's line heights nor its automatic colour.
    pub(super) word_document: bool,
    /// Whether the text lies in a shape of a Word document, whose lists have the
    /// places of those in the text of the document.
    pub(crate) shape_of_document: bool,
    /// Whether the text of the document runs about some of its objects.
    pub(super) runs_about_objects: bool,
    /// The color that the theme of a deck gives the links of its slides.
    pub(crate) slide_link: Option<String>,
    /// Single line heights of the named font files, as multiples of the size.
    font_line_heights: std::collections::BTreeMap<String, (f64, f64)>,
    pub(super) anchors: crate::references::Catalog,
    pub(super) reference_pages: std::collections::BTreeMap<String, usize>,
    fingerprint: std::cell::OnceCell<u64>,
}
impl<'document> LayoutStyleResolver<'document> {
    pub fn new(document: &'document Document) -> Self {
        Self {
            document,
            declarations: StyleResolver::new(document),
            word_document: true,
            shape_of_document: false,
            runs_about_objects: false,
            slide_link: None,
            font_line_heights: Default::default(),
            anchors: crate::references::Catalog::build(document),
            reference_pages: Default::default(),
            fingerprint: Default::default(),
        }
    }
    pub(crate) fn for_drawing_text(document: &'document Document) -> Self {
        // DrawingML line spacing does not use document font calibrations.
        Self {
            word_document: false,
            ..Self::new(document)
        }
    }
    pub(crate) fn for_shape_of_document(document: &'document Document) -> Self {
        Self {
            shape_of_document: true,
            ..Self::for_drawing_text(document)
        }
    }
    pub fn default_text(&self) -> TextStyle {
        let mut style = TextStyle::default();
        if self.word_document || self.shape_of_document {
            // Word draws text without a colour in its automatic black.
            style.color = "000000".into();
        }
        if let Some(size) = self
            .document
            .defaults
            .get("default_size")
            .or_else(|| self.document.defaults.get("size"))
            .and_then(values::points)
        {
            style.measurement.size_points = size;
            style.implicit_size = false;
        }
        let font = values::text(&self.document.defaults, "default_font");
        if !font.is_empty() {
            self.apply_font(&mut style, &font);
        } else if self.word_document {
            self.apply_word_line_metrics(&mut style);
        }
        style
    }
    pub(super) fn border_color(&self, element: &Element) -> Option<String> {
        fn direct(properties: &Properties) -> Option<String> {
            let Value::Object(border) = properties.get("border")? else {
                return None;
            };
            for name in ["all", "bottom"] {
                if let Some(Value::Object(side)) = border.get(name)
                    && let Some(color) = values::color(side, "color")
                {
                    return Some(color);
                }
            }
            None
        }
        let name = self.paragraph_style_name(element);
        direct(&element.attributes).or_else(|| {
            if self.find_declaration(&name).is_some() {
                direct(&self.declarations.resolve_style(&name).paragraph)
            } else if normalize_style_name(&name) == "horizontalrule" {
                Some("D1D5DB".into())
            } else {
                None
            }
        })
    }
    pub(super) fn borders(&self, element: &Element) -> ParagraphBorders {
        let mut borders = ParagraphBorders::default();
        let name = self.paragraph_style_name(element);
        if self.find_declaration(&name).is_some() {
            apply_borders(
                &mut borders,
                self.declarations
                    .resolve_style(&name)
                    .paragraph
                    .get("border"),
            );
        } else if normalize_style_name(&name) == "horizontalrule" {
            borders.bottom = Some(BorderSide {
                style: "single".into(),
                width: DEFAULT_BORDER_WIDTH,
                space: 0.0,
                color: "D1D5DB".into(),
            });
        }
        apply_borders(&mut borders, element.attributes.get("border"));
        borders
    }
    /// Stands for all that a text takes from the document beside its own content.
    pub(super) fn fingerprint(&self) -> u64 {
        *self.fingerprint.get_or_init(|| {
            crate::fingerprint::of(|state| {
                crate::fingerprint::declarations(self.document, state);
                self.word_document.hash(state);
                self.shape_of_document.hash(state);
                self.slide_link.hash(state);
                for (family, (height, descent)) in &self.font_line_heights {
                    (family, height.to_bits(), descent.to_bits()).hash(state);
                }
            })
        })
    }
    /// Enters what a reference shows of its target.
    pub(super) fn enter_references(&self, state: &mut impl Hasher) {
        for (name, anchor) in &self.anchors.anchors {
            (name, &anchor.title, &anchor.number, anchor.explicit_number).hash(state);
        }
        self.reference_pages.hash(state);
    }
    fn paragraph_style_name(&self, element: &Element) -> String {
        let name = values::text(&element.attributes, "style");
        if !name.is_empty() {
            return name;
        }
        if element.kind == ElementKind::Heading {
            format!(
                "Heading{}",
                element
                    .attributes
                    .get("level")
                    .and_then(values::number)
                    .unwrap_or(1.0)
                    .clamp(1.0, 6.0) as usize
            )
        } else {
            "Normal".into()
        }
    }
    pub(super) fn document(&self) -> &Document {
        self.document
    }
    /// The style of a paragraph that states nothing, which is also that of the
    /// paragraph that Word has around a picture or a chart.
    pub(super) fn plain_paragraph(&self) -> ParagraphStyle {
        self.paragraph(&Element {
            source_name: None,
            source_location: None,
            kind: ElementKind::Paragraph,
            attributes: Properties::new(),
            children: Vec::new(),
        })
    }
    pub fn paragraph(&self, element: &Element) -> ParagraphStyle {
        let mut style = ParagraphStyle {
            text: self.default_text().into(),
            word_exact_baseline: self.word_document,
            whole_point_baseline: !self.word_document,
            tab_interval: tab_interval(self.document),
            ..Default::default()
        };
        let explicit = values::text(&element.attributes, "style");
        if element.kind == ElementKind::Heading && explicit.is_empty() {
            let level = element
                .attributes
                .get("level")
                .and_then(values::number)
                .unwrap_or(1.0)
                .clamp(1.0, 6.0) as usize;
            self.apply_named_paragraph(&mut style, &format!("Heading{level}"));
        } else if !explicit.is_empty() {
            self.apply_named_paragraph(&mut style, &explicit);
        } else if let Some(declaration) = self.find_declaration("Normal")
            && declaration.kind == StyleKind::Paragraph
        {
            self.apply_named_paragraph(&mut style, &declaration.name);
        }
        // The fill of a paragraph lies behind its frame and is no highlight of its text.
        let highlight = values::color(&element.attributes, "highlight");
        let highlight = highlight.or(style.text.highlight.take());
        self.apply_run(&mut style.text, &element.attributes);
        style.text.highlight = highlight;
        self.apply_paragraph(&mut style, &element.attributes);
        if let Some(fill) = values::color(&element.attributes, "fill") {
            style.fill = Some(fill);
        }
        if style.line_height == 0.0 {
            style.line_height = style.line_spacing.height(&style.text);
        }
        style
    }
    pub(crate) fn drawing_paragraph(
        &self,
        inherited: &Shared<TextStyle>,
        properties: &Properties,
        implicit: &str,
    ) -> ParagraphStyle {
        let mut style = ParagraphStyle {
            text: inherited.clone(),
            spacing_after: 0.0,
            line_spacing: LineSpacing::Multiple(1.0),
            line_multiplier: 1.0,
            whole_point_baseline: !self.word_document,
            tab_interval: tab_interval(self.document),
            ..Default::default()
        };
        let explicit = values::text(properties, "style");
        let is_declared = |name: &str| self.find_declaration(name).is_some();
        if !explicit.is_empty() && (is_declared(&explicit) || !self.shape_of_document) {
            self.apply_named_paragraph(&mut style, &explicit);
        } else if is_declared(implicit) && explicit.is_empty() {
            self.apply_named_paragraph(&mut style, implicit);
        } else if self.shape_of_document {
            // Of a style that is supplied, the shape takes all but the space around the lines.
            let name = [&*explicit, implicit][usize::from(explicit.is_empty())];
            self.apply_named_paragraph(&mut style, name);
            (style.spacing_before, style.spacing_after) = (0.0, 0.0);
            style.line_spacing = LineSpacing::Multiple(1.0);
            (style.line_multiplier, style.line_height) = (1.0, 0.0);
        }
        self.apply_run(&mut style.text, properties);
        self.apply_paragraph(&mut style, properties);
        if !self.word_document {
            // PowerPoint knows no leader.
            for stop in &mut style.tab_stops {
                stop.leader = None;
            }
        }
        if style.line_height == 0.0 {
            style.line_height = style.line_spacing.height(&style.text);
        }
        style
    }
    /// Gives a paragraph that holds an empty span alone the height of the text that the span
    /// would hold.
    pub(crate) fn hold_empty_span(
        &self,
        style: &mut ParagraphStyle,
        content: &[crate::model::Content],
    ) {
        if let Some(span) = crate::formatting::lone_empty_span(content) {
            style.text = self.inline(span, &style.text);
            style.line_height = style.line_spacing.height(&style.text);
        }
    }
    pub fn inline(&self, element: &Element, inherited: &Shared<TextStyle>) -> Shared<TextStyle> {
        let mut style = inherited.clone();
        let (mut bold, mut italic) = emphasis(style.measurement.variant);
        match element.kind {
            ElementKind::Strong => bold = true,
            ElementKind::Emphasis => italic = true,
            ElementKind::Underline => {
                style.underline = true;
                style.underline_style = values::text(&element.attributes, "style");
                style.underline_color =
                    values::parse_color(&values::text(&element.attributes, "color"))
                        .unwrap_or_default();
            }
            ElementKind::Strike => {
                style.strike = true;
                style.double_strike = values::text(&element.attributes, "kind") == "double";
            }
            ElementKind::SmallCaps => style.small_caps = true,
            ElementKind::Subscript | ElementKind::Superscript => {
                style.subscript = element.kind == ElementKind::Subscript;
                style.superscript = !style.subscript;
            }
            ElementKind::Code | ElementKind::Raw => style.code = true,
            _ => {}
        }
        style.measurement.variant = FontVariant::from_emphasis(bold, italic);
        let name = values::text(&element.attributes, "style");
        if matches!(element.kind, ElementKind::Code | ElementKind::Raw) && name.is_empty() {
            self.apply_named_run(&mut style, "Code");
        }
        if !name.is_empty() {
            if self.find_declaration(&name).is_some() {
                self.apply_run(&mut style, &self.declarations.resolve_style(&name).run);
            } else if normalize_style_name(&name) == "code" {
                self.apply_named_run(&mut style, "Code");
            }
        }
        self.apply_run(&mut style, &element.attributes);
        style
    }
    /// The style of the bullet or the number before a text.
    pub(crate) fn list_marker(
        &self,
        content: &[crate::model::Content],
        text: &Shared<TextStyle>,
    ) -> Shared<TextStyle> {
        let formats = crate::numbering::formats_of_all(content);
        if formats.is_empty() {
            return text.clone();
        }
        let all = formats
            .into_iter()
            .fold(text.clone(), |style, element| self.inline(element, &style));
        TextStyle {
            measurement: all.measurement.clone(),
            color: all.color.clone(),
            implicit_size: all.implicit_size,
            word_line_height: all.word_line_height,
            word_line_descent: all.word_line_descent,
            ..(**text).clone()
        }
        .into()
    }
    fn find_declaration(&self, name: &str) -> Option<&StyleDeclaration> {
        self.document
            .find_style(name)
            .map(|(_, declaration)| declaration)
    }
    pub(crate) fn apply_font(&self, style: &mut TextStyle, name: &str) {
        style.measurement.font = name.into();
        style.word_line_height = Some(SLIDE_LINE_HEIGHT);
        style.word_line_descent = None;
        if self.word_document {
            self.apply_word_line_metrics(style);
        }
    }
    /// Gives a style the height and depth of a single Word line of its font.
    pub(crate) fn apply_word_line_metrics(&self, style: &mut TextStyle) {
        let name = &style.measurement.font;
        let (family, declared) = match self.document.fonts.get(name) {
            Some(font) => (
                Some(values::text(&font.properties, "latin"))
                    .filter(|latin| !latin.is_empty())
                    .unwrap_or_else(|| name.clone()),
                font.properties
                    .get("word_line_height")
                    .and_then(values::number)
                    .filter(|scale| *scale > 0.0),
            ),
            None => (name.clone(), None),
        };
        let measured = self.font_line_heights.get(&family.to_lowercase()).copied();
        let metrics = match declared {
            // Word divides the height it adds to a font's own line equally
            // above and below the line.
            Some(scale) => Some((
                scale,
                measured.map_or(scale * DESCENT_SHARE, |(height, descent)| {
                    descent + (scale - height) / 2.0
                }),
            )),
            None => builtin_word_line_metrics(&family).or(measured),
        };
        style.word_line_height = metrics.map(|(height, _)| height);
        style.word_line_descent = metrics.map(|(_, descent)| descent);
    }
    /// Word sets a single line of a font file at the ascender, descender and
    /// line gap of its horizontal header. The core PDF fonts, which have no
    /// file, keep the default calibration.
    pub(crate) fn measure_font_line_heights(
        &mut self,
        measurer: &mut crate::measurement::TextMeasurer<'_>,
    ) {
        self.fingerprint = Default::default();
        let mut families = std::collections::BTreeSet::new();
        collect_font_names(&self.document.defaults, &mut families);
        collect_font_names(&self.document.properties, &mut families);
        for declaration in self.document.styles.values() {
            collect_font_names(&declaration.properties, &mut families);
        }
        collect_content_font_names(&self.document.content, &mut families);
        for section in &self.document.sections {
            collect_content_font_names(&section.content, &mut families);
        }
        // A declared font is measured by its name, which selects its files, and
        // recorded under its family.
        let mut requests: Vec<(String, String)> = self
            .document
            .fonts
            .iter()
            .map(|(name, font)| {
                let latin = values::text(&font.properties, "latin");
                let family = if latin.is_empty() {
                    name.clone()
                } else {
                    latin
                };
                (name.clone(), family)
            })
            .collect();
        for family in families {
            if !self.document.fonts.contains_key(&family) {
                requests.push((family.clone(), family));
            }
        }
        for (name, family) in requests {
            if family.is_empty() {
                continue;
            }
            let mut measurement = TextStyle::default().measurement;
            measurement.font = name;
            measurement.size_points = 100.0;
            if let Ok(measured) = measurer.measure(&measurement, "", false)
                && measured.font.bytes.is_some()
                && measured.measurement.extents.height > 0.0
            {
                self.font_line_heights
                    .entry(family.to_lowercase())
                    .or_insert((
                        measured.measurement.extents.height / 100.0,
                        measured.measurement.extents.descent / 100.0,
                    ));
            }
        }
    }
    pub(crate) fn apply_run(&self, style: &mut TextStyle, properties: &Properties) {
        let font = values::text(properties, "font");
        if !font.is_empty() {
            self.apply_font(style, &font);
        }
        if let Some(size) = properties.get("size").and_then(values::points) {
            style.measurement.size_points = size;
            style.implicit_size = false;
        }
        if let Some(color) = values::color(properties, "color") {
            style.color = color;
        }
        if let Some(fill) = values::color(properties, "highlight") {
            style.highlight = Some(fill);
        }
        if let Some(fill) = values::color(properties, "fill") {
            style.highlight = Some(fill);
        }
        let (mut bold, mut italic) = emphasis(style.measurement.variant);
        if properties.contains_key("bold") {
            bold = values::boolean(properties, "bold");
        }
        if properties.contains_key("italic") {
            italic = values::boolean(properties, "italic");
        }
        style.measurement.variant = FontVariant::from_emphasis(bold, italic);
        if properties.contains_key("underline") {
            style.underline = values::boolean(properties, "underline");
        }
        if properties.contains_key("strike") || properties.contains_key("double_strike") {
            style.double_strike = values::boolean(properties, "double_strike");
            style.strike = style.double_strike || values::boolean(properties, "strike");
        }
        if properties.contains_key("small_caps") {
            style.small_caps = values::boolean(properties, "small_caps");
        }
        crate::text_effects::apply(style, properties, self.word_document);
    }
    fn apply_paragraph(&self, style: &mut ParagraphStyle, properties: &Properties) {
        let alignment = values::text(properties, "alignment");
        if !alignment.is_empty() {
            style.alignment = alignment;
        }
        if let Some(value) = properties.get("spacing_before").and_then(values::points) {
            style.spacing_before = value;
        }
        if let Some(value) = properties.get("spacing_after").and_then(values::points) {
            style.spacing_after = value;
        }
        let nested = match properties.get("spacing") {
            Some(Value::Object(properties)) => Some(properties),
            _ => None,
        };
        if let Some(properties) = nested {
            if let Some(value) = properties
                .get("before")
                .or_else(|| properties.get("spacing_before"))
                .and_then(values::points)
            {
                style.spacing_before = value;
            }
            if let Some(value) = properties
                .get("after")
                .or_else(|| properties.get("spacing_after"))
                .and_then(values::points)
            {
                style.spacing_after = value;
            }
        }
        if properties.contains_key("keep_with_next") {
            style.keep_with_next = values::boolean(properties, "keep_with_next");
        }
        if properties.contains_key("keep_together") {
            style.keep_together = values::boolean(properties, "keep_together");
        }
        if properties.contains_key("page_break_before") {
            style.page_break_before = values::boolean(properties, "page_break_before");
        }
        if properties.contains_key("widow_control") {
            style.widow_control = values::boolean(properties, "widow_control");
        }
        if let Some(spacing) = nested
            .and_then(|properties| {
                properties
                    .get("line")
                    .or_else(|| properties.get("line_spacing"))
            })
            .or_else(|| properties.get("line_spacing"))
            .and_then(values::spacing)
        {
            style.line_spacing = spacing;
            if let LineSpacing::Multiple(value) = spacing {
                style.line_multiplier = value;
            }
            style.line_height = spacing.height(&style.text);
        }
        if let Some(tabs) = properties.get("tabs") {
            style.tab_stops = tab_stops(tabs);
        }
        if let Some(Value::Object(indent)) = properties.get("indent") {
            if let Some(value) = indent.get("left").and_then(values::points) {
                style.indent_left = value;
            }
            if let Some(value) = indent.get("right").and_then(values::points) {
                style.indent_right = value;
            }
            if let Some(value) = indent.get("first_line").and_then(values::points) {
                style.first_line = value;
            }
            if let Some(value) = indent.get("hanging").and_then(values::points) {
                style.first_line = -value;
            }
        }
        if let Some(value) = properties.get("first_line_indent").and_then(values::points) {
            style.first_line = value;
        }
        if let Some(value) = properties.get("hanging_indent").and_then(values::points) {
            style.first_line = -value;
        }
    }
    fn apply_named_paragraph(&self, style: &mut ParagraphStyle, name: &str) {
        if self.find_declaration(name).is_some() {
            let resolved = self.declarations.resolve_style(name);
            self.apply_run(&mut style.text, &resolved.run);
            self.apply_paragraph(style, &resolved.paragraph);
            let fills = ["fill", "background"].into_iter();
            style.fill = fills
                .filter_map(|name| values::color(&resolved.paragraph, name))
                .next()
                .or(style.fill.take());
        } else {
            self.apply_fallback(style, name);
        }
    }
    /// The style of the text of a link, whose parts may state another.
    pub(crate) fn link(&self, inherited: &Shared<TextStyle>) -> Shared<TextStyle> {
        let mut style = inherited.clone();
        if let Some(color) = &self.slide_link {
            style.color.clone_from(color);
            style.underline = true;
        } else if self.find_declaration("Hyperlink").is_some() {
            self.apply_named_run(&mut style, "Hyperlink");
        } else {
            style.color = "0563C1".into();
            style.underline = true;
        }
        style
    }
    fn apply_named_run(&self, style: &mut TextStyle, name: &str) {
        if self.find_declaration(name).is_some() {
            self.apply_run(style, &self.declarations.resolve_style(name).run);
        } else {
            self.apply_font(style, "mono");
            style.measurement.size_points = 10.0;
        }
    }
    fn apply_fallback(&self, style: &mut ParagraphStyle, name: &str) {
        let normalized = normalize_style_name(name);
        // Office output bases each built-in paragraph style on Normal.
        if normalized != "normal"
            && let Some(declaration) = self.find_declaration("Normal")
            && declaration.kind == StyleKind::Paragraph
        {
            let resolved = self.declarations.resolve_style(&declaration.name);
            self.apply_run(&mut style.text, &resolved.run);
            self.apply_paragraph(style, &resolved.paragraph);
        }
        let (mut bold, mut italic) = emphasis(style.text.measurement.variant);
        let mut multiple = Some(1.15);
        match normalized.as_str() {
            "heading1" | "heading2" | "heading3" | "heading4" | "heading5" | "heading6" => {
                let level = normalized.as_bytes()[7] as usize - b'1' as usize;
                style.text.measurement.size_points = [16.0, 14.0, 12.0, 11.0, 11.0, 11.0][level];
                bold = true;
                style.spacing_before = 8.0;
                style.spacing_after = 8.0;
                style.keep_with_next = true;
                multiple = Some(1.0);
            }
            "blockquote" => {
                self.apply_font(&mut style.text, "Helvetica");
                style.text.measurement.size_points = 11.0;
                italic = true;
                style.spacing_before = 6.0;
                style.spacing_after = 6.0;
                style.indent_left += 36.0;
            }
            "caption" => {
                italic = true;
                style.text.color = "666666".into();
                style.spacing_after = 8.0;
            }
            "header" | "footer" => {
                style.text.color = "6B7280".into();
                style.spacing_after = 0.0;
            }
            "code" | "codeblock" => {
                self.apply_font(&mut style.text, "mono");
                style.text.measurement.size_points = 10.0;
                style.spacing_after = 8.0;
            }
            "definitionterm" => {
                self.apply_font(&mut style.text, "Helvetica");
                style.text.measurement.size_points = 11.0;
                bold = true;
                style.spacing_after = 8.0;
            }
            "definition" => {
                self.apply_font(&mut style.text, "Helvetica");
                style.text.measurement.size_points = 11.0;
                style.indent_left += 18.0;
                style.spacing_after = 8.0;
            }
            "horizontalrule" => {
                self.apply_font(&mut style.text, "Helvetica");
                style.text.measurement.size_points = 11.0;
                style.text.color = "D1D5DB".into();
                style.spacing_before = 6.0;
                style.spacing_after = 8.0;
                style.line_spacing = LineSpacing::Exact(1.0);
                style.line_height = 1.0;
                multiple = None;
            }
            name if let Some(level) = crate::contents::style_level(name) => {
                style.spacing_after = crate::contents::SPACE_AFTER;
                style.indent_left += crate::contents::LEVEL_INDENT * (level - 1) as f64;
                multiple = None;
            }
            _ => return,
        }
        style.text.measurement.variant = FontVariant::from_emphasis(bold, italic);
        if let Some(multiple) = multiple {
            style.line_spacing = LineSpacing::Multiple(multiple);
            style.line_multiplier = multiple;
            style.line_height = 0.0;
        }
    }
}
pub(crate) fn emphasis(variant: FontVariant) -> (bool, bool) {
    match variant {
        FontVariant::Regular => (false, false),
        FontVariant::Bold => (true, false),
        FontVariant::Italic => (false, true),
        FontVariant::BoldItalic => (true, true),
    }
}

fn tab_stops(value: &Value) -> Vec<TabStop> {
    let entries = match value {
        Value::Array(entries) => entries.iter().collect(),
        Value::Object(_) => vec![value],
        _ => Vec::new(),
    };
    entries
        .into_iter()
        .filter_map(|entry| {
            let Value::Object(fields) = entry else {
                return None;
            };
            let shorthand = (fields.len() == 1)
                .then(|| fields.iter().next())
                .flatten()
                .filter(|(name, _)| {
                    matches!(name.as_str(), "left" | "center" | "right" | "decimal")
                });
            let (alignment, position) = match shorthand {
                Some((name, position)) => (name.clone(), position),
                None => {
                    let alignment = [
                        values::text(fields, "alignment"),
                        values::text(fields, "align"),
                    ]
                    .into_iter()
                    .find(|text| !text.is_empty())
                    .unwrap_or_default();
                    (
                        alignment,
                        fields.get("position").or_else(|| fields.get("pos"))?,
                    )
                }
            };
            let alignment = match alignment.as_str() {
                "center" => TabAlignment::Center,
                "right" | "end" => TabAlignment::Right,
                "decimal" => TabAlignment::Decimal,
                "" | "left" | "start" => TabAlignment::Left,
                _ => return None,
            };
            let leader = match values::text(fields, "leader").as_str() {
                "dot" => Some('.'),
                "hyphen" => Some('-'),
                "underscore" | "heavy" => Some('_'),
                "middle_dot" | "middleDot" => Some('·'),
                _ => None,
            };
            Some(TabStop {
                position: values::points(position)?,
                alignment,
                leader,
            })
        })
        .collect()
}

impl ParagraphBorders {
    /// Word adds a top or bottom border and its spacing to the paragraph's height.
    pub fn top_outset(&self) -> f64 {
        self.top.as_ref().map_or(0.0, BorderSide::outset)
    }
    pub fn bottom_outset(&self) -> f64 {
        self.bottom.as_ref().map_or(0.0, BorderSide::outset)
    }
}

impl BorderSide {
    pub fn outset(&self) -> f64 {
        self.space + self.extent()
    }
    /// The room that the lines of the border take.
    pub fn extent(&self) -> f64 {
        super::border_lines::extent(&self.style, self.width)
    }
}

/// Matches the DOCX writer's defaults for an authored side.
const DEFAULT_BORDER_WIDTH: f64 = 0.5;
const DEFAULT_BORDER_COLOR: &str = "BFBFBF";

fn apply_borders(borders: &mut ParagraphBorders, value: Option<&Value>) {
    let Some(Value::Object(border)) = value else {
        return;
    };
    let all = border.get("all");
    for (name, side) in [
        ("top", &mut borders.top),
        ("right", &mut borders.right),
        ("bottom", &mut borders.bottom),
        ("left", &mut borders.left),
    ] {
        if let Some(value) = border.get(name).or(all) {
            *side = border_side(value);
        }
    }
    if let Some(value) = border.get("between") {
        borders.between = border_side(value);
    }
}

fn border_side(value: &Value) -> Option<BorderSide> {
    let fields = match value {
        Value::String(style) if matches!(style.as_str(), "" | "none" | "nil") => return None,
        Value::String(_) => None,
        Value::Object(fields) => Some(fields),
        _ => return None,
    };
    let Some(fields) = fields else {
        return Some(BorderSide {
            style: value.to_text(),
            width: DEFAULT_BORDER_WIDTH,
            space: 0.0,
            color: DEFAULT_BORDER_COLOR.into(),
        });
    };
    let style = [values::text(fields, "style"), values::text(fields, "val")]
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or_default();
    if matches!(style.as_str(), "none" | "nil") {
        return None;
    }
    let width = match fields.get("width") {
        Some(Value::Number(points)) => Some(*points),
        Some(width) => values::points(width),
        None => fields
            .get("size")
            .and_then(values::number)
            .map(|eighths| eighths / 8.0),
    };
    Some(BorderSide {
        style,
        width: width
            .filter(|width| *width > 0.0)
            .unwrap_or(DEFAULT_BORDER_WIDTH),
        space: match fields.get("space") {
            Some(Value::Number(points)) => *points,
            Some(space) => values::points(space).unwrap_or(0.0),
            None => 0.0,
        },
        color: values::color(fields, "color").unwrap_or_else(|| DEFAULT_BORDER_COLOR.into()),
    })
}

/// The height of a line of a slide, as a multiple of the size of its text. It is
/// the same for every font.
pub(crate) const SLIDE_LINE_HEIGHT: f64 = 1.2;

/// The part of a line of Helvetica that Word sets below the baseline, which
/// serves a font whose own depth is unknown.
pub(crate) const DESCENT_SHARE: f64 = 0.195;

/// Returns the line height that Word gives a family and the part of it below the
/// baseline, as multiples of the font size, for a family whose file may be
/// absent. Aptos, Courier New and Times New Roman, in which Word sets Times, take
/// the ascender, the descender and the line gap of their horizontal headers. Word sets Helvetica a fifth of its size above those. The
/// MS Gothic values were measured in Word at 11 and 22 points.
pub(super) fn builtin_word_line_metrics(family: &str) -> Option<(f64, f64)> {
    match family.trim().to_lowercase().as_str() {
        "mono" | "courier" | "courier new" | "couriernewpsmt" => {
            Some((2320.0 / 2048.0, 615.0 / 2048.0))
        }
        "helvetica" => Some((1.2, 0.23)),
        "symbol" => Some((2509.0 / 2048.0, 450.0 / 2048.0)),
        "wingdings" => Some((2273.0 / 2048.0, 432.0 / 2048.0)),
        // Of these signs Word counts the height above the line, as the file states it, and
        // not the depth below, which is that of Arial here.
        "segoe ui symbol" => Some((1.291, 0.212)),
        "times" => Some((2355.0 / 2048.0, 443.0 / 2048.0)),
        "ms gothic" => Some((1.2964, 0.284)),
        "aptos" => Some((2500.0 / 2048.0, 577.0 / 2048.0)),
        _ => None,
    }
}

fn collect_font_names(properties: &Properties, families: &mut std::collections::BTreeSet<String>) {
    for (key, value) in properties {
        match value {
            Value::String(name) if key == "font" || key.ends_with("_font") || key == "latin" => {
                if !families.contains(name) {
                    families.insert(name.clone());
                }
            }
            Value::Object(nested) => collect_font_names(nested, families),
            _ => {}
        }
    }
}

fn collect_content_font_names(
    content: &[crate::model::Content],
    families: &mut std::collections::BTreeSet<String>,
) {
    for item in content {
        if let crate::model::Content::Element(element) = item {
            collect_font_names(&element.attributes, families);
            collect_content_font_names(&element.children, families);
        }
    }
}
