use super::{
    Error, check_attributes, controls,
    document::DocumentState,
    list_layout::{self, ListLayout},
    numbering::{self, ListBullet},
    runs,
    styles::Styles,
    values,
};
use crate::model::{Content, Element, ElementKind};

pub(super) fn write(
    list: &Element,
    inherited_level: u8,
    styles: &Styles<'_>,
    state: &mut DocumentState,
) -> Result<String, Error> {
    check_attributes(
        &list.attributes,
        &[
            "id", "start", "restart", "format", "level", "tight", "indent", "spacing", "marker",
            "style", "opening", "ending",
        ],
        "list",
    );
    let level = list_layout::nesting_level(&list.attributes, inherited_level)?;
    let mut layout = ListLayout::from_list(&list.attributes)?;
    // The text of a cell takes no space from the style of its paragraphs.
    layout.drops_spacing_before = state.table_cell_depth > 0 && styles.spaces_before();
    let ordered = list.kind == ElementKind::OrderedList;
    let mut identifiers = std::collections::BTreeMap::new();
    let mut output = String::new();
    for child in &list.children {
        let item = match child {
            Content::Text(text) if text.trim().is_empty() => continue,
            Content::Element(element) if element.kind == ElementKind::ListItem => element,
            // Evaluation admits only items, so that another child arises only in a
            // model that was not evaluated from source.
            _ => return Err(Error::InvalidValue("lists can contain only items".into())),
        };
        let _scope = super::diagnostics::enter_element(item);
        check_attributes(
            &item.attributes,
            &[
                "marker", "level", "tight", "indent", "spacing", "checked", "checkbox",
            ],
            "item",
        );
        let item_level = list_layout::nesting_level(&item.attributes, level)?;
        let bullet = if ordered {
            None
        } else {
            crate::numbering::bullet(&item.attributes, &list.attributes)
        };
        let checked = item
            .attributes
            .get("checked")
            .map(values::boolean)
            .transpose()?;
        let checkbox = controls::checkbox_properties(&item.attributes)?;
        check_attributes(&checkbox, &["checked", "kind", "name", "title"], "checkbox");
        let is_paragraph = |child: &Content| matches!(child, Content::Element(element) if element.kind == ElementKind::Paragraph);
        // Outside a table an item that is one paragraph has its format, and any other flows
        // into one.
        let (own, _) = split_item_children(&item.children);
        if matches!(&own[..], [only] if is_paragraph(only))
            || state.table_cell_depth > 0 && item.children.iter().any(is_paragraph)
        {
            let identifier = if checked.is_none() {
                Some(match identifiers.get(&bullet) {
                    Some(identifier) => *identifier,
                    None => {
                        let identifier = state.numbering.for_list(
                            list,
                            document_bullet(&bullet),
                            layout,
                            level,
                        )?;
                        identifiers.insert(bullet.clone(), identifier);
                        identifier
                    }
                })
            } else {
                None
            };
            output.push_str(&write_structured_item(
                list,
                item,
                item_level,
                layout,
                StructuredMarker {
                    identifier,
                    checked,
                    checkbox: &checkbox,
                },
                styles,
                state,
            )?);
            continue;
        }
        let (mut inline, nested) = split_item_children(&item.children);
        let bookmarks = std::mem::take(&mut state.resources.pending_bookmarks);
        inline.splice(0..0, bookmarks.into_iter().map(Content::Element));
        let mut properties = super::paragraph_properties::children();
        if checked.is_none() {
            let identifier = match identifiers.get(&bullet) {
                Some(identifier) => *identifier,
                None => {
                    let identifier =
                        state
                            .numbering
                            .for_list(list, document_bullet(&bullet), layout, level)?;
                    identifiers.insert(bullet.clone(), identifier);
                    identifier
                }
            };
            properties.push(numbering::paragraph_reference(identifier, item_level));
        }
        if checked.is_some()
            || ["indent", "spacing", "tight"]
                .iter()
                .any(|name| item.attributes.contains_key(*name))
        {
            layout
                .for_item(&item.attributes, item_level)?
                .collect_paragraph_properties(&mut properties);
        }
        let mark = numbering::item_mark(&inline, &state.resources.active_text, styles)?;
        properties.push(numbering::marker_format(&mark, styles)?);
        output.push_str(&format!("<w:p><w:pPr>{}</w:pPr>", properties.write()));
        if let Some(checked) = checked {
            output.push_str(&state.resources.controls.write_checkbox(
                &checkbox,
                checked,
                styles,
                &state.resources.active_text,
                &mut state.resources.warnings,
            )?);
            output.push_str(&runs::write_text(
                " ",
                &state.resources.active_text,
                styles,
            )?);
        }
        output.push_str(&runs::write_flattened_inlines(
            &inline,
            styles,
            &mut state.resources,
        )?);
        output.push_str("</w:p>");
        for nested_list in nested {
            output.push_str(&write(nested_list, item_level + 1, styles, state)?);
        }
    }
    Ok(output)
}

fn split_item_children(children: &[Content]) -> (Vec<Content>, Vec<&Element>) {
    let mut inline = Vec::new();
    let mut nested = Vec::new();
    let mut pending_whitespace = Vec::new();
    for child in children {
        match child {
            Content::Element(element)
                if matches!(element.kind, ElementKind::List | ElementKind::OrderedList) =>
            {
                pending_whitespace.clear();
                nested.push(&**element);
            }
            Content::Text(text) if text.trim().is_empty() => pending_whitespace.push(child.clone()),
            _ => {
                inline.append(&mut pending_whitespace);
                inline.push(child.clone());
            }
        }
    }
    (inline, nested)
}

struct StructuredMarker<'properties> {
    identifier: Option<usize>,
    checked: Option<bool>,
    checkbox: &'properties crate::model::Properties,
}
fn write_structured_item(
    list: &Element,
    item: &Element,
    level: u8,
    layout: ListLayout,
    marker: StructuredMarker<'_>,
    styles: &Styles<'_>,
    state: &mut DocumentState,
) -> Result<String, Error> {
    let mut output = String::new();
    use crate::model::{Properties, Unit, Value};
    let StructuredMarker {
        identifier,
        checked,
        checkbox,
    } = marker;
    let layout = layout.for_item(&item.attributes, level)?;
    let mut first = true;
    let mut pending = Vec::new();
    let mut write_units = |pending: &mut Vec<Content>,
                           output: &mut String,
                           state: &mut DocumentState|
     -> Result<(), Error> {
        if pending
            .iter()
            .all(|node| matches!(node,Content::Text(text) if text.trim().is_empty()))
        {
            pending.clear();
            return Ok(());
        }
        for (mut attributes, children) in crate::tables::paragraph_units(pending) {
            let override_layout = checked.is_some()
                || !first
                || ["indent", "spacing", "tight"]
                    .iter()
                    .any(|name| item.attributes.contains_key(*name));
            if override_layout {
                let mut indent = Properties::from([(
                    "left".into(),
                    Value::Length {
                        value: layout.left as f64 / 20.0,
                        unit: Unit::Point,
                    },
                )]);
                if first {
                    indent.insert(
                        "hanging".into(),
                        Value::Length {
                            value: layout.hanging as f64 / 20.0,
                            unit: Unit::Point,
                        },
                    );
                }
                attributes
                    .entry("indent".into())
                    .or_insert(Value::Object(indent));
                attributes
                    .entry("spacing_after".into())
                    .or_insert(Value::Length {
                        value: layout.spacing_after as f64 / 20.0,
                        unit: Unit::Point,
                    });
            }
            for owner in [item, list] {
                crate::properties::inherit_list_spacing(&mut attributes, &owner.attributes);
            }
            if layout.drops_spacing_before {
                let nested = crate::properties::object(&attributes, "spacing");
                let is_stated = nested.is_some_and(|spacing| {
                    spacing.contains_key("before") || spacing.contains_key("spacing_before")
                });
                if !is_stated {
                    attributes
                        .entry("spacing_before".into())
                        .or_insert(Value::Number(0.0));
                }
            }
            let numbering = if first {
                identifier.map(|identifier| (identifier, level))
            } else {
                None
            };
            let mut paragraph = super::paragraphs::write(
                &attributes,
                &children,
                styles,
                numbering,
                false,
                &mut state.resources,
            )?;
            if first && let Some(checked) = checked {
                let checkbox = state.resources.controls.write_checkbox(
                    checkbox,
                    checked,
                    styles,
                    &state.resources.active_text,
                    &mut state.resources.warnings,
                )? + &runs::write_text(" ", &state.resources.active_text, styles)?;
                let index = paragraph.find("</w:pPr>").map_or(5, |index| index + 8);
                paragraph.insert_str(index, &checkbox);
            }
            output.push_str(&paragraph);
            first = false;
        }
        pending.clear();
        Ok(())
    };
    for child in &item.children {
        if let Content::Element(nested) = child
            && matches!(nested.kind, ElementKind::List | ElementKind::OrderedList)
        {
            write_units(&mut pending, &mut output, state)?;
            output.push_str(&write(nested, level + 1, styles, state)?);
        } else {
            pending.push(child.clone());
        }
    }
    write_units(&mut pending, &mut output, state)?;
    Ok(output)
}

fn document_bullet(stated: &Option<String>) -> ListBullet {
    ListBullet {
        stated: stated.clone(),
        is_slide: false,
    }
}
