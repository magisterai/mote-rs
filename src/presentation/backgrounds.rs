//! The background of a page without a body.
use crate::{
    drawings::gradient::Gradient,
    model::{Document, Element, ElementKind, Properties, Value},
    properties::text,
};
pub(crate) struct Background {
    pub color: Option<String>,
    pub gradient: Option<Gradient>,
    stated_gradient: Option<Value>,
    pub image: Option<Element>,
    pub fit: String,
}
impl Background {
    pub fn is_stated(&self) -> bool {
        self.color.is_some() || self.gradient.is_some() || self.image.is_some()
    }
    pub fn resolve(document: &Document, slide: &Element) -> Self {
        let (value, source_name) = match slide.attributes.get("background") {
            Some(value) => (Some(value), &slide.source_name),
            None => (
                document.properties.get("background"),
                &document.background_source_name,
            ),
        };
        let mut result = Self {
            color: None,
            gradient: Gradient::of(value),
            stated_gradient: value
                .filter(|value| Gradient::of(Some(value)).is_some())
                .cloned(),
            image: None,
            fit: String::new(),
        };
        if let Some(Value::Object(fields)) = value {
            result.color = super::color(fields.get("color"));
            result.fit = text(fields, "fit");
            let source = text(fields, "src");
            if !source.is_empty() {
                result.image = Some(Element {
                    source_location: slide.source_location.clone(),
                    source_name: source_name.clone(),
                    kind: ElementKind::Image,
                    attributes: Properties::from([
                        ("src".into(), Value::String(source)),
                        ("alt".into(), Value::String("background".into())),
                    ]),
                    children: Vec::new(),
                });
            }
        } else {
            result.color = super::color(value);
        }
        result
    }
    /// The fill of the whole page.
    pub fn fill(&self) -> Option<Value> {
        let color = self
            .color
            .as_ref()
            .map(|color| Value::String(format!("#{color}")));
        self.stated_gradient.clone().or(color)
    }
    pub fn container(&self, width: i64, height: i64) -> Element {
        Element {
            source_name: None,
            source_location: None,
            kind: ElementKind::Box,
            attributes: Properties::from([
                (
                    "position".into(),
                    Value::Object(Properties::from([
                        ("width".into(), Value::Number(width as f64)),
                        ("height".into(), Value::Number(height as f64)),
                    ])),
                ),
                ("fit".into(), Value::String(self.fit.clone())),
            ]),
            children: Vec::new(),
        }
    }
}
