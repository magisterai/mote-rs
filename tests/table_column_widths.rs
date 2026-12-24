//! The widths of the columns of a table in a document, which its longest words may widen.
use mote::{render, source::FileAssetResolver};

/// The horizontal positions of the first glyphs of the first row.
fn starts(attributes: &str, widths: [u32; 3], words: [&str; 3]) -> Vec<f64> {
    let cells: String = widths
        .iter()
        .zip(words)
        .map(|(width, word)| format!("#cell(width = pt({width}))[{word}] "))
        .collect();
    let source = format!("#table({attributes})[#row[{cells}]]");
    let document = mote::compile(&source).unwrap();
    let resolver = FileAssetResolver::new(".").unwrap();
    let plan = render::plan_with_fonts(&document, &resolver, None, None).unwrap();
    let page = &plan.output.pages[0];
    let top = page.lines[0].top;
    page.lines
        .iter()
        .filter(|line| (line.top - top).abs() < 0.01)
        .map(|line| line.line.x)
        .collect()
}

fn widths(starts: &[f64]) -> [f64; 2] {
    [starts[1] - starts[0], starts[2] - starts[1]]
}

const WORDS: [&str; 3] = ["a", "incomprehensibility", "b"];

#[test]
fn a_column_holds_its_longest_word_at_the_expense_of_the_others() {
    let [first, second] = widths(&starts("width = pt(300)", [100, 40, 160], WORDS));
    assert!(first < 100.0 && first > 60.0, "{first}");
    assert!(second > 80.0, "{second}");
}

#[test]
fn a_fixed_table_keeps_the_widths_that_it_states() {
    let attributes = "width = pt(300), layout = \"fixed\"";
    let [first, second] = widths(&starts(attributes, [100, 40, 160], WORDS));
    assert!((first - 100.0).abs() < 0.01 && (second - 40.0).abs() < 0.01);
}

#[test]
fn a_table_without_a_width_grows_by_what_the_word_needs() {
    let [first, second] = widths(&starts("", [100, 40, 160], WORDS));
    assert!((first - 100.0).abs() < 0.01 && second > 80.0);
}
