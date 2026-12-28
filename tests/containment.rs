//! No output refuses a document for what stands where.
use mote::{model::Document, office::OfficeOptions, render, source::FileAssetResolver};
use std::path::Path;

const PLACE: &str = "position = { x = pt(40), y = pt(40), width = pt(200), height = pt(90) }";
const CONTENTS: [&str; 33] = [
    "Plain text.",
    "## Heading",
    "- one\n- two",
    "1. one\n2. two",
    "- [x] done",
    "> quoted",
    "```\ncode\n```",
    "---",
    "| A | B |\n| --- | --- |\n| 1 | 2 |",
    "#image(\"mote-logo.png\", width = pt(40))",
    "#chart(kind = \"column\", data = { categories = { \"A\" }, series = { { name = \"S\", values = { 1 } } } })",
    "#shape(position = { width = pt(60), height = pt(30) })[In shape]",
    "#shape(PLACE)[In shape]",
    "#line(from = { x = pt(1), y = pt(1) }, to = { x = pt(50), y = pt(1) })",
    "#group[\n#shape(PLACE)[In group]\n]",
    "#box(PLACE)[In box]",
    "#figure(caption = \"Cap\")[\n#image(\"mote-logo.png\", width = pt(40))\n]",
    "\\[\nx^2\n\\]",
    "#definition_list[\n#term[T]\n#definition[D]\n]",
    "Text#footnote[Note].",
    "Text#endnote[Note].",
    "#comment(author = \"A\")[c]",
    "#paragraph[#checkbox(checked = true) x]",
    "#paragraph[#field(name = \"a\", code = \"AUTHOR\")]",
    "Text #label(\"m\") #ref(\"m\")",
    "#paragraph[#bookmark(name = \"b\")[x]]",
    "#break(type = \"line\")",
    "+++",
    "#break(type = \"column\")",
    "#paragraph[#page_number()]",
    "#paragraph[#tab()a#tab()b]",
    "#notes[Say]",
    "#caption[Cap]",
];
const HOLDERS: [&str; 20] = [
    "CONTENT",
    "#section(columns = { count = 2 })[\nCONTENT\n]",
    "#table[\n#row[\n#cell[\nCONTENT\n]\n#cell[two]\n]\n]",
    "#list[\n#item[\nCONTENT\n]\n]",
    "#blockquote[\nCONTENT\n]",
    "#shape(position = { width = pt(200), height = pt(90) })[\nCONTENT\n]",
    "#header[\nCONTENT\n]\n\nText.",
    "#footer[\nCONTENT\n]\n\nText.",
    "#paragraph[Text#footnote[\nCONTENT\n].]",
    "#figure(caption = \"Cap\")[\nCONTENT\n]",
    "#definition_list[\n#term[T]\n#definition[\nCONTENT\n]\n]",
    "#section(body = false)[\nCONTENT\n]",
    "#section(body = false)[\n#table[\n#row[\n#cell[\nCONTENT\n]\n#cell[two]\n]\n]\n]",
    "#section(body = false)[\n#list[\n#item[\nCONTENT\n]\n]\n]",
    "#section(body = false)[\n#blockquote[\nCONTENT\n]\n]",
    "#section(body = false)[\n#box(PLACE)[\nCONTENT\n]\n]",
    "#section(body = false)[\n#shape(PLACE)[\nCONTENT\n]\n]",
    "#section(body = false)[\n#group[\nCONTENT\n]\n]",
    "#section(body = false)[\n#figure(caption = \"Cap\")[\nCONTENT\n]\n]",
    "#footer[\nCONTENT\n]\n\n#section(body = false)[\nText.\n]",
];

fn resolver() -> FileAssetResolver {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases/assets");
    FileAssetResolver::new(assets).unwrap()
}

/// The warnings of every output, or the message of one that refuses.
fn write(document: &Document) -> Result<Vec<String>, String> {
    let resolver = resolver();
    let options = OfficeOptions::default();
    let plan = render::plan_with_fonts(document, &resolver, None, None)
        .map_err(|error| format!("PDF: {error}"))?;
    render::paint_pdf(&plan.output).map_err(|error| format!("PDF: {error}"))?;
    let small = render::PngOptions {
        dots_per_inch: 18,
        ..Default::default()
    };
    let images =
        render::paint_png(&plan.output, &small).map_err(|error| format!("PNG: {error}"))?;
    assert_eq!(images.output.len(), plan.output.pages.len().max(1));
    let word = mote::docx::emit_with_options(document, &resolver, None, &options)
        .map_err(|error| format!("DOCX: {error}"))?;
    let slides = mote::pptx::emit_with_options(document, &resolver, None, &options)
        .map_err(|error| format!("PPTX: {error}"))?;
    Ok([plan.warnings, word.warnings, slides.warnings].concat())
}

#[test]
fn every_output_writes_every_content_in_every_holder() {
    let mut refused = Vec::new();
    let mut written = 0;
    for holder in HOLDERS {
        for content in CONTENTS {
            let source = holder.replace("CONTENT", content).replace("PLACE", PLACE);
            // What the language itself does not admit has no output.
            let Ok(document) = mote::compile(&source) else {
                continue;
            };
            written += 1;
            if let Err(message) = write(&document) {
                refused.push(format!("{message}\n{source}"));
            }
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n\n"));
    assert!(written > 600, "{written}");
}

#[test]
fn every_output_writes_what_only_word_has_no_place_for() {
    let nested: String = (0..11)
        .map(|level| format!("{}- item\n", "  ".repeat(level)))
        .collect();
    for source in [
        nested.as_str(),
        "#heading(level = 1, marker = \"x\")[One]",
        "#style(name = \"C\", type = \"character\", paragraph = { alignment = \"center\" })\n\n#span(style = \"C\")[x]",
        "#style(name = \"A\", based_on = \"B\")\n#style(name = \"B\", based_on = \"A\")\n\n#paragraph(style = \"A\")[x]",
        "#document(columns = { widths = { cm(5), cm(8) } })\n\nText.",
    ] {
        let warnings = write(&mote::compile(source).unwrap()).unwrap();
        assert!(!warnings.is_empty(), "{source}");
    }
}

#[test]
fn an_object_stands_as_its_text_where_it_cannot_stand_itself() {
    let table = "| Part | Day |\n| --- | --- |\n| One | Monday |";
    let source = format!(
        "#section(body = false)[\n#table[\n#row[\n#cell[\nDates\n\n{table}\n\n#image(\"mote-logo.png\", alt = \"Logo\")\n]\n]\n]\n]"
    );
    let document = mote::compile(&source).unwrap();
    let plan = render::plan_with_fonts(&document, &resolver(), None, None).unwrap();
    let lines: Vec<String> = plan.output.pages[0]
        .text_lines()
        .map(|line| {
            let words: Vec<_> = line
                .fragments
                .iter()
                .map(|fragment| fragment.text.trim())
                .filter(|text| !text.is_empty())
                .collect();
            words.join(" ")
        })
        .collect();
    assert_eq!(lines, ["Dates", "Part Day", "One Monday", "[Logo]"]);
    assert_eq!(
        plan.warnings
            .iter()
            .filter(|warning| warning.contains("in a cell"))
            .count(),
        2,
        "{:?}",
        plan.warnings
    );
}

#[test]
fn the_paragraphs_of_an_item_are_parted_as_those_of_a_markdown_item() {
    for slide in ["", "#document(body = false)\n"] {
        let texts = |source: &str| {
            let document = mote::compile(&format!("{slide}{source}")).unwrap();
            let plan = render::plan_with_fonts(&document, &resolver(), None, None).unwrap();
            let slides = mote::pptx::emit_with_options(
                &document,
                &resolver(),
                None,
                &OfficeOptions::default(),
            )
            .unwrap();
            let mut archive = zip::ZipArchive::new(std::io::Cursor::new(slides.bytes)).unwrap();
            let mut part = archive.by_name("ppt/slides/slide1.xml").unwrap();
            let mut xml = String::new();
            std::io::Read::read_to_string(&mut part, &mut xml).unwrap();
            let lines: Vec<f64> = plan.output.pages[0]
                .text_lines()
                .flat_map(|line| &line.fragments)
                .map(|fragment| fragment.baseline)
                .collect();
            (lines, xml.matches("<a:br/>").count())
        };
        let markdown = texts("- One\n\n  Two\n");
        assert_eq!(markdown.1, 2);
        assert_eq!(texts("#list[\n#item[\nOne\n\nTwo\n]\n]"), markdown);
    }
}
