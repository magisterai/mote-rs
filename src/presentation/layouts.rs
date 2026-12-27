//! Named slot validation and materialization shared by all presentation outputs.
mod builtins;
mod custom;
use crate::{
    model::{Content, Document, Element, ElementKind, Presentation, Properties},
    properties::{merge, text},
};
use std::collections::BTreeMap;

#[derive(Clone)]
struct Slot {
    name: String,
    kind: String,
    required: bool,
    properties: Properties,
}
#[derive(Clone, Default)]
struct Layout {
    background_source_name: Option<std::ffi::OsString>,
    properties: Properties,
    slots: Vec<Slot>,
}
pub(crate) struct Layouts {
    definitions: BTreeMap<String, Layout>,
}
impl Layouts {
    pub(crate) fn resolve(
        presentation: &Presentation,
        dimensions: [i64; 2],
    ) -> Result<Self, String> {
        let mut definitions = builtins::layouts(dimensions);
        custom::resolve(&presentation.layouts, &mut definitions)?;
        Ok(Self { definitions })
    }
    pub(crate) fn apply(&self, slide: &Element) -> Result<Option<Element>, String> {
        let name = text(&slide.attributes, "layout");
        if name.is_empty() {
            return Ok(None);
        }
        let layout = self
            .definitions
            .get(&name)
            .ok_or_else(|| format!("unknown presentation layout {name:?}"))?;
        let mut supplied = BTreeMap::new();
        let mut ordinary = Vec::new();
        for node in slide
            .children
            .iter()
            .filter(|node| super::automatic::meaningful(node))
        {
            let Content::Element(element) = node else {
                return Err(format!(
                    "slide using layout {name:?} contains non-positioned content"
                ));
            };
            if !matches!(
                element.kind,
                ElementKind::Box | ElementKind::Shape | ElementKind::Line | ElementKind::Group
            ) {
                return Err(format!(
                    "slide using layout {name:?} contains non-positioned content"
                ));
            }
            let slot_name = text(&element.attributes, "slot");
            if element.kind == ElementKind::Box && !slot_name.is_empty() {
                let slot = layout
                    .slots
                    .iter()
                    .find(|slot| slot.name == slot_name)
                    .ok_or_else(|| format!("layout {name:?} has no slot named {slot_name:?}"))?;
                let actual = content_kind(element);
                if slot.kind != "content" && slot.kind != actual {
                    return Err(format!(
                        "layout slot {slot_name:?} requires {} content, got {actual} content",
                        slot.kind
                    ));
                }
                if supplied.insert(slot_name.clone(), element).is_some() {
                    return Err(format!(
                        "slide supplies layout slot {slot_name:?} more than once"
                    ));
                }
            } else {
                ordinary.push(node.clone());
            }
        }
        let mut children = Vec::new();
        for slot in &layout.slots {
            match supplied.get(&slot.name) {
                Some(authored) => {
                    let mut element = (*authored).clone();
                    element.attributes = slot.properties.clone();
                    merge(&mut element.attributes, &authored.attributes);
                    element.attributes.remove("slot");
                    // The objects of a slide are listed under the names of their slots.
                    element
                        .attributes
                        .entry("name".into())
                        .or_insert_with(|| crate::model::Value::String(slot.name.clone()));
                    children.push(Content::Element(element));
                }
                None if slot.required => {
                    return Err(format!(
                        "slide using layout {name:?} is missing required slot {:?}",
                        slot.name
                    ));
                }
                None => {}
            }
        }
        children.extend(ordinary);
        let mut attributes = layout.properties.clone();
        merge(&mut attributes, &slide.attributes);
        // A slide background is an intentional whole-value override.
        if let Some(background) = slide.attributes.get("background") {
            attributes.insert("background".into(), background.clone());
        }
        Ok(Some(Element {
            source_location: slide.source_location.clone(),
            source_name: if slide.attributes.contains_key("background")
                || !layout.properties.contains_key("background")
            {
                slide.source_name.clone()
            } else {
                layout.background_source_name.clone()
            },
            kind: ElementKind::Slide,
            attributes,
            children,
        }))
    }
    fn validate_content(&self, nodes: &[Content], direct_slots: bool) -> Result<(), String> {
        for node in nodes {
            let Content::Element(element) = node else {
                continue;
            };
            if element.kind == ElementKind::Box {
                if !text(&element.attributes, "slot").is_empty() && !direct_slots {
                    return Err(
                        "box slot assignments require a direct child of a layout-backed slide"
                            .into(),
                    );
                }
                if ["kind", "required", "remove"]
                    .iter()
                    .any(|name| element.attributes.contains_key(*name))
                {
                    return Err(
                        "box kind, required and remove are only valid in layout declarations"
                            .into(),
                    );
                }
            }
            let named_slide = element.kind == ElementKind::Slide
                && !text(&element.attributes, "layout").is_empty();
            if named_slide {
                let mut slide = element.clone();
                super::pages::take_notes(&mut slide);
                self.apply(&slide)?;
            }
            self.validate_content(&element.children, named_slide)?;
        }
        Ok(())
    }
}
pub(crate) fn validate(document: &Document) -> Result<(), String> {
    let layouts = Layouts::resolve(&document.presentation, [12192000, 6858000])?;
    match super::pages::parts(document) {
        // A section or the document may name the layout of its pages.
        Some(pages) => {
            for page in &pages {
                layouts.validate_content(&page.content, false)?;
            }
        }
        None => layouts.validate_content(&document.content, false)?,
    }
    for section in &document.sections {
        layouts.validate_content(&section.header.content, false)?;
        layouts.validate_content(&section.footer.content, false)?;
    }
    Ok(())
}
fn content_kind(element: &Element) -> &str {
    let children: Vec<_> = element
        .children
        .iter()
        .filter(|node| super::automatic::meaningful(node))
        .collect();
    let kind = |node: &&Content| match node {
        Content::Element(child) => match child.kind {
            ElementKind::Image => Some("image"),
            ElementKind::Table => Some("table"),
            ElementKind::Chart => Some("chart"),
            _ => None,
        },
        Content::Text(_) => None,
    };
    match children.as_slice() {
        [child] => kind(child).unwrap_or("text"),
        // A box of several pieces fills a content slot alone.
        children if children.iter().any(|child| kind(child).is_some()) => "mixed",
        _ => "text",
    }
}
pub(crate) fn is_builtin(name: &str) -> bool {
    matches!(
        name,
        "blank"
            | "title_slide"
            | "title_and_content"
            | "section_header"
            | "two_column"
            | "comparison"
            | "image_and_caption"
            | "chart_and_caption"
    )
}
