//! The rows of a table in a document: the margins that they share, the borders between
//! them, their division, and the text that their cells pass on. The table-row-margins,
//! table-thick-borders, table-crossing-borders, table-row-continuation, table-nested-lists
//! and table-narrow-columns probes show each in Word.
use mote::{
    layout::{PageOperation, RuleRole, TextPage},
    render,
    source::FileAssetResolver,
};

fn pages(source: &str) -> Vec<TextPage> {
    let document = mote::compile(source).unwrap();
    let resolver = FileAssetResolver::new(".").unwrap();
    let plan = render::plan(&document, &resolver, None).unwrap();
    assert_eq!(plan.warnings, Vec::<String>::new());
    plan.output.pages
}

/// The text of a page, each line with its top.
fn lines(page: &TextPage) -> Vec<(String, f64)> {
    page.lines
        .iter()
        .map(|line| {
            let fragments = line.line.fragments.iter();
            let text = fragments.map(|fragment| fragment.text.as_str()).collect();
            (text, line.top)
        })
        .collect()
}

fn top(page: &TextPage, text: &str) -> f64 {
    let lines = lines(page);
    let line = lines.iter().find(|(line, _)| line.contains(text));
    line.unwrap_or_else(|| panic!("{text} in {lines:?}")).1
}

fn assert_near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 0.06, "{actual} {expected}");
}

#[test]
fn the_cells_of_a_row_share_their_largest_margin() {
    let source = "#table[#row[#cell(margin = { top = pt(20) })[One]#cell[Two]]]";
    let page = &pages(source)[0];
    assert_near(top(page, "One"), top(page, "Two"));
}

fn second_row(first: &str, second: &str) -> f64 {
    let source = format!(
        "#table(borders = {{ all = {{ style = 'none' }} }})[#row[#cell{first}[One]]#row[#cell{second}[Two]]]"
    );
    let page = &pages(&source)[0];
    top(page, "Two") - top(page, "One")
}

#[test]
fn only_the_top_border_of_the_next_row_takes_room_between_two() {
    let border = |side: &str| {
        format!(
            "(borders = {{ {side} = {{ style = 'single', width = pt(3), color = '#000000' }} }})"
        )
    };
    let plain = second_row("", "");
    assert_near(second_row(&border("bottom"), ""), plain);
    assert_near(second_row("", &border("top")), plain + 3.0);
}

#[test]
fn a_wide_border_is_drawn_into_the_next_row_and_over_narrower_ones() {
    let source = "#table(borders = { all = { style = 'single', width = pt(1), color = '#00FF00' } })[
#row[#cell(borders = { bottom = { style = 'single', width = pt(6), color = '#FF0000' } })[One]#cell[Two]]
#row[#cell[Three]#cell[Four]]
]";
    let page = &pages(source)[0];
    let borders: Vec<_> = page
        .operations
        .iter()
        .filter_map(|operation| match operation {
            PageOperation::Stroke { rule, .. } if rule.role == RuleRole::TableBorder => Some(rule),
            _ => None,
        })
        .collect();
    let wide = borders.iter().position(|rule| rule.width == 6.0).unwrap();
    let [start, end] = [borders[wide].start, borders[wide].end];
    // The narrower border beside it begins at the same height.
    let beside =
        |rule: &&&mote::layout::Rule| rule.start[1] == rule.end[1] && rule.start[0] == end[0];
    let tops: Vec<_> = borders
        .iter()
        .filter(beside)
        .map(|rule| rule.start[1] - 0.5)
        .collect();
    assert!(tops.contains(&(start[1] - 3.0)), "{tops:?}");
    let crossed = borders
        .iter()
        .position(|rule| rule.start[0] == rule.end[0] && rule.start[0] == end[0]);
    assert!(crossed.unwrap() < wide);
}

#[test]
fn a_divided_row_leaves_the_space_after_a_paragraph_behind() {
    let resumed = |before: u32, after: u32| {
        let paragraphs: String = (0..60)
            .map(|index| format!("#paragraph(spacing = {{ before = pt({before}), after = pt({after}) }})[Line {index}]\n\n"))
            .collect();
        let pages = pages(&format!("#table[#row[#cell[\n{paragraphs}]]]"));
        lines(&pages[1])[0].1
    };
    let close = resumed(0, 0);
    assert_near(resumed(0, 10), close);
    assert_near(resumed(4, 10), close);
    assert_near(resumed(10, 4), close + 6.0);
}

#[test]
fn a_nested_list_has_the_text_of_its_cell() {
    let style = "#style \"Slanted\" (type = \"table\", table = { text = { italic = true } })";
    let table = "#table(style = \"Slanted\")[#row[#cell[\n- Outer\n  - Inner\n]]]";
    let page = &pages(&format!("{style}\n\n{table}"))[0];
    let slanted: Vec<_> = page
        .lines
        .iter()
        .flat_map(|line| &line.line.fragments)
        .filter(|fragment| ["Outer", "Inner"].contains(&fragment.text.as_str()))
        .map(|fragment| fragment.style.measurement.variant)
        .collect();
    assert_eq!(slanted, [mote::measurement::FontVariant::Italic; 2]);
}

#[test]
fn a_column_is_as_narrow_as_its_text() {
    let source = "#table[#row[#cell(margin = { horizontal = pt(6) })[1]#cell[Two]]]";
    let page = &pages(source)[0];
    let starts: Vec<_> = page.lines.iter().map(|line| line.line.x).collect();
    assert!(starts[1] - starts[0] < 20.0, "{starts:?}");
}

#[test]
fn a_page_without_a_header_begins_at_its_margin() {
    let first = |header: &str| {
        let source = format!("#document(margin = {{ top = pt(20) }})\n{header}\nText.");
        let page = &pages(&source)[0];
        top(page, "Text.")
    };
    assert_near(first(""), 20.0);
    assert!(first("#header[Head]") > 36.0);
}

#[test]
fn a_row_that_is_kept_with_the_next_moves_with_it() {
    let table = |kept: usize| {
        let rows: String = (1..=60)
            .map(|row| {
                let keep = if row == kept {
                    "#paragraph(keep_with_next = true)"
                } else {
                    "#paragraph"
                };
                format!("#row[#cell[{keep}[Row {row}.]]]\n")
            })
            .collect();
        let pages = pages(&format!("#table[\n{rows}]"));
        lines(&pages[0]).len()
    };
    let plain = table(0);
    assert_eq!(table(plain), plain - 1);
    assert_eq!(table(plain - 2), plain);
}

#[test]
fn a_cell_of_several_columns_decides_the_one_that_is_open() {
    let source = "#table(layout = 'fixed')[
#row[#cell(width = pt(60))[A]#cell(width = pt(200), colspan = 2)[B]]
#row[#cell(colspan = 2, width = pt(100))[C]#cell[D]]
]";
    let page = &pages(source)[0];
    let left = |text: &str| {
        let line = page
            .lines
            .iter()
            .find(|line| line.line.fragments[0].text == text);
        line.unwrap().line.x
    };
    assert_near(left("B") - left("A"), 60.0);
    assert_near(left("D") - left("C"), 100.0);
}
