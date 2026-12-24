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

/// The widths of the first two columns of a table, of which the second states none.
fn beside_automatic(attributes: &str, stated: [u32; 2], text: &str) -> [f64; 2] {
    let [first, last] = stated;
    let source = format!(
        "#table({attributes})[#row[#cell(width = pt({first}))[a] #cell[{text}] #cell(width = pt({last}))[b]]]"
    );
    let document = mote::compile(&source).unwrap();
    let resolver = FileAssetResolver::new(".").unwrap();
    let plan = render::plan_with_fonts(&document, &resolver, None, None).unwrap();
    let lines = &plan.output.pages[0].lines;
    let top = lines[0].top;
    let starts: Vec<_> = lines
        .iter()
        .filter(|line| (line.top - top).abs() < 0.01)
        .map(|line| line.line.x)
        .collect();
    widths(&starts)
}

#[test]
fn a_column_of_no_stated_width_takes_what_the_others_leave() {
    let [first, second] = beside_automatic("width = pt(300)", [60, 40], "two");
    assert!((first - 60.0).abs() < 0.01 && (second - 200.0).abs() < 0.01);
    let [first, second] = beside_automatic("", [60, 40], "two");
    assert!((first - 60.0).abs() < 0.01 && second < 34.0, "{second}");
}

#[test]
fn stated_columns_give_way_to_the_longest_word_alone() {
    let text = "incomprehensibility of several lines";
    let [first, second] = beside_automatic("width = pt(300)", [150, 150], text);
    let [_, word] = beside_automatic("", [150, 150], "incomprehensibility");
    assert!((second - word).abs() < 0.1, "{second} {word}");
    assert!(first < 150.0, "{first}");
}
