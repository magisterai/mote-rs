//! Scalar and object access for retained authoring properties.
use crate::model::{Properties, Value};

/// The run formatting that Word does not take from a paragraph.
pub(crate) const PARAGRAPH_RUN_ATTRIBUTES: [&str; 14] = [
    "font",
    "size",
    "color",
    "bold",
    "italic",
    "underline",
    "strike",
    "double_strike",
    "small_caps",
    "highlight",
    "capitalization",
    "letter_spacing",
    "opacity",
    "shadow",
];

pub(crate) fn text(properties: &Properties, name: &str) -> String {
    properties.get(name).map(Value::to_text).unwrap_or_default()
}
pub(crate) fn object<'value>(
    properties: &'value Properties,
    name: &str,
) -> Option<&'value Properties> {
    match properties.get(name) {
        Some(Value::Object(fields)) => Some(fields),
        _ => None,
    }
}
/// Six uppercase hex digits from `rgb` or `rrggbb`, with or without a leading `#`.
pub(crate) fn hex_color(text: &str) -> Option<String> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if !matches!(digits.len(), 3 | 6) || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let digits = if digits.len() == 3 {
        digits
            .chars()
            .flat_map(|character| [character, character])
            .collect()
    } else {
        digits.to_owned()
    };
    Some(digits.to_ascii_uppercase())
}
pub(crate) fn number(properties: &Properties, name: &str) -> Option<f64> {
    text(properties, name)
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
}
pub(crate) fn boolean(properties: &Properties, name: &str) -> bool {
    properties.get(name) == Some(&Value::Boolean(true)) || text(properties, name) == "true"
}

/// Overlay object fields recursively; other values replace the existing value.
pub(crate) fn merge(target: &mut Properties, source: &Properties) {
    for (name, value) in source {
        if let Value::Object(source_fields) = value
            && let Some(Value::Object(target_fields)) = target.get_mut(name)
        {
            merge(target_fields, source_fields);
        } else {
            target.insert(name.clone(), value.clone());
        }
    }
}

/// The spacing `before` or `after` paragraphs or of their `line`, which has two spellings.
fn spacing<'value>(properties: &'value Properties, name: &str) -> Option<&'value Value> {
    let long = match name {
        "line" => "line_spacing".into(),
        _ => format!("spacing_{name}"),
    };
    let nested = object(properties, "spacing");
    nested
        .and_then(|spacing| spacing.get(name).or_else(|| spacing.get(&long)))
        .or_else(|| properties.get(&long))
}

/// Takes the spacing before the items of a list and that of their lines from the list, or from
/// an item for its paragraphs, where they state none.
pub(crate) fn inherit_list_spacing(properties: &mut Properties, list: &Properties) {
    for name in ["before", "line"] {
        if spacing(properties, name).is_none()
            && let Some(value) = spacing(list, name)
        {
            let own = properties.entry("spacing".into());
            if let Value::Object(own) = own.or_insert_with(|| Value::Object(Properties::new())) {
                own.insert(name.into(), value.clone());
            }
        }
    }
}

/// The underline styles of the language, with the name of each in the editable
/// formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnderlineStyle {
    Single,
    Double,
    Dotted,
    Dashed,
    Wave,
    None,
}

impl UnderlineStyle {
    /// An empty name leaves the style unstated, which is a single line.
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "" | "single" => Self::Single,
            "double" => Self::Double,
            "dotted" => Self::Dotted,
            "dashed" => Self::Dashed,
            "wave" => Self::Wave,
            "none" => Self::None,
            _ => return None,
        })
    }

    /// The member of ST_Underline in WordprocessingML.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Double => "double",
            Self::Dotted => "dotted",
            Self::Dashed => "dash",
            Self::Wave => "wave",
            Self::None => "none",
        }
    }

    /// The member of ST_TextUnderlineType in DrawingML.
    pub(crate) fn drawing(self) -> &'static str {
        match self {
            Self::Single => "sng",
            Self::Double => "dbl",
            Self::Dotted => "dotted",
            Self::Dashed => "dash",
            Self::Wave => "wavy",
            Self::None => "none",
        }
    }
}

/// Alias lookup for text properties whose empty spelling means "unspecified".
pub(crate) fn first_text(properties: &Properties, names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| {
        properties
            .get(*name)
            .map(Value::to_text)
            .filter(|text| !text.is_empty())
    })
}
