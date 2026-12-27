#[allow(dead_code)]
#[path = "docx/support.rs"]
mod xml_support;
use mote::{evaluation::EvaluationOptions, source::FileAssetResolver};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Read},
    path::Path,
};

fn normalize_numbers(value: &mut Value) {
    match value {
        Value::Number(number) => {
            *number = serde_json::Number::from_f64(number.as_f64().unwrap()).unwrap()
        }
        Value::Array(values) => values.iter_mut().for_each(normalize_numbers),
        Value::Object(fields) => fields.values_mut().for_each(normalize_numbers),
        _ => {}
    }
}

#[test]
fn positioned_slides_match_captured_models_and_complete_editable_packages() {
    compare_captured_packages(
        "presentation-text",
        &[
            "basics",
            "edges",
            "empty",
            "formatting",
            "fitting",
            "font-assets",
            "lua",
            "shadows",
            "styles",
            "theme",
        ],
    );
}

#[test]
fn picture_slides_match_captured_models_and_complete_editable_packages() {
    compare_captured_packages(
        "presentation-images",
        &["placement", "transforms", "formats", "missing"],
    );
}

fn compare_captured_packages(directory: &str, cases: &[&str]) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(directory);
    let resolver = FileAssetResolver::unconfined(&root).unwrap();
    for case in cases {
        let path = root.join(format!("{case}.mote"));
        let source = fs::read_to_string(&path).unwrap();
        let folder = root.join("captured").join(case);
        let manifest: Value =
            serde_json::from_slice(&fs::read(folder.join("capture.json")).unwrap()).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(source.as_bytes())),
            manifest["source_sha256"]
        );
        for (path, expected) in manifest["assets"].as_object().unwrap() {
            assert_eq!(
                format!("{:x}", Sha256::digest(fs::read(root.join(path)).unwrap())),
                expected.as_str().unwrap()
            );
        }
        let document = mote::compile_with_options(
            &source,
            EvaluationOptions {
                enable_lua: true,
                asset_resolver: Some(&resolver),
                source_name: Some(path.as_os_str()),
                ..Default::default()
            },
        )
        .unwrap();
        let mut actual: Value =
            serde_json::from_str(&mote::json::to_json(&document).unwrap()).unwrap();
        let mut expected: Value =
            serde_json::from_slice(&fs::read(folder.join("model.json")).unwrap()).unwrap();
        normalize_numbers(&mut actual);
        normalize_numbers(&mut expected);
        assert_eq!(actual, expected, "{case}");
        let original = document.clone();
        let package =
            mote::pptx::emit_with_assets(&document, &resolver, Some(path.as_os_str())).unwrap();
        compare_package(&package.bytes, &manifest["parts"], &root, case);
        assert_eq!(document, original);
    }
}

fn compare_package(bytes: &[u8], manifest: &Value, root: &Path, context: &str) {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let entries = manifest.as_object().unwrap();
    assert_eq!(archive.len(), entries.len(), "{context}: part count");
    let names: std::collections::BTreeSet<_> = archive
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    assert_eq!(names.len(), archive.len(), "{context}: duplicate parts");
    assert_eq!(
        names,
        entries.keys().cloned().collect(),
        "{context}: part names"
    );
    for (name, entry) in entries {
        let context = format!("{context}/{name}");
        let mut actual = Vec::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_end(&mut actual)
            .unwrap();
        if let Some(parts) = entry.get("parts") {
            compare_package(&actual, parts, root, &context);
        } else {
            let expected = fs::read(root.join(entry["path"].as_str().unwrap())).unwrap();
            assert_eq!(
                format!("{:x}", Sha256::digest(&expected)),
                entry["sha256"],
                "{context}: capture integrity"
            );
            if name.ends_with(".xml") || name.ends_with(".rels") {
                xml_support::compare_xml(
                    std::str::from_utf8(&actual).unwrap(),
                    std::str::from_utf8(&expected).unwrap(),
                    &context,
                );
            } else {
                assert_eq!(actual, expected, "{context}: embedded bytes");
            }
        }
    }
}

#[test]
fn text_box_shadows_use_editable_drawing_effects() {
    let document = mote::compile(
        r##"#slide[#box(position={width=inch(2),height=inch(1)},shadow={color="#000"})[Text]]"##,
    )
    .unwrap();
    let bytes = mote::pptx::emit(&document).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut source = String::new();
    archive
        .by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut source)
        .unwrap();
    let slide = roxmltree::Document::parse(&source).unwrap();
    let shadow = slide
        .descendants()
        .find(|node| {
            node.has_tag_name((
                "http://schemas.openxmlformats.org/drawingml/2006/main",
                "outerShdw",
            ))
        })
        .unwrap();
    assert_eq!(shadow.attribute("blurRad"), Some("50800"));
    assert_eq!(shadow.attribute("dist"), Some("25400"));
    assert_eq!(shadow.attribute("dir"), Some("16200000"));
    assert!(slide.descendants().any(|node| node.text() == Some("Text")));
}
#[test]
fn link_titles_and_tooltips_become_editable_screen_tips() {
    let document = mote::compile(
        r##"#slide[#box(position={width=inch(4),height=inch(1)})[See [the site](https://example.com "Survey") and #link("https://example.com/b", title="Title", tooltip="Tip")[this].]]"##,
    )
    .unwrap();
    let package = mote::pptx::emit_with_warnings(&document).unwrap();
    assert!(package.warnings.is_empty(), "{:?}", package.warnings);
    let mut archive = zip::ZipArchive::new(Cursor::new(package.bytes)).unwrap();
    let mut source = String::new();
    archive
        .by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut source)
        .unwrap();
    let slide = roxmltree::Document::parse(&source).unwrap();
    let tooltips: Vec<_> = slide
        .descendants()
        .filter(|node| {
            node.has_tag_name((
                "http://schemas.openxmlformats.org/drawingml/2006/main",
                "hlinkClick",
            ))
        })
        .map(|node| node.attribute("tooltip"))
        .collect();
    assert_eq!(tooltips, [Some("Survey"), Some("Tip")]);
}
#[test]
fn invalid_physical_slide_dimensions_cannot_create_a_package() {
    for source in [
        r##"#presentation(width=pt(0),height=pt(10))"##,
        r##"#presentation(width=pt(1000000000000000000000000000000),height=pt(10))"##,
    ] {
        let document = mote::compile(source).unwrap();
        assert!(mote::pptx::emit(&document).is_err(), "{source}");
    }
}

#[test]
fn authored_template_tokens_remain_literal_in_theme_metadata() {
    let document = mote::compile(
        r##"#presentation(theme={name="{{heading_font}} & <theme>",fonts={heading="{{body_font}}",body="{{color_0}}"}})#slide[]"##,
    )
    .unwrap();
    let bytes = mote::pptx::emit(&document).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut source = String::new();
    archive
        .by_name("ppt/theme/theme1.xml")
        .unwrap()
        .read_to_string(&mut source)
        .unwrap();
    let theme = roxmltree::Document::parse(&source).unwrap();
    assert_eq!(
        theme.root_element().attribute("name"),
        Some("{{heading_font}} & <theme>")
    );
    for (kind, expected) in [("majorFont", "{{body_font}}"), ("minorFont", "{{color_0}}")] {
        let font = theme
            .descendants()
            .find(|node| {
                node.has_tag_name((
                    "http://schemas.openxmlformats.org/drawingml/2006/main",
                    kind,
                ))
            })
            .unwrap();
        let latin = font
            .children()
            .find(|node| node.tag_name().name() == "latin")
            .unwrap();
        assert_eq!(latin.attribute("typeface"), Some(expected));
    }
}

#[test]
fn positioned_tables_match_captured_editable_packages() {
    compare_captured_packages(
        "presentation-tables",
        &["geometry", "merges", "formatting", "flow", "borders"],
    );
}

#[test]
fn positioned_drawings_match_captured_editable_packages() {
    compare_captured_packages(
        "presentation-shapes",
        &[
            "presets",
            "transforms",
            "fitting",
            "connectors",
            "connector-caps",
        ],
    );
}

#[test]
fn positioned_charts_match_captured_packages_and_workbooks() {
    compare_captured_packages(
        "presentation-charts",
        &["bars", "curves", "pie", "theme", "labels"],
    );
}

#[test]
fn slide_backgrounds_match_captured_editable_packages() {
    compare_captured_packages(
        "presentation-backgrounds",
        &["fitting", "aspect", "inheritance", "missing"],
    );
}

#[test]
fn footer_fields_and_speaker_notes_match_captured_editable_packages() {
    compare_captured_packages(
        "presentation-fields",
        &["inheritance", "notes", "geometry", "lua", "mixed"],
    );
}

#[test]
fn automatic_dates_keep_editable_fields_and_paint_the_current_calendar_date() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/presentation-fields");
    let resolver = FileAssetResolver::unconfined(&root).unwrap();
    let path = root.join("automatic.mote");
    let source = concat!(
        "#font(name='body',latin='Source Sans 3',files={regular='../measurements/fonts/SourceSans3-Regular.ttf'})",
        "#presentation(width=pt(600),height=pt(400),date=true,slide_number=true)",
        "#slide[]#slide(date=false)[]#slide[]"
    );
    let document = mote::compile(source).unwrap();
    let calendar_date = || {
        let today = time::OffsetDateTime::now_local()
            .unwrap_or_else(|_| time::OffsetDateTime::now_utc())
            .date();
        format!("{} {}, {}", today.month(), today.day(), today.year())
    };
    let before = calendar_date();
    let package =
        mote::pptx::emit_with_assets(&document, &resolver, Some(path.as_os_str())).unwrap();
    let plan = mote::render::plan(&document, &resolver, Some(path.as_os_str())).unwrap();
    let after = calendar_date();
    let mut archive = zip::ZipArchive::new(Cursor::new(package.bytes)).unwrap();
    let mut identifiers = std::collections::BTreeSet::new();
    for number in 1..=3 {
        let mut source = String::new();
        archive
            .by_name(&format!("ppt/slides/slide{number}.xml"))
            .unwrap()
            .read_to_string(&mut source)
            .unwrap();
        let slide = roxmltree::Document::parse(&source).unwrap();
        let fields: Vec<_> = slide
            .descendants()
            .filter(|node| {
                node.has_tag_name((
                    "http://schemas.openxmlformats.org/drawingml/2006/main",
                    "fld",
                ))
            })
            .collect();
        assert_eq!(fields.len(), if number == 2 { 1 } else { 2 });
        for field in fields {
            assert!(identifiers.insert(field.attribute("id").unwrap().to_owned()));
            let value = field
                .children()
                .find(|node| node.tag_name().name() == "t")
                .unwrap()
                .text()
                .unwrap();
            if field.attribute("type") == Some("datetime4") {
                assert!(value == before || value == after);
            } else {
                assert_eq!(field.attribute("type"), Some("slidenum"));
                assert_eq!(value, number.to_string());
            }
        }
        let visible = plan.output.pages[number - 1]
            .text_lines()
            .flat_map(|line| line.fragments.iter().map(|fragment| fragment.text.as_str()))
            .collect::<String>();
        if number == 2 {
            assert_eq!(visible, "2");
        } else {
            assert!(
                visible.contains(&before) || visible.contains(&after),
                "{visible}"
            );
        }
    }
    assert!(
        mote::render::paint_pdf(&plan.output)
            .unwrap()
            .starts_with(b"%PDF-")
    );
    assert_eq!(
        mote::render::paint_png(&plan.output, &Default::default())
            .unwrap()
            .output
            .len(),
        3
    );
}

#[test]
fn automatic_slides_match_captured_models_and_packages() {
    compare_captured_packages("presentation-automatic", &["standard", "media", "fitting"]);
}

#[test]
fn markdown_decks_match_captured_models_and_packages() {
    compare_captured_packages(
        "presentation-markdown",
        &["headings", "separators", "mixed"],
    );
}

#[test]
fn builtin_layouts_match_captured_models_and_editable_packages() {
    compare_captured_packages("presentation-layouts", &["wide", "standard", "custom"]);
}

#[test]
fn custom_layouts_match_captured_models_and_editable_packages() {
    compare_captured_packages(
        "presentation-custom",
        &["inheritance", "backgrounds", "replacement", "lua-json"],
    );
}

fn first_slide(source: &str) -> String {
    let bytes = mote::pptx::emit(&mote::compile(source).unwrap()).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut slide = String::new();
    archive
        .by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut slide)
        .unwrap();
    slide
}

#[test]
fn run_properties_follow_the_sequence_of_the_schema() {
    let slide = first_slide(
        r##"#slide[#box(position={width=inch(6),height=inch(1)})[#span(font="Arial",color="#112233",highlight="#ffff00")[#underline(style="dashed",color="#ff0000")[#link("https://example.com")[Text]]]]]"##,
    );
    let slide = roxmltree::Document::parse(&slide).unwrap();
    let properties = slide
        .descendants()
        .filter(|node| node.tag_name().name() == "rPr")
        .find(|node| {
            node.children()
                .any(|child| child.tag_name().name() == "uFill")
        })
        .unwrap();
    let children: Vec<_> = properties
        .children()
        .filter(roxmltree::Node::is_element)
        .map(|child| child.tag_name().name())
        .collect();
    assert_eq!(
        children,
        ["solidFill", "highlight", "uFill", "latin", "hlinkClick"]
    );
    assert_eq!(properties.attribute("u"), Some("dash"));
}

#[test]
fn a_run_size_stays_within_the_range_of_the_schema() {
    let slide = first_slide(
        "#slide[#box(position={width=inch(6),height=inch(1)})[#span(size=pt(0.5))[Small]]]",
    );
    assert!(slide.contains(r#" sz="100""#), "{slide}");
}

#[test]
fn a_signed_shadow_direction_becomes_a_positive_angle() {
    let slide = first_slide(
        "#slide[#box(position={width=inch(2),height=inch(1)},shadow={angle=-90})[Text]]",
    );
    assert!(slide.contains(r#" dir="16200000""#), "{slide}");
}

fn archive(source: &str) -> zip::ZipArchive<Cursor<Vec<u8>>> {
    let resolver = FileAssetResolver::new(".").unwrap();
    let package =
        mote::pptx::emit_with_assets(&mote::compile(source).unwrap(), &resolver, None).unwrap();
    zip::ZipArchive::new(Cursor::new(package.bytes)).unwrap()
}

fn part(archive: &mut zip::ZipArchive<Cursor<Vec<u8>>>, name: &str) -> Option<String> {
    let mut xml = String::new();
    archive
        .by_name(name)
        .ok()?
        .read_to_string(&mut xml)
        .unwrap();
    Some(xml)
}

fn slides(source: &str) -> Vec<String> {
    let mut archive = archive(source);
    (1..)
        .map_while(|number| part(&mut archive, &format!("ppt/slides/slide{number}.xml")))
        .collect()
}

#[test]
fn the_first_heading_of_a_slide_is_its_title_and_no_slide_has_two() {
    let titled = slides(
        "#section(body=false)[# First\n\nText\n\n## Second]
#section(body=false)[#box(position={x=pt(9),y=pt(9),width=pt(90),height=pt(40)})[# Placed]]
#slide(layout=\"title_slide\")[#box(slot=\"title\")[Plain]#box(slot=\"subtitle\")[Text]]",
    );
    assert_eq!(titled.len(), 3);
    for (slide, title) in titled.iter().zip(["First", "Placed", "Plain"]) {
        assert_eq!(slide.matches(r#"<p:ph type="title"/>"#).count(), 1);
        let after = slide.split_once(r#"<p:ph type="title"/>"#).unwrap().1;
        let shape = after.split_once("</p:sp>").unwrap().0;
        assert!(shape.contains(&format!("<a:t>{title}</a:t>")), "{shape}");
    }
    let untitled = slides("#section(body=false)[Only text]");
    assert!(!untitled[0].contains("<p:ph"));
}

#[test]
fn a_cover_takes_the_font_and_color_of_the_text_beside_it() {
    let cover = "#section(body=false)[# Cover]";
    let with_text = format!("{cover}\n#section()[Text of the report.]");
    assert_eq!(slides(cover), slides(&with_text), "the size stays");
    let theme = |source: &str| part(&mut archive(source), "ppt/theme/theme1.xml").unwrap();
    let beside = theme(&with_text);
    assert_eq!(
        beside.matches(r#"<a:latin typeface="Helvetica"/>"#).count(),
        2
    );
    assert!(beside.contains(r#"<a:dk1><a:srgbClr val="000000"/></a:dk1>"#));
    assert!(!theme(cover).contains("Helvetica"));
}
