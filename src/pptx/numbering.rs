//! The numbers of lists as PowerPoint counts them, which knows only certain signs about them.
use crate::{
    model::{Content, Element, ElementKind},
    numbering::NumberSigns,
};

/// The name of a kind of number, if PowerPoint has one with these signs.
fn exact(format: &str, signs: &NumberSigns) -> Option<String> {
    let about = match (signs.opening.as_str(), signs.ending.as_str()) {
        ("", ".") => "Period",
        ("", ")") => "ParenR",
        ("(", ")") => "ParenBoth",
        ("", "") if base(format) == "arabic" => "Plain",
        _ => return None,
    };
    Some(format!("{}{about}", base(format)))
}

fn base(format: &str) -> &'static str {
    match format {
        "lower_alpha" => "alphaLc",
        "upper_alpha" => "alphaUc",
        "lower_roman" => "romanLc",
        "upper_roman" => "romanUc",
        _ => "arabic",
    }
}

pub(super) fn automatic(format: &str, signs: &NumberSigns) -> String {
    exact(format, signs).unwrap_or_else(|| format!("{}Period", base(format)))
}

/// Warns of the lists whose numbers PowerPoint shows with a full stop instead of their signs.
pub(super) fn warn(element: &Element, warnings: &mut Vec<String>) {
    if element.kind == ElementKind::OrderedList {
        let signs = NumberSigns::of(element);
        let format = crate::properties::text(&element.attributes, "format");
        if exact(&format, &signs).is_none() {
            let first = crate::numbering::format_counter(1, &format).unwrap_or_default();
            let shown = signs.about(&first);
            warnings.push(format!(
                "PowerPoint has no numbers like {shown:?}; the list has a full stop after them"
            ));
        }
    }
    for child in &element.children {
        if let Content::Element(child) = child {
            warn(child, warnings);
        }
    }
}
