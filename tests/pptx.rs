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
        r##"#section(body=false)[#box(position={width=inch(2),height=inch(1)},shadow={color="#000"})[Text]]"##,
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
        r##"#section(body=false)[#box(position={width=inch(4),height=inch(1)})[See [the site](https://example.com "Survey") and #link("https://example.com/b", title="Title", tooltip="Tip")[this].]]"##,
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
        r##"#document(body=false,page={width=pt(0),height=pt(10)})"##,
        r##"#document(body=false,page={width=pt(1000000000000000000000000000000),height=pt(10)})"##,
    ] {
        let document = mote::compile(source).unwrap();
        assert!(mote::pptx::emit(&document).is_err(), "{source}");
    }
}

#[test]
fn authored_template_tokens_remain_literal_in_the_theme() {
    let document =
        mote::compile(r##"#font(name="heading",latin="{{body_font}}")#font(name="body",latin="{{color_0}}")#document(body=false)"##).unwrap();
    let bytes = mote::pptx::emit(&document).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut source = String::new();
    archive
        .by_name("ppt/theme/theme1.xml")
        .unwrap()
        .read_to_string(&mut source)
        .unwrap();
    let theme = roxmltree::Document::parse(&source).unwrap();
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
fn footers_and_notes_match_captured_editable_packages() {
    compare_captured_packages(
        "presentation-fields",
        &["inheritance", "notes", "geometry", "lua", "mixed"],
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
        r##"#section(body=false)[#box(position={width=inch(6),height=inch(1)})[#span(font="Arial",color="#112233",highlight="#ffff00")[#underline(style="dashed",color="#ff0000")[#link("https://example.com")[Text]]]]]"##,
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
        "#section(body=false)[#box(position={width=inch(6),height=inch(1)})[#span(size=pt(0.5))[Small]]]",
    );
    assert!(slide.contains(r#" sz="100""#), "{slide}");
}

#[test]
fn a_signed_shadow_direction_becomes_a_positive_angle() {
    let slide = first_slide(
        "#section(body=false)[#box(position={width=inch(2),height=inch(1)},shadow={angle=-90})[Text]]",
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
#section(body=false,layout=\"title_slide\")[#box(slot=\"title\")[Plain]#box(slot=\"subtitle\")[Text]]",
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

#[test]
fn a_stated_title_names_the_slide_whether_the_page_shows_it_or_not() {
    let source = "#section(body=false,title='Results by region')[# Results\n\n+++\n\n# Second]
#section(body=false,title='Shown')[# Shown]
#section(body=false,title='No heading')[Text]";
    let slides = slides(source);
    let title = |slide: &str| {
        assert_eq!(slide.matches(r#"type="title""#).count(), 1, "{slide}");
        let after = slide.split_once(r#"type="title""#).unwrap().1;
        let shape = after.split_once("</p:sp>").unwrap().0;
        let is_hidden = shape.contains(r#"y="-"#);
        let text = shape.split_once("<a:t>").unwrap().1;
        (text.split_once('<').unwrap().0.to_owned(), is_hidden)
    };
    let titles: Vec<_> = slides.iter().map(|slide| title(slide)).collect();
    let expected = [
        ("Results by region", true),
        ("Second", false),
        ("Shown", false),
        ("No heading", true),
    ];
    assert_eq!(
        titles,
        expected.map(|(text, is_hidden)| (text.to_owned(), is_hidden))
    );
}

#[test]
fn the_footer_of_a_page_is_the_footer_of_its_slide() {
    let slides = slides(
        "#document(body=false)\n#header[Above]\n#footer[Survey #page_number()]\nOne\n\n#section[#footer[] Two]",
    );
    assert_eq!(slides[0].matches(r#"type="ftr""#).count(), 1);
    let footer = slides[0].split_once(r#"type="ftr""#).unwrap().1;
    assert!(footer.contains("Survey") && footer.contains(r#"type="slidenum""#));
    assert!(!footer.contains("Above"));
    assert!(!slides[1].contains("<p:ph"));
}

#[test]
fn the_theme_names_the_typefaces_and_the_link_color_of_the_styles() {
    let source = "#document(body=false)\n#font(name='text',latin='Georgia')\n#font(name='head',latin='Arial')\n\
                  #style(name='Normal',run={font='text'})\n#style(name='Heading1',run={font='head'})\n\
                  #style(name='Hyperlink',type='character',run={color='#c2581d'})\n\
                  #footer[Below]\n# Title\n\n[Link](https://example.com)";
    let theme = part(&mut archive(source), "ppt/theme/theme1.xml").unwrap();
    assert!(
        theme.contains(r#"<a:majorFont><a:latin typeface="Arial"/>"#),
        "{theme}"
    );
    assert!(
        theme.contains(r#"<a:minorFont><a:latin typeface="Georgia"/>"#),
        "{theme}"
    );
    assert!(
        theme.contains(r#"<a:hlink><a:srgbClr val="C2581D"/></a:hlink>"#),
        "{theme}"
    );
    // A deck that states no font has that of a slide in its footers as well.
    let plain = slides("#document(body=false)\n#footer[Below]\nText").remove(0);
    assert!(
        plain.contains(r#"typeface="Aptos""#) && !plain.contains("Helvetica"),
        "{plain}"
    );
}

#[test]
fn line_breaks_and_empty_paragraphs_state_the_size_of_their_text() {
    let slide = first_slide(
        r##"#section(body=false)[#box(position={width=inch(6),height=inch(3)},text={size=pt(12)})[
One#line_break()two

#paragraph[]

#paragraph[#span(size=pt(30))[]]
]]"##,
    );
    let slide = roxmltree::Document::parse(&slide).unwrap();
    let sizes = |parent: &str, name: &str| -> Vec<String> {
        let nodes = slide.descendants().filter(|node| {
            node.tag_name().name() == name
                && node
                    .parent()
                    .is_some_and(|node| node.tag_name().name() == parent)
        });
        nodes
            .map(|node| node.attribute("sz").unwrap_or("none").to_owned())
            .collect()
    };
    assert_eq!(sizes("br", "rPr"), ["1200"]);
    assert_eq!(sizes("p", "endParaRPr"), ["none", "1200", "3000"]);
}

#[test]
fn a_part_of_a_link_keeps_its_color() {
    let slide = first_slide(
        r##"#section(body=false)[#box(position={width=inch(6),height=inch(1)})[
[Plain](https://example.com) and [#span(color="#cc0000")[red]](https://example.com)
]]"##,
    );
    let slide = roxmltree::Document::parse(&slide).unwrap();
    let links: Vec<_> = slide
        .descendants()
        .filter(|node| node.tag_name().name() == "rPr")
        .filter_map(|run| {
            let named = |name| {
                run.descendants()
                    .find(move |node| node.tag_name().name() == name)
            };
            named("hlinkClick")?;
            let color = named("srgbClr")?.attribute("val")?;
            Some((color.to_owned(), named("hlinkClr").is_some()))
        })
        .collect();
    assert_eq!(links, [("2563EB".into(), false), ("CC0000".into(), true)]);
}

#[test]
fn the_bands_of_a_table_begin_behind_its_first_row() {
    let slide = first_slide(
        r##"#style(name="Banded",type="table",table={first_row={fill="#111111"},banding={odd={fill="#222222"},even={fill="#333333"}}})
#section(body=false)[#box(position={width=inch(6),height=inch(3)})[
#table(style="Banded")[#row[#cell[A]] #row[#cell[B]] #row[#cell[C]] #row[#cell[D]]]
]]"##,
    );
    let slide = roxmltree::Document::parse(&slide).unwrap();
    let fills: Vec<_> = slide
        .descendants()
        .filter(|node| node.tag_name().name() == "tcPr")
        .filter_map(|cell| {
            let mut fills = cell
                .children()
                .filter(|node| node.tag_name().name() == "solidFill");
            fills.next()?.first_element_child()?.attribute("val")
        })
        .collect();
    assert_eq!(fills, ["111111", "222222", "333333", "222222"]);
}

#[test]
fn the_text_of_a_table_has_the_color_that_belongs_to_its_fill() {
    let colors = |table: &str, cells: &str| {
        let source = format!(
            "#document(body = false)\n\n#style(name = \"Normal\", run = {{ color = \"#e8ecf6\" }})\n\n#section[\n#table({table})[#row[#cell[A]] #row[{cells}]]\n]\n"
        );
        let slide = first_slide(&source);
        let slide = roxmltree::Document::parse(&slide).unwrap();
        let named = |node: &roxmltree::Node<'_, '_>, name: &str| node.tag_name().name() == name;
        let written: Vec<_> = slide
            .descendants()
            .filter(|node| named(node, "rPr"))
            .filter_map(|run| {
                let color = run.descendants().find(|node| named(node, "srgbClr"))?;
                color.attribute("val").map(str::to_owned)
            })
            .collect();
        let document = mote::compile(&source).unwrap();
        let resolver = mote::source::FileAssetResolver::new(".").unwrap();
        let planned = mote::render::plan(&document, &resolver, None).unwrap();
        let drawn: Vec<_> = planned.output.pages[0]
            .lines
            .iter()
            .map(|placed| placed.line.fragments[0].style.color.to_uppercase())
            .collect();
        assert_eq!(written, drawn, "{table} {cells}");
        written
    };
    assert_eq!(colors("", "#cell[B]"), ["111827", "111827"]);
    assert_eq!(
        colors(
            "first_row = { vertical_alignment = \"middle\" }",
            "#cell[B]"
        ),
        ["FFFFFF", "111827"]
    );
    let filled = "#cell(fill = \"#102040\")[B]";
    assert_eq!(colors("", filled), ["111827", "E8ECF6"]);
    let colored = "#cell[#span(color = \"#cc0000\")[B]]";
    assert_eq!(colors("", colored), ["111827", "CC0000"]);
    let plain = "borders = { all = { style = \"none\" } }";
    assert_eq!(colors(plain, "#cell[B]"), ["E8ECF6", "E8ECF6"]);
}

#[test]
fn the_fill_of_a_cell_may_show_what_lies_behind_it() {
    let source = concat!(
        "#document(body = false)\n\n#section[\n#table(cell = { fill = \"#336699\", opacity = 40 })[\n",
        "#row[#cell[A] #cell(fill = \"#cc0000\")[B] #cell(opacity = 60)[C]]\n]\n]\n",
    );
    let slide = first_slide(source);
    let faint = |color: &str, share: u32| {
        format!(r#"<a:srgbClr val="{color}"><a:alpha val="{share}000"/></a:srgbClr>"#)
    };
    assert_eq!(slide.matches(&faint("336699", 40)).count(), 1);
    assert_eq!(slide.matches(&faint("336699", 60)).count(), 1);
    assert_eq!(slide.matches(r#"<a:srgbClr val="CC0000"/>"#).count(), 1);
}

#[test]
fn each_level_of_a_list_lies_further_to_the_right() {
    let source = concat!(
        "#document(body = false)\n\n",
        "#set list(indent = { left = pt(20), hanging = pt(20), level = pt(30) })\n\n",
        "#section[\n- One\n  - Two\n\n#list[#item(indent = { left = pt(90) })[Three]]\n]\n",
    );
    let slide = first_slide(source);
    let places: Vec<_> = slide
        .split("marL=\"")
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap())
        .collect();
    assert_eq!(places, ["254000", "635000", "1143000"]);
}

#[test]
fn a_text_may_state_how_much_it_shrinks() {
    let slide = |text: &str| {
        first_slide(&format!(
            "#document(body = false)\n\n#section[\n#box(position = {{ width = pt(300), height = pt(200) }}, text = {{ {text} }})[Text]\n]\n"
        ))
    };
    for (stated, written) in [
        (
            "scale = 62.5, line_spacing_reduction = 20",
            r#" fontScale="62500" lnSpcReduction="20000""#,
        ),
        ("scale = \"90%\"", r#" fontScale="90000""#),
        ("line_spacing_reduction = 10", r#" lnSpcReduction="10000""#),
        ("scale = 100", ""),
    ] {
        let written = format!("<a:normAutofit{written}/>");
        assert!(
            slide(&format!("fit = \"shrink\", {stated}")).contains(&written),
            "{stated}"
        );
        assert!(!slide(stated).contains("normAutofit"), "{stated}");
    }
    for refused in [
        "scale = 0",
        "scale = 101",
        "line_spacing_reduction = -1",
        "scale = \"half\"",
    ] {
        let source = format!(
            "#shape(position = {{ width = pt(9), height = pt(9) }}, text = {{ {refused} }})"
        );
        assert!(mote::compile(&source).is_err(), "{refused}");
    }
}

#[test]
fn text_that_is_not_bold_says_so_where_the_style_of_powerpoint_is() {
    let table = |style: &str| {
        let slide = first_slide(&format!(
            "#style \"T\" (type = \"table\", table = {{ {style} }})\n\n#document(body = false)\n\n#section[\n#table(style = \"T\")[\n#row[#cell[Head]]\n#row[#cell[Text]]\n]\n]\n"
        ));
        [r#" b="1""#, r#" b="0""#].map(|weight| slide.matches(weight).count())
    };
    let borders = "borders = { all = { style = \"none\" } }";
    assert_eq!(table(r##"first_row = { fill = "#003366" }"##), [1, 0]);
    assert_eq!(table("first_row = { text = { bold = false } }"), [0, 1]);
    assert_eq!(
        table(&format!(
            r##"{borders}, first_row = {{ fill = "#003366" }}"##
        )),
        [0, 0]
    );
}

#[test]
fn numbers_of_slides_are_of_a_kind_that_powerpoint_has() {
    let written = |list: &str| {
        let source = format!(
            "#document(body = false)\n#box(position = {{ width = pt(300), height = pt(200) }})[\n{list}\n]"
        );
        let package = mote::pptx::emit_with_warnings(&mote::compile(&source).unwrap()).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(package.bytes)).unwrap();
        let mut slide = String::new();
        let mut part = archive.by_name("ppt/slides/slide1.xml").unwrap();
        part.read_to_string(&mut slide).unwrap();
        (slide, package.warnings)
    };
    for (list, kind) in [
        ("1. One", "arabicPeriod"),
        ("3) One", "arabicParenR\" startAt=\"3"),
        ("#ordered_list(ending = \"\")[#item[One]]", "arabicPlain"),
        (
            "#ordered_list(format = \"lower_alpha\", opening = \"(\", ending = \")\")[#item[One]]",
            "alphaLcParenBoth",
        ),
    ] {
        let (slide, warnings) = written(list);
        let number = format!("<a:buAutoNum type=\"{kind}\"/>");
        assert!(slide.contains(&number), "{list}: {slide}");
        assert!(warnings.is_empty(), "{warnings:?}");
    }
    let (slide, warnings) = written("#ordered_list(opening = \"[\", ending = \"]\")[#item[One]]");
    assert!(slide.contains("<a:buAutoNum type=\"arabicPeriod\"/>"));
    assert!(warnings.iter().any(|warning| warning.contains("[1]")));
}
