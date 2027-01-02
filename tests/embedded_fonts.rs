use mote::{
    model::Document,
    office::OfficeOptions,
    render::{self, PdfOptions},
    source::FileAssetResolver,
};
use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
};

const CHARACTERS: &str = "The quick brown fox, 0123456789 ÄÖÜß éàñ “quoted” – — … • € ™";

fn source() -> String {
    ["Helvetica", "Times", "Courier"]
        .iter()
        .flat_map(|family| {
            ["", "bold=true", "italic=true", "bold=true, italic=true"].map(|variant| {
                let separator = if variant.is_empty() { "" } else { ", " };
                format!("#span(font=\"{family}\"{separator}{variant})[{CHARACTERS}]\n\n")
            })
        })
        .collect()
}
fn count(bytes: &[u8], text: &str) -> usize {
    bytes
        .windows(text.len())
        .filter(|window| *window == text.as_bytes())
        .count()
}

#[test]
fn core_fonts_are_named_unless_the_options_embed_them() {
    let document = mote::compile(&source()).unwrap();
    let plan = render::plan(&document, &FileAssetResolver::new(".").unwrap(), None)
        .unwrap()
        .output;
    let named = render::paint_pdf(&plan).unwrap();
    assert_eq!(count(&named, "/Subtype /Type1"), 12);
    assert_eq!(count(&named, "/FontFile2"), 0);

    let options = PdfOptions {
        embed_core_fonts: true,
    };
    let embedded = render::paint_pdf_with_options(&plan, &options).unwrap();
    let files = count(&embedded.output, "/FontFile2");
    let absent = embedded
        .warnings
        .iter()
        .filter(|text| text.contains("font"));
    let absent = absent.count();
    assert_eq!(files + absent, 12);
    assert_eq!(count(&embedded.output, "/Subtype /Type1"), absent);
    if cfg!(target_os = "macos") {
        assert_eq!(files, 12, "{:?}", embedded.warnings);
    }
}

fn part(package: &[u8], name: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(package)).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

/// A document in a font whose bold face is the only one that has no TrueType file.
fn declared() -> Document {
    mote::compile(concat!(
        "#font(name=\"body\", latin=\"Source Sans 3\", files={",
        "regular=\"SourceSans3-Regular.ttf\", bold=\"SourceSans3-Bold.otf\", ",
        "italic=\"SourceSans3-It.ttf\"})\n",
        "#document(default_font=\"body\")\n\nPlain **bold** text.\n",
    ))
    .unwrap()
}
const EMBEDDING: OfficeOptions = OfficeOptions {
    fonts: None,
    embed_fonts: true,
};
const WARNING: &str =
    "font \"Source Sans 3\" bold is not embedded: no TrueType file of that name permits it";

fn font_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/measurements/fonts")
}

#[test]
fn a_word_file_holds_whole_faces_that_its_table_can_restore() {
    let resolver = FileAssetResolver::new(font_directory()).unwrap();
    let package = mote::docx::emit_with_options(&declared(), &resolver, None, &EMBEDDING).unwrap();
    assert!(package.warnings.iter().any(|warning| warning == WARNING));
    let table = String::from_utf8(part(&package.bytes, "word/fontTable.xml")).unwrap();
    for (number, element, file) in [
        (1, "embedRegular", "SourceSans3-Regular.ttf"),
        (2, "embedItalic", "SourceSans3-It.ttf"),
    ] {
        let reference = format!("<w:{element} r:id=\"rId{number}\" w:fontKey=\"{{");
        let start = table.find(&reference).unwrap() + reference.len();
        let digits = table[start..start + 36].replace('-', "");
        let mut font = part(&package.bytes, &format!("word/fonts/font{number}.odttf"));
        for (index, byte) in font.iter_mut().take(32).enumerate() {
            let place = 2 * (15 - index % 16);
            *byte ^= u8::from_str_radix(&digits[place..place + 2], 16).unwrap();
        }
        assert!(font == fs::read(font_directory().join(file)).unwrap());
    }
    assert!(!table.contains("embedBold"));
    let settings = String::from_utf8(part(&package.bytes, "word/settings.xml")).unwrap();
    assert!(settings.contains("<w:embedTrueTypeFonts/>"));
}

#[test]
fn a_presentation_holds_whole_faces_behind_a_header() {
    let resolver = FileAssetResolver::new(font_directory()).unwrap();
    let package = mote::pptx::emit_with_options(&declared(), &resolver, None, &EMBEDDING).unwrap();
    assert!(package.warnings.iter().any(|warning| warning == WARNING));
    let presentation = String::from_utf8(part(&package.bytes, "ppt/presentation.xml")).unwrap();
    assert!(
        presentation.contains("<p:embeddedFont><p:font typeface=\"Source Sans 3\"/><p:regular ")
    );
    let file = part(&package.bytes, "ppt/fonts/font1.fntdata");
    let font = fs::read(font_directory().join("SourceSans3-Regular.ttf")).unwrap();
    let number =
        |offset: usize| u32::from_le_bytes(file[offset..offset + 4].try_into().unwrap()) as usize;
    assert_eq!([number(0), number(4)], [file.len(), font.len()]);
    assert_eq!(file[34..36], 0x504c_u16.to_le_bytes());
    assert!(file.ends_with(&font));
}

#[test]
fn an_office_file_holds_no_font_unless_the_options_ask_for_it() {
    let resolver = FileAssetResolver::new(font_directory()).unwrap();
    for package in [
        mote::docx::emit_with_assets(&declared(), &resolver, None)
            .unwrap()
            .bytes,
        mote::pptx::emit_with_assets(&declared(), &resolver, None)
            .unwrap()
            .bytes,
    ] {
        let archive = zip::ZipArchive::new(Cursor::new(package)).unwrap();
        assert!(
            archive
                .file_names()
                .all(|name| !name.unwrap().contains("/fonts/"))
        );
    }
}

#[test]
fn a_slide_is_set_in_the_files_of_the_font_that_the_document_declares() {
    let resolver = FileAssetResolver::new(font_directory()).unwrap();
    let plan = render::plan_slides(&declared(), &resolver, None, None).unwrap();
    assert_eq!(plan.warnings, Vec::<String>::new());
    let mut fragments = plan.output.pages[0]
        .text_lines()
        .flat_map(|line| &line.fragments);
    assert!(fragments.all(|fragment| fragment.font.bytes.is_some()));
}
