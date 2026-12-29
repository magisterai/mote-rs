//! Pictures and bullets within the text of a document.
use mote::{layout::PageOperation, render, source::FileAssetResolver};
use std::path::Path;

fn plan(source: &str) -> render::Rendered<mote::layout::DocumentTextPlan> {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases/assets");
    let resolver = FileAssetResolver::new(assets).unwrap();
    render::plan_with_fonts(&mote::compile(source).unwrap(), &resolver, None, None).unwrap()
}

#[test]
fn a_picture_of_an_item_stands_in_a_line_of_its_own() {
    let source =
        "#list[\n#item[\nBefore\n\n#image(\"mote-logo.png\", height = pt(40))\n\nAfter\n]\n]";
    let planned = plan(source);
    assert!(planned.warnings.is_empty(), "{:?}", planned.warnings);
    let page = &planned.output.pages[0];
    let picture = page
        .operations
        .iter()
        .find_map(|operation| match operation {
            PageOperation::Image(image) => Some(image.bounds),
            _ => None,
        });
    let [left, top, _, height] = picture.unwrap();
    let [before, line, after] = &page.lines[..] else {
        panic!("three lines: {:?}", page.lines.len());
    };
    assert_eq!(left, before.line.fragments[0].x);
    assert!((top + height - line.line.baseline).abs() < 1e-6);
    assert!(top >= before.top + before.line.height - 1e-6);
    assert!(after.top >= top + height);
}

#[test]
fn a_list_has_the_bullet_that_it_or_its_item_states() {
    let markers = |source: &str| -> Vec<String> {
        let page = &plan(source).output.pages[0];
        let markers = page
            .operations
            .iter()
            .filter_map(|operation| match operation {
                PageOperation::ListMarker(marker) => marker.text.as_ref(),
                _ => None,
            });
        markers.map(|line| line.fragments[0].text.clone()).collect()
    };
    let source = "#list(marker = \"–\")[\n#item[One]\n#item(marker = \"»\")[Two]\n#item(marker = \"-\")[Three]\n]";
    assert_eq!(markers(source), ["–", "»", "–"]);
    assert_eq!(markers("- One\n- Two\n"), ["•", "•"]);
    // Another sign after the number begins another list.
    assert_eq!(markers("1. One\n2) Two\n3) Three\n"), ["1.", "2)", "3)"]);
}
