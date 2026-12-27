#[path = "docx/support.rs"]
mod support;

const WORD_NAMESPACE: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

#[test]
fn page_geometry_matches_captured_models_and_packages() {
    for name in ["page-geometry", "page-overrides", "page-custom"] {
        support::compare_fixture(name);
    }
}

#[test]
fn named_sizes_and_aliases_map_to_expected_twips() {
    for (name, width, height) in [
        ("letter", "12240", "15840"),
        ("us_letter", "12240", "15840"),
        ("legal", "12240", "20160"),
        ("us_legal", "12240", "20160"),
        ("tabloid", "15840", "24480"),
        ("ledger", "15840", "24480"),
        ("a3", "16838", "23811"),
        ("A4", "11906", "16838"),
        ("a5", "8391", "11906"),
        ("custom", "12240", "15840"),
    ] {
        let package = support::package(&format!(
            "#document(page = {{ size = \"{name}\" }})\n#paragraph[Text]"
        ));
        let document = roxmltree::Document::parse(&package["word/document.xml"]).unwrap();
        let page = document
            .descendants()
            .find(|node| node.has_tag_name((WORD_NAMESPACE, "pgSz")))
            .unwrap();
        assert_eq!(page.attribute((WORD_NAMESPACE, "w")), Some(width), "{name}");
        assert_eq!(
            page.attribute((WORD_NAMESPACE, "h")),
            Some(height),
            "{name}"
        );
        assert!(page.attribute((WORD_NAMESPACE, "orient")).is_none());
    }
}

#[test]
fn portrait_preserves_explicit_dimensions_and_landscape_swaps_only_when_needed() {
    for (orientation, authored_width, authored_height, width, height) in [
        ("portrait", "pt(50)", "pt(25)", "1000", "500"),
        ("landscape", "pt(50)", "pt(25)", "1000", "500"),
        ("landscape", "pt(25)", "pt(50)", "1000", "500"),
        ("landscape", "0", "0", "0", "0"),
    ] {
        let package = support::package(&format!(
            "#document(page = {{ width = {authored_width}, height = {authored_height}, orientation = \"{orientation}\" }})"
        ));
        let document = roxmltree::Document::parse(&package["word/document.xml"]).unwrap();
        let page = document
            .descendants()
            .find(|node| node.has_tag_name((WORD_NAMESPACE, "pgSz")))
            .unwrap();
        assert_eq!(page.attribute((WORD_NAMESPACE, "w")), Some(width));
        assert_eq!(page.attribute((WORD_NAMESPACE, "h")), Some(height));
    }
}

#[test]
fn configuration_names_without_a_word_mapping_warn() {
    for (source, name) in [
        (
            "#document(default_color = \"#ff0000\")",
            "document.default_color",
        ),
        ("#document(page = { code = 1 })", "document.page.code"),
        (
            "#document(margin = { inside = pt(1) })",
            "document.margin.inside",
        ),
        (
            "#document(page_numbering = { start = 2 })",
            "document.page_numbering",
        ),
        (
            "#document(columns = { count = 2, widths = { pt(50), pt(100) } })",
            "document.columns.widths",
        ),
    ] {
        let actual = support::assert_ignored(source, name);
        let expected = support::package(if name == "document.columns.widths" {
            "#document(columns = { count = 2 })"
        } else {
            ""
        });
        for part in ["word/document.xml", "word/styles.xml"] {
            support::compare_xml(&actual[part], &expected[part], part);
        }
    }
}

#[test]
fn overflow_fails_without_partial_packages() {
    for source in [
        "#document(page = { width = pt(999999999999) })",
        "#document(margin = { top = inch(999999999999) })",
    ] {
        let document = mote::compile(source).unwrap();
        assert!(mote::docx::emit(&document).is_err(), "{source}");
    }
}

#[test]
fn columns_match_captured_models_and_packages() {
    for name in ["document-columns", "column-overrides", "column-metadata"] {
        support::compare_fixture(name);
    }
}

#[test]
fn explicit_column_count_controls_output_and_omitted_gap_stays_omitted() {
    for (fields, expected_count, expected_gap) in [
        ("count = 1", Some("1"), None),
        ("count = 2, gap = 0", Some("2"), Some("0")),
        ("count = 2, gap = pt(0.025)", Some("2"), Some("1")),
        ("gap = pt(20), separator = true", None, None),
    ] {
        let package = support::package(&format!("#document(columns = {{ {fields} }})"));
        let document = roxmltree::Document::parse(&package["word/document.xml"]).unwrap();
        let columns = document
            .descendants()
            .find(|node| node.has_tag_name((WORD_NAMESPACE, "cols")));
        assert_eq!(
            columns.and_then(|node| node.attribute((WORD_NAMESPACE, "num"))),
            expected_count
        );
        assert_eq!(
            columns.and_then(|node| node.attribute((WORD_NAMESPACE, "space"))),
            expected_gap
        );
    }
}

#[test]
fn unsupported_column_layouts_and_overflow_fail_explicitly() {
    for fields in [
        "count = 2, equal_width = false",
        "count = 2147483648",
        "count = 2, gap = inch(9999999999)",
    ] {
        let document = mote::compile(&format!("#document(columns = {{ {fields} }})")).unwrap();
        assert!(mote::docx::emit(&document).is_err(), "{fields}");
    }
}
