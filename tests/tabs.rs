#[path = "docx/support.rs"]
mod support;

use mote::{compile, json::to_json};

#[test]
fn inline_tabs_match_the_captured_model_and_package() {
    support::compare_fixture("inline-tabs");
}

#[test]
fn tabs_are_inline_nodes_and_metadata_uses_shared_merging() {
    let document = compile(
        r#"#paragraph[Left#tab(note = "outer", properties = { note = "inner", extra = 2 })Right]"#,
    )
    .unwrap();
    let output: serde_json::Value = serde_json::from_str(&to_json(&document).unwrap()).unwrap();
    let tab = &output["content"][0]["children"][1];
    assert_eq!(tab["kind"], "tab");
    assert_eq!(tab["category"], "inline");
    assert_eq!(tab["attributes"]["note"], "inner");
    assert_eq!(tab["attributes"]["extra"], 2.0);
    assert!(tab.get("children").is_none());
    let parts = support::assert_ignored(
        r#"#paragraph[Left#tab(note = "outer", properties = { note = "inner", extra = 2 })Right]"#,
        "tab.note",
    );
    assert!(parts["word/document.xml"].contains("<w:tab/>"));
}

#[test]
fn tab_body_positionals_and_nonobject_properties_are_invalid() {
    for source in ["#tab(1)", "#tab()[text]", "#tab(properties = false)"] {
        assert!(compile(source).is_err(), "{source}");
    }
}

#[test]
fn a_tab_begins_a_line_and_is_trimmed_at_its_end_unless_preserved() {
    for (source, expected_tabs) in [
        ("#paragraph[#tab()  text  #tab()]", 1),
        ("#paragraph[before#tab()#tab()after]", 2),
        ("#paragraph[before#line_break()#tab()after]", 1),
        ("#paragraph[before#tab()#line_break()after]", 0),
        ("#paragraph[#code(preserve_space = true)[#tab()]  text]", 1),
        ("#paragraph[text  #code(preserve_space = true)[#tab()]]", 1),
    ] {
        let package = support::package(source);
        assert_eq!(
            package["word/document.xml"].matches("<w:tab/>").count(),
            expected_tabs,
            "{source}"
        );
    }
}

#[test]
fn edge_trimming_does_not_hide_unmapped_tab_metadata() {
    for source in [
        "#paragraph[#tab(note = 1)text]",
        "#list[#item[text#tab(note = 1)]]",
    ] {
        support::assert_ignored(source, "tab.note");
    }
}

fn native_fragments(body: &str) -> Vec<(String, f64, f64)> {
    let source = format!(
        "#document(page = {{size = \"letter\"}}, margin = {{left = inch(1), right = inch(1)}})\n{body}"
    );
    let document = compile(&source).unwrap();
    let resolver = mote::source::FileAssetResolver::from_current_directory().unwrap();
    let planned = mote::render::plan(&document, &resolver, None).unwrap();
    planned
        .output
        .pages
        .iter()
        .flat_map(|page| &page.lines)
        .flat_map(|placed| &placed.line.fragments)
        .map(|fragment| (fragment.text.clone(), fragment.x, fragment.width))
        .collect()
}

fn fragment(fragments: &[(String, f64, f64)], text: &str) -> (f64, f64) {
    let (_, x, width) = fragments
        .iter()
        .find(|(candidate, _, _)| candidate.trim() == text)
        .unwrap_or_else(|| panic!("{text} in {fragments:?}"));
    (*x, *width)
}

#[test]
fn native_tab_stops_align_text_to_authored_and_default_positions() {
    let margin = 72.0;
    let right = native_fragments("#paragraph(tabs = {right = inch(4)})[Left#tab()Right]");
    let (x, width) = fragment(&right, "Right");
    assert!((x + width - (margin + 288.0)).abs() < 0.01, "{right:?}");

    let centered = native_fragments(
        "#paragraph(tabs = {position = inch(3), alignment = \"center\"})[A#tab()Centred]",
    );
    let (x, width) = fragment(&centered, "Centred");
    assert!(
        (x + width / 2.0 - (margin + 216.0)).abs() < 0.01,
        "{centered:?}"
    );

    let decimal = |amount: &str| {
        let fragments = native_fragments(&format!(
            "#paragraph(tabs = {{decimal = inch(3)}})[Fee#tab(){amount}]"
        ));
        fragment(&fragments, amount)
    };
    let (short, _) = decimal("7.5");
    let (long, _) = decimal("17.5");
    assert!(long < short);

    let leader = native_fragments(
        "#paragraph(tabs = {position = inch(4), alignment = \"right\", leader = \"dot\"})[Name#tab()12]",
    );
    let (dots_x, dots_width) = leader
        .iter()
        .find(|(text, _, _)| text.starts_with("...."))
        .map(|(_, x, width)| (*x, *width))
        .unwrap();
    let (number_x, _) = fragment(&leader, "12");
    // The dots stand at multiples of their width from the edge of the page.
    let dot = 11.0 * 0.278;
    assert!(
        (dots_x / dot - (dots_x / dot).round()).abs() < 0.01,
        "{leader:?}"
    );
    let room = number_x - dots_x - dots_width;
    assert!((0.0..dot).contains(&room), "{leader:?}");

    let defaults = native_fragments("#paragraph[A#tab()after]");
    assert!((fragment(&defaults, "after").0 - (margin + 36.0)).abs() < 0.01);
}

#[test]
fn unusable_tab_stops_report_their_missing_native_effect() {
    let document = compile("#paragraph(tabs = {stops = {position = pt(36)}})[A#tab()B]").unwrap();
    let resolver = mote::source::FileAssetResolver::from_current_directory().unwrap();
    let planned = mote::render::plan(&document, &resolver, None).unwrap();
    assert!(
        planned.warnings.iter().any(
            |warning| warning.ends_with(".tabs is retained but has no native rendering effect")
        )
    );
    let usable = compile("#paragraph(tabs = {right = pt(72)})[A#tab()B]").unwrap();
    let planned = mote::render::plan(&usable, &resolver, None).unwrap();
    assert!(
        !planned
            .warnings
            .iter()
            .any(|warning| warning.contains(".tabs"))
    );
}

#[test]
fn the_stops_of_a_style_replace_those_beneath_it() {
    let styles = concat!(
        "#style \"Normal\" (paragraph = { tabs = { { position = pt(100) }, { position = pt(200) } } })\n",
        "#style \"Child\" extends \"Normal\" (paragraph = { tabs = { { position = pt(200) } } })\n\n",
    );
    let clear = |place: u32| format!(r#"<w:tab w:val="clear" w:pos="{place}"/>"#);
    let parts = support::package(&format!(
        "{styles}#paragraph \"Child\"(tabs = {{ {{ position = pt(300) }} }})[A#tab()B]"
    ));
    let cleared = |part: &str| parts[part].matches("w:val=\"clear\"").count();
    assert!(parts["word/styles.xml"].contains(&clear(2000)));
    assert_eq!(cleared("word/styles.xml"), 1);
    assert!(parts["word/document.xml"].contains(&clear(4000)));
    assert_eq!(cleared("word/document.xml"), 1);
}

#[test]
fn the_document_states_the_distance_between_the_usual_stops() {
    let places = |setting: &str| {
        let fragments = native_fragments(&format!(
            "#document({setting})\n#paragraph[A#tab()one#tab()two]\n\n#paragraph(tabs = {{ {{ position = pt(100) }} }})[B#tab()three#tab()four]"
        ));
        // The text begins an inch from the edge of the page.
        ["one", "two", "three", "four"].map(|text| (fragment(&fragments, text).0 - 72.0).round())
    };
    assert_eq!(places("body = true"), [36.0, 72.0, 100.0, 144.0]);
    assert_eq!(places("default_tab = inch(1)"), [72.0, 144.0, 100.0, 144.0]);
    assert_eq!(places("default_tab = pt(50)"), [50.0, 100.0, 100.0, 150.0]);
    for (value, message) in [
        ("0", "default_tab must be positive"),
        ("inch(-1)", "default_tab"),
        ("\"wide\"", "default_tab"),
    ] {
        let error = compile(&format!("#document(default_tab = {value})")).unwrap_err();
        assert!(
            error.message.contains(message),
            "{value}: {}",
            error.message
        );
    }
}

#[test]
fn packages_state_the_distance_between_the_usual_stops() {
    use std::io::{Cursor, Read};
    let part = |package: Vec<u8>, name: &str| {
        let mut archive = zip::ZipArchive::new(Cursor::new(package)).unwrap();
        let mut text = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        text
    };
    for (setting, twips, units) in [
        ("", "720", "457200"),
        ("default_tab = pt(50)", "1000", "635000"),
    ] {
        let document = compile(&format!("#document({setting})\nA#tab()B")).unwrap();
        let settings = part(mote::docx::emit(&document).unwrap(), "word/settings.xml");
        assert!(
            settings.contains(&format!("<w:defaultTabStop w:val=\"{twips}\"/>")),
            "{settings}"
        );
        let package = mote::pptx::emit(&document).unwrap();
        for name in ["ppt/presentation.xml", "ppt/slideMasters/slideMaster1.xml"] {
            let text = part(package.clone(), name);
            assert!(text.contains(&format!("defTabSz=\"{units}\"")), "{name}");
        }
    }
}
