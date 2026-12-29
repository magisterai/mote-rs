//! Horizontal document rules with ordinary block spacing and flow.
use super::{
    LayoutStyleResolver, PageOperation, Rule, RuleRole, TextPage, painting::SIDE_RULE_CLEARANCE,
    style_values,
};
use crate::{
    model::{Document, Element, ElementKind, Properties, Value},
    properties,
};

/// The exact line height of the style `HorizontalRule`.
const EMPTY_LINE_HEIGHT: f64 = 1.0;

#[derive(Clone)]
pub(crate) struct Divider {
    /// The width of the line.
    pub width: f64,
    pub color: String,
    pub before: f64,
    pub after: f64,
    pub anchors: Vec<String>,
    pub clamped: bool,
}
impl Divider {
    pub fn of(document: &Document, element: &Element) -> Self {
        Self::prepare(element, &LayoutStyleResolver::new(document))
    }
    /// The divider as a line of a slide, from a place in drawing units.
    pub fn line(&self, [left, top]: [i64; 2], width: i64) -> Element {
        let middle = top + (self.width * 6350.0).round() as i64;
        let end = |x: i64| {
            Value::Object(Properties::from([
                ("x".into(), Value::Number(x as f64)),
                ("y".into(), Value::Number(middle as f64)),
            ]))
        };
        let stroke = Properties::from([
            ("width".into(), Value::Number(self.width * 12700.0)),
            ("color".into(), Value::String(format!("#{}", self.color))),
        ]);
        Element {
            kind: ElementKind::Line,
            attributes: Properties::from([
                ("from".into(), end(left)),
                ("to".into(), end(left + width)),
                ("border".into(), Value::Object(stroke)),
            ]),
            ..crate::presentation::pages::blank(Vec::new())
        }
    }
    pub fn prepare(element: &Element, styles: &LayoutStyleResolver<'_>) -> Self {
        let mut element = element.clone();
        element
            .attributes
            .entry("style".into())
            .or_insert(Value::String("HorizontalRule".into()));
        let style = styles.paragraph(&element);
        let width = element
            .attributes
            .get("width")
            .and_then(style_values::points)
            .unwrap_or(0.5);
        let spacing = properties::object(&element.attributes, "spacing");
        let before = spacing
            .and_then(|spacing| {
                spacing
                    .get("before")
                    .or_else(|| spacing.get("spacing_before"))
            })
            .and_then(style_values::points);
        let after = spacing
            .and_then(|spacing| {
                spacing
                    .get("after")
                    .or_else(|| spacing.get("spacing_after"))
            })
            .and_then(style_values::points);
        Self {
            width: if width <= 0.0 { 1.0 } else { width },
            clamped: width <= 0.0,
            color: style_values::color(&element.attributes, "color")
                .or_else(|| styles.border_color(&element))
                .unwrap_or_else(|| style.text.color.clone()),
            before: before.unwrap_or(style.spacing_before),
            after: after.unwrap_or(style.spacing_after),
            anchors: Vec::new(),
        }
    }
    /// Word draws the line as the lower border of an empty paragraph.
    pub fn height(&self) -> f64 {
        EMPTY_LINE_HEIGHT + self.width
    }
    pub fn place(&self, page: &mut TextPage, left: f64, top: f64, width: f64) {
        page.place_anchors(&self.anchors, [left, top]);
        let middle = top + EMPTY_LINE_HEIGHT + self.width / 2.0;
        page.operations.push(PageOperation::Rule(Rule {
            role: RuleRole::Divider,
            start: [left - SIDE_RULE_CLEARANCE, middle],
            end: [left + width + SIDE_RULE_CLEARANCE, middle],
            width: self.width,
            color: self.color.clone(),
        }));
    }
}
