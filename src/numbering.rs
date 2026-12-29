//! The numbers and the bullets of lists.
use crate::model::{Properties, Value};

/// The bullets of the levels of a list in a document, which repeat, as in Word.
const BY_LEVEL: [&str; 3] = ["•", "o", "▪"];

pub(crate) fn bullet_of_level(level: usize) -> &'static str {
    BY_LEVEL[level % BY_LEVEL.len()]
}

/// The bullet that an item or its list states. The signs and the numbers of Markdown
/// state none.
pub(crate) fn bullet(item: &Properties, list: &Properties) -> Option<String> {
    [item, list]
        .iter()
        .map(|attributes| crate::properties::text(attributes, "marker"))
        .map(|marker| without_task(&marker).to_owned())
        .find(|marker| !is_markdown(marker))
}

fn is_markdown(marker: &str) -> bool {
    let is_number =
        |digits: &str| !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit());
    matches!(marker, "" | "-" | "+" | "*") || marker.strip_suffix('.').is_some_and(is_number)
}

/// The marker of a Markdown item without the box of its task.
fn without_task(marker: &str) -> &str {
    let marker = marker.trim();
    ["[ ]", "[x]", "[X]"]
        .iter()
        .find_map(|task| marker.strip_suffix(task))
        .map_or(marker, str::trim_end)
}

/// The bullets that Word and PowerPoint offer, and the signs of Wingdings that stand for them.
const WINGDINGS: [(&str, char); 5] = [
    ("▪", '\u{f0a7}'),
    ("❖", '\u{f076}'),
    ("➢", '\u{f0d8}'),
    ("✓", '\u{f0fc}'),
    ("❑", '\u{f071}'),
];
/// The bullet of Word, in the font Symbol.
const DISC: char = '\u{f0b7}';

/// The font in which Office has a bullet, and its sign there.
pub(crate) fn office_bullet(bullet: &str, is_slide: bool) -> (Option<&'static str>, String) {
    match bullet {
        "•" if is_slide => (Some("Arial"), bullet.into()),
        "•" => (Some("Symbol"), DISC.into()),
        "o" => (Some("Courier New"), bullet.into()),
        // PowerPoint takes this one for a picture unless it stands in Wingdings.
        "✔" if is_slide => office_bullet("✓", is_slide),
        _ => match WINGDINGS.iter().find(|(sign, _)| *sign == bullet) {
            Some((_, sign)) => (Some("Wingdings"), (*sign).into()),
            None => (bullet_font(bullet), bullet.into()),
        },
    }
}

/// The character that a sign of Symbol or Wingdings stands for.
pub(crate) fn plain_sign(sign: char) -> char {
    let of_wingdings = WINGDINGS.iter().find(|(_, own)| *own == sign);
    match of_wingdings {
        Some((plain, _)) => plain.chars().next().unwrap_or(sign),
        None if sign == DISC => '•',
        None => sign,
    }
}

/// The font that sets a bullet which the font of the text may lack. Office brings
/// both along, so that every reader sees the same sign.
pub(crate) fn bullet_font(bullet: &str) -> Option<&'static str> {
    let is_common = |character: char| crate::measurement::win_ansi(character).is_some();
    if bullet.chars().all(is_common) {
        None
    } else if bullet.chars().all(|sign| "▪▫■□◦○●►→˂˃".contains(sign)) {
        Some("Arial")
    } else {
        Some("Segoe UI Symbol")
    }
}

/// Word alphabetic counters repeat a letter after each alphabet: z, aa, bb.
pub(crate) fn format_counter(number: u64, format: &str) -> Result<String, &'static str> {
    let format = format.trim().to_lowercase();
    let lower = matches!(format.as_str(), "lower_alpha" | "lower_roman");
    let mut text = match format.as_str() {
        "lower_alpha" | "upper_alpha" if number > 0 => {
            let count = (number - 1) / 26 + 1;
            if count > 16_384 {
                return Err("numbering marker exceeds 16384 characters");
            }
            let letter = char::from(b'A' + ((number - 1) % 26) as u8);
            letter.to_string().repeat(count as usize)
        }
        "lower_roman" | "upper_roman" if number > 0 => {
            if number / 1000 > 16_384 {
                return Err("numbering marker exceeds 16384 characters");
            }
            let mut remaining = number;
            let mut text = String::new();
            for (value, digits) in [
                (1000, "M"),
                (900, "CM"),
                (500, "D"),
                (400, "CD"),
                (100, "C"),
                (90, "XC"),
                (50, "L"),
                (40, "XL"),
                (10, "X"),
                (9, "IX"),
                (5, "V"),
                (4, "IV"),
                (1, "I"),
            ] {
                while remaining >= value {
                    text.push_str(digits);
                    remaining -= value;
                }
            }
            text
        }
        _ => number.to_string(),
    };
    if lower {
        text.make_ascii_lowercase();
    }
    Ok(text)
}

/// What follows the last part of the number of a heading: the separator, unless it is stated.
pub(crate) fn ending(numbering: &Properties, separator: &str) -> String {
    numbering
        .get("ending")
        .map_or_else(|| separator.into(), Value::to_text)
}
