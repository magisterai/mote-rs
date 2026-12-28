//! What Word draws besides plain letters: checkboxes, dividers, the lines between
//! columns, list markers, and runs whose style meets that of a table.
#[allow(dead_code)]
#[path = "docx/support.rs"]
mod package_support;
use mote::{
    layout::{ListMarkerKind, PageOperation, Rule, RuleRole, TextPage},
    render::plan,
    source::FileAssetResolver,
};

fn page(source: &str) -> TextPage {
    let resolver = FileAssetResolver::new(".").unwrap();
    let document = mote::compile(source).unwrap();
    plan(&document, &resolver, None)
        .unwrap()
        .output
        .pages
        .remove(0)
}

fn rule(page: &TextPage, role: RuleRole) -> &Rule {
    page.operations
        .iter()
        .find_map(|operation| match operation {
            PageOperation::Rule(rule) if rule.role == role => Some(rule),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_checkbox_in_a_sentence_is_drawn_as_a_box_in_the_colour_of_the_text() {
    let page =
        page("#span(color='#ff0000')[Before #checkbox(checked=true)] and #checkbox() after.");
    let boxes: Vec<_> = page
        .operations
        .iter()
        .filter_map(|operation| match operation {
            PageOperation::ListMarker(marker) => {
                assert_eq!(marker.kind, ListMarkerKind::Task);
                Some((marker.checked, marker.color.to_lowercase()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(boxes.len(), 2);
    assert_eq!(boxes[0], (true, "ff0000".into()));
    assert!(!boxes[1].0 && boxes[1].1 != "ff0000");
    let text: String = page
        .text_lines()
        .flat_map(|line| &line.fragments)
        .map(|fragment| fragment.text.as_str())
        .collect();
    assert!(!text.contains('['), "{text}");
}

#[test]
fn a_divider_is_the_lower_border_of_an_empty_line() {
    let page = page("- Item\n\n---\n\nAfter");
    let divider = rule(&page, RuleRole::Divider);
    assert_eq!(divider.width, 0.5);
    let lines: Vec<_> = page.text_lines().collect();
    let [above, below] = [lines[0].baseline, lines[1].baseline].map(|line| line - divider.start[1]);
    assert!(above < -6.0 && below > 8.0, "{above} {below}");
}

#[test]
fn the_line_between_columns_holds_the_first_line_of_the_block_after_a_break() {
    let source = |after: &str| {
        format!(
            "#section(columns={{count=2,separator=true}})[Left\n\n#break(type='column')\n\n{after}]"
        )
    };
    let length = |after: &str| {
        let page = page(&source(after));
        let line = rule(&page, RuleRole::ColumnSeparator);
        line.end[1] - line.start[1]
    };
    let (small, large) = (
        length("#paragraph[#span(size=pt(8))[Right]]"),
        length("# Right"),
    );
    assert!(large > small && small > 24.0, "{small} {large}");
}

#[test]
fn a_run_states_the_toggles_of_its_style_and_a_marker_has_the_format_of_its_row() {
    let parts = package_support::package(
        "#style(name='Plain',type='character',run={bold=false})\n#style(name='Grid',type='table',table={first_row={text={bold=true,color='#ffffff'}}})\n#table(style='Grid')[#row[#cell[#span(style='Plain')[Code]]#cell[#list[#item[Item]]]]#row[#cell[a]#cell[b]]]",
    );
    let body = &parts["word/document.xml"];
    assert!(
        body.contains(r#"<w:rStyle w:val="Plain"/><w:b w:val="0"/><w:bCs w:val="0"/>"#),
        "{body}"
    );
    assert!(
        body.contains(r#"</w:numPr><w:rPr><w:b/><w:bCs/><w:color w:val="FFFFFF"/></w:rPr>"#),
        "{body}"
    );
}

#[test]
fn word_keeps_the_format_of_a_caption_number_and_of_a_reference_to_it() {
    let parts = package_support::package(
        "#figure(kind='table',numbering={enabled=true,id='t',label='Table'})[#label('one')\n\n|a|\n|-|\n|b|\n\n#caption[Text]]\n\nSee #ref(target='one',display='number').",
    );
    let body = &parts["word/document.xml"];
    for field in [" SEQ ", " REF "] {
        let instruction = &body[body.find(field).expect(field)..];
        let end = instruction.find('"').unwrap();
        assert!(
            instruction[..end].contains(r"\* MERGEFORMAT"),
            "{}",
            &instruction[..end]
        );
    }
}

#[test]
fn a_justified_line_narrows_its_spaces_by_a_quarter_at_most_for_one_more_word() {
    let text = "The water board measured the minutes of the previous session because of it";
    let lines = |right: f64| {
        let source = format!(
            "#document(default_font='Helvetica',default_size=pt(11),margin={{left=pt(72),right=pt(72)}})\n#paragraph(alignment='justify',indent={{right=pt({right})}})[{text}]"
        );
        let page = page(&source);
        page.text_lines()
            .map(|line| line.x + line.width)
            .collect::<Vec<_>>()
    };
    // The text is 372.96 points wide, and stands in a column of 468.
    let narrowed = lines(97.0);
    assert_eq!(narrowed.len(), 1);
    assert!((narrowed[0] - 443.0).abs() < 0.1, "{narrowed:?}");
    assert_eq!(lines(99.0).len(), 2);
}

#[test]
fn an_item_keeps_the_tab_stops_of_its_paragraph_in_the_word_file() {
    let parts = package_support::package(
        "- #paragraph(tabs={{position=inch(4),alignment='right',leader='dot'}})[Item#tab()42]",
    );
    assert!(parts["word/document.xml"].contains(r#"w:leader="dot""#));
}
