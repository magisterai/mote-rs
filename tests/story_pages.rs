//! Headers and footers for the first page and for pages with an even number.
use mote::{office::OfficeOptions, render, source::FileAssetResolver};
use std::io::Read;

const STORIES: &str =
    "#header[Other]\n#header(pages = \"first\")[First]\n#header(pages = \"even\")[Even]\n\n";

/// The first line of each page, which is its header where it has one.
fn headers(source: &str) -> Vec<String> {
    let resolver = FileAssetResolver::new(".").unwrap();
    let document = mote::compile(source).unwrap();
    let plan = render::plan_with_fonts(&document, &resolver, None, None).unwrap();
    let pages = plan.output.pages.iter();
    let first = pages.map(|page| page.lines.iter().min_by(|a, b| a.top.total_cmp(&b.top)));
    first
        .map(|line| {
            line.map_or(String::new(), |line| {
                let fragments = line.line.fragments.iter();
                fragments.map(|fragment| fragment.text.as_str()).collect()
            })
        })
        .collect()
}

#[test]
fn the_first_page_and_the_even_pages_have_their_own_header() {
    let pages = "One.\n\n+++\n\nTwo.\n\n+++\n\nThree.\n\n+++\n\nFour.";
    assert_eq!(
        headers(&format!("{STORIES}{pages}")),
        ["First", "Even", "Other", "Even"]
    );
    let deck = format!("#document(body = false)\n{STORIES}{pages}");
    assert_eq!(headers(&deck), ["First", "Even", "Other", "Even"]);
    let empty = format!("#header[Other]\n#header(pages = \"first\")[]\n\n{pages}");
    assert_eq!(headers(&empty), ["One.", "Other", "Other", "Other"]);
}

#[test]
fn the_first_page_of_the_document_is_that_of_no_later_section() {
    let section = |stories: &str| format!("\n\n#section[\n{stories}\n\nText.\n\n+++\n\nMore.\n]");
    let source = format!(
        "#header[Other]\n#header(pages = \"first\")[First]\n\nOne.{}{}",
        section(""),
        section("#header(pages = \"first\")[Own]")
    );
    assert_eq!(
        headers(&source),
        ["First", "Other", "Other", "Own", "Other"]
    );
}

#[test]
fn a_section_that_repeats_the_parity_begins_after_an_empty_page() {
    let restarted = "One.\n\n#section(page_numbering = { start = 1 })[\nTwo.\n]";
    assert_eq!(
        headers(&format!("{STORIES}{restarted}")),
        ["First", "", "Other"]
    );
    assert_eq!(
        headers(&format!("#header[Other]\n\n{restarted}")),
        ["Other", "Other"]
    );
}

#[test]
fn a_tall_header_lowers_the_body_of_its_own_pages_alone() {
    let source = "#header(pages = \"first\")[\nA\n\nB\n\nC\n\nD\n\nE\n]\n\nOne.\n\n+++\n\nTwo.";
    let resolver = FileAssetResolver::new(".").unwrap();
    let document = mote::compile(source).unwrap();
    let plan = render::plan_with_fonts(&document, &resolver, None, None).unwrap();
    let top = |page: usize| plan.output.pages[page].lines[0].top;
    assert!(top(0) > 72.0 + 1.0);
    assert_eq!(top(1), 72.0);
}

#[test]
fn word_has_the_parts_and_the_settings_of_the_pages() {
    let document = mote::compile(&format!("{STORIES}One.\n\n#section[\nTwo.\n]")).unwrap();
    let resolver = FileAssetResolver::new(".").unwrap();
    let package =
        mote::docx::emit_with_options(&document, &resolver, None, &OfficeOptions::default())
            .unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(package.bytes)).unwrap();
    let mut read = |name: &str| {
        let mut content = String::new();
        let mut file = archive.by_name(name).unwrap();
        file.read_to_string(&mut content).unwrap();
        content
    };
    let body = read("word/document.xml");
    assert_eq!(body.matches("<w:titlePg/>").count(), 1);
    assert_eq!(body.matches("w:type=\"even\"").count(), 2);
    assert!(read("word/settings.xml").contains("<w:evenAndOddHeaders/>"));
}

#[test]
fn only_the_first_page_and_even_pages_are_named() {
    let error = mote::compile("#header(pages = \"odd\")[Odd]\n\nText.").unwrap_err();
    assert!(error.message.contains("header pages"), "{}", error.message);
}
