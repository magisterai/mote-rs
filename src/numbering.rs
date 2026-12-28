//! The numbers and the bullets of lists.
use crate::model::{Properties, Value};

/// The bullet of an item, which it or its list states. The signs and the
/// numbers of Markdown stand for the usual disc.
pub(crate) fn bullet(item: &Properties, list: &Properties) -> String {
    let stated = [item, list]
        .iter()
        .map(|attributes| crate::properties::text(attributes, "marker"))
        .map(|marker| without_task(&marker).to_owned())
        .find(|marker| !is_markdown(marker));
    stated.unwrap_or_else(|| "•".into())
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
