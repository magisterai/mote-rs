//! The table of contents in every output.
use mote::{office::OfficeOptions, render, source::FileAssetResolver};
use std::io::Read;

fn plan(source: &str) -> mote::layout::DocumentTextPlan {
    let document = mote::compile(source).unwrap();
    let resolver = FileAssetResolver::new(".").unwrap();
    let plan = render::plan_with_fonts(&document, &resolver, None, None).unwrap();
    assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
    plan.output
}

/// The lines of a page, a dot for all that lead to a tab stop.
fn lines(plan: &mote::layout::DocumentTextPlan, page: usize) -> Vec<String> {
    let text = |line: &mote::layout::PlacedTextLine| -> String {
        let fragments = line.line.fragments.iter();
        fragments
            .map(|fragment| match fragment.leader {
                Some(_) => "·",
                None => fragment.text.as_str(),
            })
            .collect()
    };
    plan.pages[page].lines.iter().map(text).collect()
}

const DOCUMENT: &str = "#heading(level = 1, contents = false)[Contents]\n\n#contents(levels = 2)\n\n+++\n\n# One\n\n## A *part*\n\n### Too deep\n\n+++\n\n# Two";

#[test]
fn the_contents_list_the_headings_with_their_pages_and_lead_to_them() {
    let plan = plan(DOCUMENT);
    assert_eq!(lines(&plan, 0), ["Contents", "One·2", "A part·2", "Two·3"]);
    let page = &plan.pages[0];
    let linked = |line: usize| {
        let mut fragments = page.lines[line].line.fragments.iter();
        fragments.all(|fragment| fragment.internal_target.is_some())
    };
    assert!(linked(1) && linked(3) && !linked(0));
    let left = |line: usize| page.lines[line].line.fragments[0].x;
    assert_eq!(left(2) - left(1), 11.0);
}

#[test]
fn a_contents_that_moves_the_headings_states_the_pages_to_which_they_move() {
    let headings: String = (1..=60).map(|n| format!("# Heading {n}\n\n")).collect();
    let plan = plan(&format!("#contents()\n\n{headings}"));
    for page in 0..plan.pages.len() {
        for line in lines(&plan, page) {
            let Some((heading, number)) = line.split_once('·') else {
                continue;
            };
            let number: usize = number.parse().unwrap();
            let on_page = lines(&plan, number - 1);
            assert!(on_page.iter().any(|line| line == heading), "{line}");
        }
    }
}

#[test]
fn a_numbered_heading_keeps_its_number_and_one_left_out_is_counted() {
    let heading =
        |rest: &str| format!("#heading(level = 1, numbering = {{ format = \"decimal\" }}{rest})");
    let source = format!(
        "#contents()\n\n{}[One]\n\n{}[Hidden]\n\n{}[Three]",
        heading(""),
        heading(", contents = false"),
        heading("")
    );
    let lines = lines(&plan(&source), 0);
    assert!(
        lines[0].starts_with("1.") && lines[0].ends_with("One·1"),
        "{lines:?}"
    );
    assert!(
        lines[1].starts_with("3.") && lines[1].ends_with("Three·1"),
        "{lines:?}"
    );
}

#[test]
fn a_tab_goes_to_the_next_line_with_the_number_that_does_not_fit() {
    let source = "#document(page = { width = pt(244), height = pt(300) })\n#contents()\n\n# Some words that fill";
    let lines = lines(&plan(source), 0);
    assert_eq!(lines[1], "·1", "{lines:?}");
}

#[test]
fn word_has_a_field_with_the_entries() {
    let document = mote::compile(DOCUMENT).unwrap();
    let resolver = FileAssetResolver::new(".").unwrap();
    let options = OfficeOptions::default();
    let package = mote::docx::emit_with_options(&document, &resolver, None, &options).unwrap();
    assert!(package.warnings.is_empty(), "{:?}", package.warnings);
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(package.bytes)).unwrap();
    let mut read = |name: &str| {
        let mut content = String::new();
        let mut file = archive.by_name(name).unwrap();
        file.read_to_string(&mut content).unwrap();
        content
    };
    let body = read("word/document.xml");
    assert!(body.contains(" TOC \\o \"1-2\" \\h \\z \\u "));
    assert_eq!(body.matches("w:fldCharType=\"begin\"").count(), 1);
    assert_eq!(body.matches("w:fldCharType=\"end\"").count(), 1);
    assert_eq!(body.matches("PAGEREF _Toc").count(), 3);
    assert!(body.contains("w:name=\"_Toc000000001\""));
    assert!(body.contains("<w:pStyle w:val=\"Heading1Unlisted\"/>"));
    let styles = read("word/styles.xml");
    assert!(styles.contains("<w:name w:val=\"toc 1\"/>"));
    assert!(styles.contains("w:styleId=\"Heading1Unlisted\""));
}

#[test]
fn a_slide_leads_to_the_slides_of_its_contents() {
    let source = format!("#document(body = false)\n{DOCUMENT}");
    let document = mote::compile(&source).unwrap();
    let resolver = FileAssetResolver::new(".").unwrap();
    let options = OfficeOptions::default();
    let package = mote::pptx::emit_with_options(&document, &resolver, None, &options).unwrap();
    assert!(package.warnings.is_empty(), "{:?}", package.warnings);
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(package.bytes)).unwrap();
    let mut relations = String::new();
    let mut file = archive.by_name("ppt/slides/_rels/slide1.xml.rels").unwrap();
    file.read_to_string(&mut relations).unwrap();
    assert!(relations.contains("Target=\"slide2.xml\""));
    assert!(relations.contains("Target=\"slide3.xml\""));
}

/// Eight parts of six entries each, of which a page holds some and a half.
fn parts(contents: &str) -> String {
    let details: String = (1..=5).map(|n| format!("## Detail {n}\n\n")).collect();
    let parts: String = (1..=8)
        .map(|n| format!("# Part {n}\n\n{details}"))
        .collect();
    format!("{contents}\n\n+++\n\n{parts}")
}

#[test]
fn a_part_of_the_contents_that_is_kept_together_begins_the_next_page() {
    let begins_with_part = |contents: &str| {
        let plan = plan(&parts(contents));
        assert!(lines(&plan, 1)[0].contains('·'));
        lines(&plan, 1)[0].starts_with("Part")
    };
    assert!(!begins_with_part("#contents()"));
    assert!(begins_with_part("#contents(keep_together = true)"));
}

#[test]
fn a_part_that_is_longer_than_a_page_is_divided() {
    let details: String = (1..=90).map(|n| format!("## Detail {n}\n\n")).collect();
    let source = format!("#contents(keep_together = true)\n\n+++\n\n# Part\n\n{details}");
    let plan = plan(&source);
    assert!(lines(&plan, 0)[0].starts_with("Part·"));
    assert!(lines(&plan, 0).len() > 10 && lines(&plan, 1)[0].contains('·'));
}

#[test]
fn a_slide_warns_that_it_keeps_no_part_of_the_contents_together() {
    let source = "#document(body = false)\n#contents(keep_together = true)\n\n+++\n\n# One";
    let document = mote::compile(source).unwrap();
    let resolver = FileAssetResolver::new(".").unwrap();
    let plan = render::plan_with_fonts(&document, &resolver, None, None).unwrap();
    let warned = |warning: &String| warning.contains("keep_together has no effect on a slide");
    assert!(plan.warnings.iter().any(warned), "{:?}", plan.warnings);
}

#[test]
fn the_contents_have_their_place_and_something_to_list() {
    let error = mote::compile("#list[#item[\n#contents()\n]]\n").unwrap_err();
    assert!(
        error.message.contains("contents belongs"),
        "{}",
        error.message
    );
    assert!(mote::compile("#contents(levels = 0)").is_err());
    assert!(mote::compile("#contents()[Title]").is_err());
    let document = mote::compile("#contents()\n\nText.").unwrap();
    let resolver = FileAssetResolver::new(".").unwrap();
    let plan = render::plan_with_fonts(&document, &resolver, None, None).unwrap();
    assert!(
        plan.warnings
            .iter()
            .any(|warning| warning.contains("no heading"))
    );
}

#[test]
fn the_style_of_an_entry_states_what_leads_to_its_page() {
    let leaders = |style: &str| -> Vec<bool> {
        let plan = plan(&format!("{style}#contents()\n\n# One\n\n## Two\n"));
        let entries = lines(&plan, 0);
        entries[..2].iter().map(|line| line.contains('·')).collect()
    };
    let stop = "#style \"TOC1\" (paragraph = { tabs = { { position = pt(300), alignment = \"right\" } } })\n\n";
    assert_eq!(leaders(""), [true, true]);
    assert_eq!(leaders(stop), [false, true]);
}
