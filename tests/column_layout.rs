//! The columns of continuous sections, and what follows them.
use mote::{render, source::FileAssetResolver};

/// The text, the left edge, the top and the bottom of each line of the first page.
fn lines(source: &str) -> Vec<(String, f64, f64, f64)> {
    let document = mote::compile(source).unwrap();
    let resolver = FileAssetResolver::new(".").unwrap();
    let plan = render::plan_with_fonts(&document, &resolver, None, None).unwrap();
    plan.output.pages[0]
        .lines
        .iter()
        .map(|placed| {
            let text = placed
                .line
                .fragments
                .iter()
                .map(|fragment| fragment.text.as_str())
                .collect();
            (
                text,
                placed.line.x,
                placed.top,
                placed.top + placed.line.height,
            )
        })
        .collect()
}

fn section(content: &str) -> String {
    format!(
        "#section(columns = {{ count = 2 }}, properties = {{ start = \"continuous\" }})[\n{content}\n]\n\n"
    )
}

const PASSAGE: &str = "The words of this passage run on over several lines of a narrow column, \
    so that its lines may be shared between two columns of nearly equal height on the page.";

#[test]
fn every_section_is_balanced_whatever_the_others_hold() {
    let source = format!(
        "{}Between.\n\n{}Between.\n\n{}After.",
        section(PASSAGE),
        section("Alone."),
        section(PASSAGE)
    );
    let lines = lines(&source);
    let left = lines[0].1;
    for part in lines.split(|(text, ..)| text == "Between.") {
        let passage: Vec<_> = part
            .iter()
            .filter(|(text, ..)| !["After.", "Alone."].contains(&text.as_str()))
            .collect();
        if passage.is_empty() {
            continue;
        }
        let first = passage.iter().filter(|(_, x, ..)| *x == left).count();
        assert!(first * 2 - passage.len() <= 1, "{passage:?}");
    }
}

#[test]
fn the_text_after_a_column_break_stands_below_every_column() {
    let source = format!(
        "{}After.",
        section(&format!("{PASSAGE}\n\n#break(type = \"column\")\n\nShort."))
    );
    let lines = lines(&source);
    let after = lines.iter().find(|(text, ..)| text == "After.").unwrap().2;
    let deepest = lines
        .iter()
        .filter(|(text, ..)| text != "After.")
        .map(|(.., bottom)| *bottom)
        .fold(0.0, f64::max);
    assert!(after >= deepest, "{after} is above {deepest}");
}

#[test]
fn code_is_divided_between_words() {
    let lines = lines(&section(
        "Some words before `the code that follows them here` and several more words after it.",
    ));
    for word in ["code", "that", "follows"] {
        assert!(lines.iter().any(|(text, ..)| text.contains(word)), "{word}");
    }
}
