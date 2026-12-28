//! On which page a section begins, and where its text stands on one that it does not
//! fill.
use mote::{layout::DocumentTextPlan, render, source::FileAssetResolver};

fn plan(source: &str) -> render::Rendered<DocumentTextPlan> {
    let document = mote::compile(source).unwrap();
    let resolver = FileAssetResolver::new(".").unwrap();
    render::plan_with_fonts(&document, &resolver, None, None).unwrap()
}
fn section(alignment: &str, content: &str) -> String {
    format!("#section(properties = {{ vertical_alignment = \"{alignment}\" }})[\n{content}\n]\n")
}
/// The tops of the lines of each page.
fn tops(source: &str) -> Vec<Vec<f64>> {
    plan(source)
        .output
        .pages
        .iter()
        .map(|page| page.lines.iter().map(|line| line.top).collect())
        .collect()
}

#[test]
fn the_free_room_of_a_page_is_divided_above_its_text() {
    let content = "First.\n\nSecond.";
    let top = tops(&section("top", content))[0].clone();
    let center = tops(&section("center", content))[0].clone();
    let bottom = tops(&section("bottom", content))[0].clone();
    assert!(center[0] > top[0] + 100.0);
    assert!((bottom[0] - top[0] - 2.0 * (center[0] - top[0])).abs() < 1e-6);
    assert!((center[1] - center[0] - (top[1] - top[0])).abs() < 1e-6);
}

#[test]
fn every_page_of_the_section_is_aligned_but_one_with_a_footnote() {
    let long = vec!["A paragraph."; 40].join("\n\n");
    let pages = tops(&section("bottom", &long));
    assert_eq!(pages.len(), 2);
    assert!(pages[0][0] < pages[1][0] - 100.0);
    let noted = "Text#footnote[Note].";
    assert_eq!(
        tops(&section("center", noted))[0][0],
        tops(&section("top", noted))[0][0]
    );
}

#[test]
fn justified_text_is_drawn_at_the_top_with_a_warning() {
    let justified = plan(&section("justified", "Text."));
    assert!(
        justified
            .warnings
            .iter()
            .any(|warning| warning.contains("is drawn as \"top\""))
    );
}

#[test]
fn a_section_drops_from_its_first_space_that_of_the_paragraph_before() {
    let sections = |space: u8| {
        format!(
            "#section[\nOne.\n]\n#section(properties = {{ start = \"next_page\" }})[\n#paragraph(spacing = {{ before = pt({space}) }})[Two.]\n]\n"
        )
    };
    let top = |space: u8| tops(&sections(space))[1][0];
    assert!((top(8) - top(0)).abs() < 1e-6);
    assert!((top(20) - top(0) - 12.0).abs() < 1e-6);
}

#[test]
fn a_section_begins_on_a_page_of_the_stated_parity() {
    let source = "#footer[#page_number()]\n#section[\nOne.\n]\n#section(properties = { start = \"odd_page\" })[\nThree.\n]\n#section(properties = { start = \"even_page\" }, page_numbering = { restart = true, start = 7 })[\nEight.\n]\n";
    let pages = plan(source).output.pages;
    let described: Vec<_> = pages
        .iter()
        .map(|page| (page.page_number, page.is_left_empty, page.lines.len()))
        .collect();
    assert_eq!(
        described,
        [(1, false, 2), (2, true, 0), (3, false, 2), (8, false, 2)]
    );
}

#[test]
fn a_section_goes_on_in_the_next_column_of_equal_columns() {
    let section = |start: &str| {
        format!(
            "#section(properties = {{ start = \"{start}\" }}, columns = {{ count = 2 }})[\nText.\n]\n"
        )
    };
    let source = section("next_page") + &section("next_column");
    let pages = plan(&source).output.pages;
    assert_eq!(pages.len(), 1);
    let lines = &pages[0].lines;
    assert_eq!(lines[0].top, lines[1].top);
    assert!(lines[1].line.x > lines[0].line.x + 100.0);
}
