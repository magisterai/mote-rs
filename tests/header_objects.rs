//! What stands in the headers and the footers beside text.
use mote::{layout::PageOperation, office::OfficeOptions, render, source::FileAssetResolver};
use std::{io::Read, path::Path};

const LOGO: &str = "#image(\"mote-logo.png\", height = pt(40))";

fn resolver() -> FileAssetResolver {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases/assets");
    FileAssetResolver::new(assets).unwrap()
}
fn plan(source: &str) -> mote::layout::DocumentTextPlan {
    let document = mote::compile(source).unwrap();
    let plan = render::plan_with_fonts(&document, &resolver(), None, None).unwrap();
    assert!(
        !plan
            .warnings
            .iter()
            .any(|warning| warning.contains("header")),
        "{:?}",
        plan.warnings
    );
    plan.output
}
fn pictures(page: &mote::layout::TextPage) -> Vec<[f64; 4]> {
    let bounds = page
        .operations
        .iter()
        .filter_map(|operation| match operation {
            PageOperation::Image(image) => Some(image.bounds),
            _ => None,
        });
    bounds.collect()
}

#[test]
fn a_picture_in_the_header_stands_on_every_page_and_lowers_the_body() {
    let body = "One.\n\n+++\n\nTwo.";
    let plain = plan(body);
    let headed = plan(&format!("#header[\n{LOGO}\n]\n\n{body}"));
    assert_eq!(headed.pages.len(), 2);
    let places: Vec<_> = headed.pages.iter().map(pictures).collect();
    assert_eq!(places[0], places[1]);
    assert_eq!(places[0][0][1], 36.0);
    // The header is 48 points high with the space below the picture.
    let first = |plan: &mote::layout::DocumentTextPlan| plan.pages[0].lines[0].top;
    assert!((first(&headed) - first(&plain) - 12.0).abs() < 0.06);
}

#[test]
fn a_table_in_the_header_keeps_its_cells() {
    let source = format!(
        "#header[\n#table[\n#row[\n#cell[\n{LOGO}\n]\n#cell[Mote Limited]\n]\n]\n]\n\nBody."
    );
    let page = &plan(&source).pages[0];
    let picture = pictures(page)[0];
    let name = page
        .lines
        .iter()
        .find(|line| line.line.fragments[0].text.starts_with("Mote"));
    assert!(name.unwrap().line.fragments[0].x > picture[0] + picture[2]);
}

#[test]
fn a_slide_has_the_picture_of_its_header_where_the_page_has_it() {
    let source = format!("#document(body = false)\n#header[\n{LOGO}\n\nBelow\n]\n\nText.");
    let [left, top, width, height] = pictures(&plan(&source).pages[0])[0];
    let package = mote::pptx::emit_with_options(
        &mote::compile(&source).unwrap(),
        &resolver(),
        None,
        &OfficeOptions::default(),
    )
    .unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(package.bytes)).unwrap();
    let mut slide = String::new();
    archive
        .by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut slide)
        .unwrap();
    let [left, top, width, height] =
        [left, top, width, height].map(|points| (points * 12700.0).round() as i64);
    let place = format!("<a:off x=\"{left}\" y=\"{top}\"/><a:ext cx=\"{width}\" cy=\"{height}\"/>");
    assert!(slide.contains(&place), "{place}");
    assert!(slide.contains("Below"));
}
