//! The effects of text beside its font: capitals, the space between letters, opacity and
//! a shadow.
use crate::{
    casing,
    layout::{LayoutStyleResolver, TextStyle},
    model::{Content, Document, Element, ElementKind, Properties, Unit, Value},
    properties::{number, object, text},
};
use std::borrow::Cow;

/// The attributes of the effects, in spans, in the runs of styles and in the `text` of
/// boxes and shapes.
pub(crate) const ATTRIBUTES: [&str; 4] = ["capitalization", "letter_spacing", "opacity", "shadow"];
pub(crate) const CAPITALIZATIONS: [&str; 4] = ["default", "upper", "lower", "words"];

/// What the Word output learns of a text with an opacity or a shadow, which Word states
/// with its color and scales by its size.
pub(crate) const SIZE: &str = "__effect_size";
pub(crate) const COLOR: &str = "__effect_color";

/// How the letters of a text are written, whatever its source has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Capitalization {
    #[default]
    Default,
    Upper,
    Lower,
    /// The first letter of each word is a capital.
    Words,
}
impl Capitalization {
    fn of(properties: &Properties) -> Option<Self> {
        Some(match text(properties, "capitalization").as_str() {
            "default" => Self::Default,
            "upper" => Self::Upper,
            "lower" => Self::Lower,
            "words" => Self::Words,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextShadow {
    pub color: String,
    /// From 0 to 255.
    pub alpha: u8,
    /// The way from the text to its shadow in points.
    pub offset: [f64; 2],
    /// Three times the deviation of the Gaussian that blurs it.
    pub blur: f64,
}
impl TextShadow {
    /// How far the shadow reaches beyond the letters, above them and below them.
    pub fn reach(&self) -> [f64; 2] {
        let down = self.offset[1];
        [self.blur - down, self.blur + down].map(|reach| reach.max(0.0))
    }
    fn of(shadow: &Properties) -> Self {
        let points = |name: &str, fallback: f64| {
            crate::drawings::length_in_drawing_units(shadow.get(name))
                .map_or(fallback, |units| units as f64 / 12700.0)
        };
        let color = crate::properties::hex_color(&text(shadow, "color"));
        let angle = number(shadow, "angle")
            .unwrap_or(DEFAULT_ANGLE)
            .to_radians();
        let distance = points("distance", DEFAULT_DISTANCE);
        Self {
            color: color.unwrap_or_else(|| "000000".into()),
            alpha: alpha(number(shadow, "opacity").unwrap_or(DEFAULT_OPACITY)),
            offset: [distance * angle.cos(), distance * angle.sin()],
            blur: points("blur", DEFAULT_BLUR).max(0.0),
        }
    }
}
/// The shadow of a text is as that of a shape where it states nothing.
const DEFAULT_ANGLE: f64 = 270.0;
const DEFAULT_DISTANCE: f64 = 2.0;
const DEFAULT_BLUR: f64 = 4.0;
const DEFAULT_OPACITY: f64 = 35.0;

/// An opacity in percent, or a share up to one, from 0 to 255.
pub(crate) fn alpha(percent: f64) -> u8 {
    let percent = if percent <= 1.0 {
        percent * 100.0
    } else {
        percent
    };
    (percent.clamp(0.0, 100.0) * 2.55).round() as u8
}

/// Applies the effects that some run formatting states.
pub(crate) fn apply(style: &mut TextStyle, properties: &Properties, is_document: bool) {
    if let Some(capitalization) = Capitalization::of(properties) {
        style.capitalization = capitalization;
    }
    if let Some(units) = crate::drawings::length_in_drawing_units(properties.get("letter_spacing"))
    {
        // Word counts in twentieths of a point, and PowerPoint in hundredths.
        let step = if is_document { 50.0 } else { 10.0 };
        style.spacing.added = ((units as f64 / 12.7 / step).round() * step) as i32;
    }
    if let Some(opacity) = number(properties, "opacity") {
        style.alpha = alpha(opacity);
    }
    if let Some(shadow) = object(properties, "shadow") {
        style.shadow = Some(TextShadow::of(shadow));
    }
}

/// Word scales the shadow of a text by its size, as its exports show for eleven sizes.
pub(crate) fn word_scale(size: f64) -> f64 {
    (size.max(1.0) / 72.0).powf(0.7)
}
/// PowerPoint does as well, and draws it a little nearer.
pub(crate) fn slide_scale(size: f64) -> f64 {
    0.95 * word_scale(size)
}

/// Writes the letters that a text states as small ones, or as capitals at the beginning
/// of its words, for which Office has no setting. Capitals throughout stay as they are.
/// The Word output also learns the size and the color of each text with an effect.
pub(crate) fn resolved(document: &Document, for_word: bool) -> Cow<'_, Document> {
    let is_effective = |properties: &Properties| {
        ATTRIBUTES.iter().any(|name| properties.contains_key(*name))
            || object(properties, "run")
                .is_some_and(|run| ATTRIBUTES.iter().any(|name| run.contains_key(*name)))
    };
    let is_styled = document
        .styles
        .values()
        .any(|style| is_effective(&style.properties));
    if !is_styled
        && !stated(&document.content)
        && !document.sections.iter().any(|section| {
            stated(&section.content) || section.stories().any(|story| stated(&story.content))
        })
    {
        return Cow::Borrowed(document);
    }
    let mut output = document.clone();
    let writer = Writer {
        styles: LayoutStyleResolver::new(document),
        for_word,
        is_styled,
    };
    let base = writer.styles.default_text();
    let mut write = |content: &mut Vec<Content>| writer.write(content, &base, &mut false);
    write(&mut output.content);
    for section in &mut output.sections {
        write(&mut section.content);
        section.story_contents_mut().for_each(&mut write);
    }
    Cow::Owned(output)
}

/// Whether some content states an effect.
fn stated(content: &[Content]) -> bool {
    content
        .iter()
        .any(|node| matches!(node, Content::Element(element) if states(element)))
}

/// Whether an element or its content states one. The attributes of a frame are none of its text.
fn states(element: &Element) -> bool {
    let attributes = match element.kind {
        ElementKind::Box | ElementKind::Shape => object(&element.attributes, "text"),
        ElementKind::Span => Some(&element.attributes),
        _ => None,
    };
    attributes
        .is_some_and(|attributes| ATTRIBUTES.iter().any(|name| attributes.contains_key(*name)))
        || stated(&element.children)
}

struct Writer<'document> {
    styles: LayoutStyleResolver<'document>,
    for_word: bool,
    /// Whether some style states an effect, so that any block may have one.
    is_styled: bool,
}
impl Writer<'_> {
    /// Writes the letters of some content in an inherited style. `within_word` holds
    /// whether the last character was one of a word.
    fn write(&self, content: &mut [Content], inherited: &TextStyle, within_word: &mut bool) {
        for node in content {
            let element = match node {
                Content::Text(text) => {
                    *text = written(text, inherited.capitalization, within_word);
                    continue;
                }
                Content::Element(element) => element,
            };
            match element.kind {
                ElementKind::Math | ElementKind::Raw | ElementKind::Chart => continue,
                ElementKind::LineBreak | ElementKind::Tab => *within_word = false,
                _ => {}
            }
            let is_block = element.is_block() || element.kind.is_table_part();
            if is_block && self.leaves_plain(element, inherited) {
                continue;
            }
            let style = self.style(element, inherited);
            if self.for_word && element.kind == ElementKind::Span {
                note(element, &style);
            }
            if is_block {
                self.write(&mut element.children, &style, &mut false);
            } else {
                self.write(&mut element.children, &style, within_word);
            }
        }
    }

    /// Whether no text of a block has an effect, be it stated there or inherited.
    fn leaves_plain(&self, element: &Element, inherited: &TextStyle) -> bool {
        !self.is_styled
            && inherited.capitalization == Capitalization::Default
            && inherited.alpha == 255
            && inherited.shadow.is_none()
            && !states(element)
    }

    /// The style of the text within an element.
    fn style(&self, element: &Element, inherited: &TextStyle) -> TextStyle {
        let mut style = match element.kind {
            ElementKind::Paragraph | ElementKind::Heading => {
                let own = (*self.styles.paragraph(element).text).clone();
                TextStyle {
                    // The text of a frame inherits from its frame as well.
                    capitalization: match own.capitalization {
                        Capitalization::Default => inherited.capitalization,
                        own => own,
                    },
                    alpha: own.alpha.min(inherited.alpha),
                    shadow: own.shadow.clone().or_else(|| inherited.shadow.clone()),
                    ..own
                }
            }
            ElementKind::Box | ElementKind::Shape => {
                let mut style = inherited.clone();
                let attributes = crate::drawings::text_attributes(&element.attributes);
                self.styles.apply_run(&mut style, &attributes);
                style
            }
            _ if element.is_block() => inherited.clone(),
            _ => (*self.styles.inline(element, &inherited.clone().into())).clone(),
        };
        // An explicit default ends what the text inherits.
        if element.kind == ElementKind::Span
            && let Some(capitalization) = Capitalization::of(&element.attributes)
        {
            style.capitalization = capitalization;
        }
        style
    }
}

fn note(element: &mut Element, style: &TextStyle) {
    if style.alpha == 255 && style.shadow.is_none() {
        return;
    }
    let size = Value::Length {
        value: style.full_size(),
        unit: Unit::Point,
    };
    element.attributes.insert(SIZE.into(), size);
    let color = Value::String(format!("#{}", style.color));
    element.attributes.insert(COLOR.into(), color);
}

fn written(text: &str, capitalization: Capitalization, within_word: &mut bool) -> String {
    let written = match capitalization {
        Capitalization::Default | Capitalization::Upper => text.to_owned(),
        Capitalization::Lower => casing::convert(text, false),
        Capitalization::Words => {
            let mut within = *within_word;
            text.chars()
                .map(|character| {
                    let begins = !within;
                    within = is_of_word(character, within);
                    if begins && character.is_lowercase() {
                        casing::convert(&character.to_string(), true)
                    } else {
                        character.to_string()
                    }
                })
                .collect()
        }
    };
    for character in text.chars() {
        *within_word = is_of_word(character, *within_word);
    }
    written
}

/// Whether a word goes on after a character. An apostrophe within it does not end it.
fn is_of_word(character: char, within_word: bool) -> bool {
    character.is_alphanumeric() || within_word && matches!(character, '\'' | '’')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_begins_after_what_is_no_letter_and_may_go_on_in_the_next_run() {
        let mut within = false;
        let mut words = |text: &str| written(text, Capitalization::Words, &mut within);
        assert_eq!(
            words("it's a well-known NASA pro"),
            "It's A Well-Known NASA Pro"
        );
        assert_eq!(words("ject of élan"), "ject Of Élan");
        assert_eq!(
            written("Straße ÉA", Capitalization::Lower, &mut false),
            "straße éa"
        );
    }
}
