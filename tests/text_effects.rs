//! Capitals, the space between letters, opacity and the shadow of text.
use mote::{layout::TextPage, office::OfficeOptions, render, source::FileAssetResolver};
use std::io::Read;

fn page(source: &str) -> TextPage {
    let document = mote::compile(source).unwrap();
    let resolver = FileAssetResolver::new(".").unwrap();
    let plan = render::plan_with_fonts(&document, &resolver, None, None).unwrap();
    let is_font = |warning: &String| warning.starts_with("font ");
    assert!(plan.warnings.iter().all(is_font), "{:?}", plan.warnings);
    plan.output.pages[0].clone()
}
fn text(source: &str) -> String {
    let page = page(source);
    let fragments = page.lines.iter().flat_map(|line| &line.line.fragments);
    fragments.map(|fragment| fragment.text.as_str()).collect()
}
fn part(package: Vec<u8>, name: &str) -> String {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(package)).unwrap();
    let mut content = String::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_string(&mut content)
        .unwrap();
    content
}
fn word(source: &str, name: &str) -> String {
    let resolver = FileAssetResolver::new(".").unwrap();
    let document = mote::compile(source).unwrap();
    let options = OfficeOptions::default();
    part(
        mote::docx::emit_with_options(&document, &resolver, None, &options)
            .unwrap()
            .bytes,
        name,
    )
}
fn slide(source: &str) -> String {
    let resolver = FileAssetResolver::new(".").unwrap();
    let document = mote::compile(&format!("#document(body = false)\n{source}")).unwrap();
    let options = OfficeOptions::default();
    let package = mote::pptx::emit_with_options(&document, &resolver, None, &options).unwrap();
    assert!(package.warnings.is_empty(), "{:?}", package.warnings);
    part(package.bytes, "ppt/slides/slide1.xml")
}

#[test]
fn letters_are_shown_as_the_capitalization_states() {
    let span = |capitalization: &str| {
        text(&format!(
            "#span(capitalization = \"{capitalization}\")[One *tWo* it's]"
        ))
    };
    assert_eq!(span("upper"), "ONE TWO IT'S");
    assert_eq!(span("lower"), "one two it's");
    assert_eq!(span("words"), "One TWo It's");
    let style =
        "#style(name = \"Loud\", type = \"paragraph\", run = { capitalization = \"upper\" })\n";
    let styled =
        format!("{style}#paragraph \"Loud\"[Loud #span(capitalization = \"default\")[Quiet]]");
    assert_eq!(text(&styled), "LOUD Quiet");
    let boxed = "#document(body = false)\n#box(position = { width = pt(200), height = pt(50) }, text = { capitalization = \"words\" })[in a box]";
    assert_eq!(text(boxed), "In A Box");
}

#[test]
fn office_keeps_the_letters_of_capitals_throughout_alone() {
    let source =
        "#span(capitalization = \"upper\")[Kept] #span(capitalization = \"lower\")[Written]";
    let body = word(source, "word/document.xml");
    assert!(body.contains("<w:caps/>") && body.contains(">Kept<") && body.contains(">written<"));
    let shapes = slide(source);
    assert!(
        shapes.contains("cap=\"all\"") && shapes.contains(">Kept<") && shapes.contains(">written<")
    );
}

#[test]
fn the_space_between_letters_follows_each_of_them() {
    let width = |rest: &str| {
        let page = page(&format!("#span(size = pt(20){rest})[Spaced]"));
        page.lines[0].line.fragments[0].advance
    };
    assert!((width(", letter_spacing = pt(2)") - width("") - 12.0).abs() < 1e-6);
    assert!((width(", letter_spacing = pt(-0.5)") - width("") + 3.0).abs() < 1e-6);
    let source = "#span(letter_spacing = pt(2))[Spaced]";
    assert!(word(source, "word/document.xml").contains("<w:spacing w:val=\"40\"/>"));
    assert!(slide(source).contains("spc=\"200\""));
}

#[test]
fn a_shadow_raises_the_line_of_a_document_and_none_of_a_slide() {
    let shadow = ", shadow = { blur = pt(6), distance = pt(4), angle = 90 }";
    let line = |head: &str, rest: &str| {
        let page = page(&format!(
            "{head}#paragraph(spacing = {{ line = {{ rule = \"multiple\", value = 1 }} }})[#span(size = pt(20){rest})[Text]]"
        ));
        (
            page.lines[0].line.baseline - page.lines[0].top,
            page.lines[0].line.height,
        )
    };
    let (plain, shaded) = (line("", ""), line("", shadow));
    assert!(
        (shaded.0 - plain.0 - 2.0).abs() < 1e-6,
        "{shaded:?} {plain:?}"
    );
    assert!(
        (shaded.1 - plain.1 - 12.0).abs() < 1e-6,
        "{shaded:?} {plain:?}"
    );
    let slide = "#document(body = false)\n";
    assert_eq!(line(slide, "").1, line(slide, shadow).1);
}

#[test]
fn word_states_transparency_and_a_shadow_for_the_size_of_the_text() {
    let source = "#span(size = pt(72), color = \"#ff0000\", opacity = 40, shadow = { blur = pt(4), distance = pt(2), angle = 90, opacity = 35 })[Large]";
    let body = word(source, "word/document.xml");
    assert!(
        body.contains("w14:blurRad=\"50800\" w14:dist=\"25400\" w14:dir=\"5400000\""),
        "{body}"
    );
    assert!(body.contains("<w14:srgbClr w14:val=\"000000\"><w14:alpha w14:val=\"65000\"/>"));
    assert!(
        body.contains("<w14:srgbClr w14:val=\"FF0000\"><w14:alpha w14:val=\"60000\"/>"),
        "{body}"
    );
    let shapes = slide(source);
    assert!(
        shapes.contains("<a:srgbClr val=\"FF0000\"><a:alpha val=\"40000\"/>"),
        "{shapes}"
    );
    let style = "#style(name = \"Faint\", type = \"character\", run = { opacity = 50 })\n#span \"Faint\"[Text]";
    let styles = word(style, "word/styles.xml");
    assert!(styles.contains("xmlns:w14=") && styles.contains("<w14:textFill>"));
}

#[test]
fn a_shape_keeps_its_opacity_from_its_text() {
    let shape = "#shape(position = { width = pt(100), height = pt(40) }, fill = \"#ff0000\", opacity = 50, shadow = { blur = pt(4) })[Text]";
    assert!(!word(shape, "word/document.xml").contains("w14:textFill"));
    let page = page(shape);
    let style = &page.lines[0].line.fragments[0].style;
    assert!(style.alpha == 255 && style.shadow.is_none());
}

#[test]
fn an_invalid_effect_is_an_error() {
    for (attribute, message) in [
        ("capitalization = \"camel\"", "capitalization"),
        ("opacity = 140", "0 to 100"),
        ("letter_spacing = 2", "needs a unit"),
        ("shadow = \"yes\"", "shadow"),
    ] {
        let error = mote::compile(&format!("#span({attribute})[Text]")).unwrap_err();
        assert!(
            error.message.contains(message),
            "{attribute}: {}",
            error.message
        );
    }
}
