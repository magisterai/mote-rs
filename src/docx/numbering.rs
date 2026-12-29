use super::{
    Error, check_attributes, list_layout::ListLayout, run_properties::RunFormatting,
    styles::Styles, values, xml,
};
use crate::{
    model::{Content, Element, ElementKind, Value},
    numbering::NumberSigns,
};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NumberFormat {
    Bullet,
    Decimal,
    LowerAlpha,
    UpperAlpha,
    LowerRoman,
    UpperRoman,
}

impl NumberFormat {
    fn from_name(name: &str) -> Result<Self, Error> {
        Ok(match name {
            "" | "decimal" => Self::Decimal,
            "bullet" => Self::Bullet,
            "lower_alpha" => Self::LowerAlpha,
            "upper_alpha" => Self::UpperAlpha,
            "lower_roman" => Self::LowerRoman,
            "upper_roman" => Self::UpperRoman,
            _ => return Err(Error::Unsupported(format!("numbering format {name:?}"))),
        })
    }

    fn word_name(self) -> &'static str {
        match self {
            Self::Bullet => "bullet",
            Self::Decimal => "decimal",
            Self::LowerAlpha => "lowerLetter",
            Self::UpperAlpha => "upperLetter",
            Self::LowerRoman => "lowerRoman",
            Self::UpperRoman => "upperRoman",
        }
    }
}

#[derive(PartialEq, Eq)]
struct NumberingDefinition {
    format: NumberFormat,
    kind: DefinitionKind,
}

/// The bullet of the items of a list, which is the one of their level where none is stated.
#[derive(PartialEq, Eq)]
pub(super) struct ListBullet {
    pub stated: Option<String>,
    /// Whether the list stands on a page without a body, where it is as on a slide.
    pub is_slide: bool,
}

impl ListBullet {
    fn at_level(&self, level: u8) -> (Option<&'static str>, String) {
        let of_level = crate::numbering::bullet_of_level(usize::from(level));
        let bullet = self.stated.as_deref().unwrap_or(of_level);
        crate::numbering::office_bullet(bullet, self.is_slide)
    }
}

#[derive(PartialEq, Eq)]
enum ListMarker {
    Bullet(ListBullet),
    Number(NumberSigns),
}

#[derive(PartialEq, Eq)]
enum DefinitionKind {
    List {
        layout: ListLayout,
        marker: ListMarker,
    },
    Heading {
        separator: String,
        ending: String,
    },
}

enum SequenceMode {
    Continue,
    Restart,
    RestartWithStartOverride,
}

struct NumberingInstance {
    definition: usize,
    level: u8,
    start: i64,
    restart: bool,
}

#[derive(Default)]
pub(super) struct Numbering {
    definitions: Vec<NumberingDefinition>,
    instances: Vec<NumberingInstance>,
    continued: BTreeMap<(usize, String), usize>,
}

impl Numbering {
    pub fn for_list(
        &mut self,
        list: &Element,
        bullet: ListBullet,
        layout: ListLayout,
        level: u8,
    ) -> Result<usize, Error> {
        let ordered = list.kind == ElementKind::OrderedList;
        let format = if ordered {
            NumberFormat::from_name(
                &list
                    .attributes
                    .get("format")
                    .map(Value::to_text)
                    .unwrap_or_default(),
            )?
        } else {
            NumberFormat::Bullet
        };
        let marker = if format == NumberFormat::Bullet {
            ListMarker::Bullet(bullet)
        } else {
            ListMarker::Number(NumberSigns::of(list))
        };
        let definition = self.definition_identifier(NumberingDefinition {
            format,
            kind: DefinitionKind::List { layout, marker },
        });
        let identity = list
            .attributes
            .get("id")
            .map(Value::to_text)
            .unwrap_or_default();
        let restart = list
            .attributes
            .get("restart")
            .map(values::boolean)
            .transpose()?
            .unwrap_or(identity.is_empty());
        let start = if ordered { ordered_start(list)? } else { 1 };
        let identity = if identity.is_empty() {
            format!("level:{level}")
        } else {
            identity
        };
        let mode = if ordered && restart {
            SequenceMode::RestartWithStartOverride
        } else {
            SequenceMode::Continue
        };
        Ok(self.instance_identifier(definition, identity, level, start, mode))
    }

    pub fn for_heading(&mut self, heading: &Element, level: u8) -> Result<Option<usize>, Error> {
        let Some(numbering) = heading.attributes.get("numbering") else {
            return Ok(None);
        };
        let numbering = values::object(numbering)?;
        check_attributes(
            numbering,
            &[
                "enabled",
                "id",
                "format",
                "separator",
                "ending",
                "start",
                "restart",
                "label",
                "prefix",
            ],
            "heading.numbering",
        );
        if !numbering
            .get("enabled")
            .map(values::boolean)
            .transpose()?
            .unwrap_or(true)
        {
            return Ok(None);
        }
        let format = NumberFormat::from_name(
            &numbering
                .get("format")
                .map(Value::to_text)
                .unwrap_or_default(),
        )?;
        if format == NumberFormat::Bullet {
            return Err(Error::Unsupported("bullet heading numbering".into()));
        }
        let separator = numbering
            .get("separator")
            .map(Value::to_text)
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| ".".into());
        let ending = crate::numbering::ending(numbering, &separator);
        let definition = self.definition_identifier(NumberingDefinition {
            format,
            kind: DefinitionKind::Heading { separator, ending },
        });
        let identity = numbering
            .get("id")
            .map(Value::to_text)
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| "headings".into());
        let start = numbering
            .get("start")
            .map(|value| positive_integer(value, "heading numbering start"))
            .transpose()?
            .unwrap_or(1);
        let restart = numbering
            .get("restart")
            .map(values::boolean)
            .transpose()?
            .unwrap_or(false);
        let mode = if restart {
            SequenceMode::Restart
        } else {
            SequenceMode::Continue
        };
        Ok(Some(self.instance_identifier(
            definition, identity, level, start, mode,
        )))
    }

    fn definition_identifier(&mut self, definition: NumberingDefinition) -> usize {
        match self
            .definitions
            .iter()
            .position(|candidate| *candidate == definition)
        {
            Some(index) => index + 1,
            None => {
                self.definitions.push(definition);
                self.definitions.len()
            }
        }
    }

    fn instance_identifier(
        &mut self,
        definition: usize,
        identity: String,
        level: u8,
        start: i64,
        mode: SequenceMode,
    ) -> usize {
        let key = (definition, identity);
        if matches!(mode, SequenceMode::Continue)
            && let Some(identifier) = self.continued.get(&key)
        {
            return *identifier;
        }
        self.instances.push(NumberingInstance {
            definition,
            level,
            start,
            restart: matches!(mode, SequenceMode::RestartWithStartOverride),
        });
        let identifier = self.instances.len();
        self.continued.insert(key, identifier);
        identifier
    }

    pub fn write(&self) -> Result<String, Error> {
        let mut content = String::new();
        for (index, definition) in self.definitions.iter().enumerate() {
            content.push_str(&format!(
                "<w:abstractNum w:abstractNumId=\"{}\">",
                index + 1
            ));
            for level in 0..9 {
                let format = definition.format.word_name();
                let mut font = String::new();
                let (label, properties) = match &definition.kind {
                    DefinitionKind::List { layout, marker } => {
                        let left = layout.left_at_level(level)?;
                        let label = match marker {
                            ListMarker::Bullet(bullet) => {
                                let (name, sign) = bullet.at_level(level);
                                if let Some(name) = name {
                                    font = format!(
                                        "<w:rPr><w:rFonts w:ascii=\"{name}\" w:hAnsi=\"{name}\" w:eastAsia=\"{name}\" w:cs=\"{name}\"/></w:rPr>"
                                    );
                                }
                                sign
                            }
                            ListMarker::Number(signs) => signs.about(&format!("%{}", level + 1)),
                        };
                        let properties = format!(
                            "{}<w:ind w:left=\"{left}\" w:hanging=\"{}\"/>",
                            layout.spacing(),
                            layout.hanging
                        );
                        (label, properties)
                    }
                    DefinitionKind::Heading { separator, ending } => {
                        let parts: Vec<_> =
                            (1..=level + 1).map(|index| format!("%{index}")).collect();
                        (
                            format!("{}{ending}", parts.join(separator)),
                            // The indent is that of the style of the heading.
                            String::new(),
                        )
                    }
                };
                content.push_str(&format!("<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/><w:lvlText w:val=\"{}\"/><w:lvlJc w:val=\"left\"/><w:pPr>{properties}</w:pPr>{font}</w:lvl>", xml::escape(&label)?));
            }
            content.push_str("</w:abstractNum>");
        }
        for (index, instance) in self.instances.iter().enumerate() {
            content.push_str(&format!(
                "<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"{}\"/>",
                index + 1,
                instance.definition
            ));
            if instance.restart || instance.start > 1 {
                content.push_str(&format!(
                    "<w:lvlOverride w:ilvl=\"{}\"><w:startOverride w:val=\"{}\"/></w:lvlOverride>",
                    instance.level, instance.start
                ));
            }
            content.push_str("</w:num>");
        }
        Ok(xml::word_part("numbering", &content))
    }
}

fn ordered_start(list: &Element) -> Result<i64, Error> {
    if let Some(value) = list.attributes.get("start") {
        return positive_integer(value, "numbering start");
    }
    let start = crate::numbering::start(list);
    positive_integer(&Value::Number(start as f64), "source list start")
}

fn positive_integer(value: &Value, context: &str) -> Result<i64, Error> {
    let number = values::number(value)?;
    if number.fract() != 0.0 || number < 1.0 || number > f64::from(i32::MAX) {
        return Err(Error::InvalidValue(format!(
            "{context} must be a positive Word integer"
        )));
    }
    Ok(number as i64)
}

/// The format of the paragraph mark of an item, in which Word draws its bullet or its number.
pub(super) fn item_mark(
    content: &[Content],
    text: &RunFormatting,
    styles: &Styles<'_>,
) -> Result<RunFormatting, Error> {
    let all = crate::numbering::formats_of_all(content)
        .into_iter()
        .try_fold(text.clone(), |formatting, element| {
            formatting.for_element(element, styles)
        })?;
    let mut mark = text.clone();
    mark.character_style = all.character_style;
    for name in ["font", "size", "color", "bold", "italic"] {
        match all.properties.get(name) {
            Some(value) => mark.properties.insert(name.into(), value.clone()),
            None => mark.properties.remove(name),
        };
    }
    Ok(mark)
}

/// Word draws the marker of an item in the format of the paragraph mark.
pub(super) fn marker_format(
    formatting: &RunFormatting,
    styles: &Styles<'_>,
) -> Result<String, Error> {
    let format = formatting.write(styles)?;
    Ok(if format.is_empty() {
        format
    } else {
        format!("<w:rPr>{format}</w:rPr>")
    })
}

pub(super) fn paragraph_reference(identifier: usize, level: u8) -> String {
    format!("<w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{identifier}\"/></w:numPr>")
}
