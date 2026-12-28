use mote::render::{self, PdfOptions};
use mote::source::FileAssetResolver;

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
    assert_eq!(files + embedded.warnings.len(), 12);
    assert_eq!(
        count(&embedded.output, "/Subtype /Type1"),
        embedded.warnings.len()
    );
    if cfg!(target_os = "macos") {
        assert_eq!(files, 12, "{:?}", embedded.warnings);
    }
}
