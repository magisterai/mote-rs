//! The borders of pictures, the heads of lines and the highlights of text have the
//! measures that PowerPoint and Word give them.
use mote::{
    layout::{PageOperation, PaintedPath},
    render,
    source::FileAssetResolver,
};
use std::{
    io::{Cursor, Read},
    path::Path,
};

fn planned(source: &str) -> render::Rendered<mote::layout::DocumentTextPlan> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases");
    let resolver = FileAssetResolver::new(root).unwrap();
    render::plan(&mote::compile(source).unwrap(), &resolver, None).unwrap()
}

fn picture(arguments: &str) -> String {
    format!(
        "#image(\"assets/mote-logo.png\", width = pt(100), height = pt(60), spacing = {{ after = pt(0) }}, {arguments})"
    )
}

/// Returns the bounds of the first picture and of its border.
fn bordered(source: &str) -> ([f64; 4], [f64; 4]) {
    let plan = planned(source).output;
    let operations = &plan.pages[0].operations;
    let picture = operations.iter().find_map(|operation| match operation {
        PageOperation::Image(image) => Some(image.clip),
        _ => None,
    });
    let border = operations.iter().find_map(|operation| match operation {
        PageOperation::PaintedRectangle {
            bounds,
            stroke: Some(_),
            ..
        } => Some(*bounds),
        _ => None,
    });
    (picture.unwrap(), border.unwrap())
}

fn assert_near(actual: &[f64], expected: &[f64]) {
    assert!(
        actual.len() == expected.len()
            && actual
                .iter()
                .zip(expected)
                .all(|(actual, expected)| (actual - expected).abs() < 1e-6),
        "{actual:?} is not {expected:?}"
    );
}

const BORDER: &str = "border = { width = pt(4), color = \"#1d4ed8\" }";

#[test]
fn a_border_lies_beyond_the_edges_of_a_picture() {
    let document = picture(BORDER);
    let slide = format!(
        "#document(body = false, page = {{ size = \"16:9\" }})\n#section[#box(position = {{ x = pt(50), y = pt(50), width = pt(100), height = pt(60) }}, fit = \"stretch\")[{document}]]"
    );
    for source in [document, slide] {
        let ([left, top, width, height], border) = bordered(&source);
        assert_near(&[width, height], &[100.0, 60.0]);
        assert_near(&border, &[left - 2.0, top - 2.0, width + 4.0, height + 4.0]);
    }
}

#[test]
fn a_border_takes_room_in_the_text_and_the_package_states_it() {
    let below = |border: &str| {
        let plan = planned(&format!("{}\n\nBelow.", picture(border))).output;
        plan.pages[0].lines[0].line.fragments[0].top
    };
    assert_near(&[below(BORDER) - below("title = \"none\"")], &[8.0]);

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases");
    let resolver = FileAssetResolver::new(root).unwrap();
    let document = mote::compile(&picture(BORDER)).unwrap();
    let package = mote::docx::emit_with_assets(&document, &resolver, None).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(package.bytes)).unwrap();
    let mut xml = String::new();
    archive
        .by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert!(xml.contains(r#"<wp:effectExtent l="50800" t="50800" r="50800" b="50800"/>"#));
}

#[test]
fn the_dashes_of_a_border_turn_over_with_the_picture() {
    let plan = planned(&picture(
        "flip_horizontal = true, border = { width = pt(4), style = \"dashed\" }",
    ))
    .output;
    let paths = paths(&plan);
    let [first, second] = [paths[0].points[0], paths[0].points[1]];
    assert!(paths[0].closed && first[1] == second[1]);
    assert_near(&[first[0] - second[0]], &[104.0]);
}

fn paths(plan: &mote::layout::DocumentTextPlan) -> Vec<&PaintedPath> {
    plan.pages[0]
        .operations
        .iter()
        .filter_map(|operation| match operation {
            PageOperation::Path(path) => Some(path),
            _ => None,
        })
        .collect()
}

fn arrow(border: &str, arrow: &str) -> String {
    format!(
        "#document(body = false, page = {{ size = \"16:9\" }})\n#section[#line(from = {{ x = pt(20), y = pt(100) }}, to = {{ x = pt(220), y = pt(100) }}, border = {{ color = \"#1d4ed8\", {border} }}, cap = \"round\", arrow = {arrow})]"
    )
}

#[test]
fn a_head_measures_two_three_or_five_widths_of_a_line_of_two_points_or_more() {
    for (width, unit) in [(0.5, 2.0), (2.0, 2.0), (6.0, 6.0)] {
        for (size, extent, notch) in [
            ("small", 2.0, 1.0),
            ("medium", 3.0, 2.0),
            ("large", 5.0, 3.0),
        ] {
            for (kind, inset) in [
                ("triangle", extent - 0.5),
                ("stealth", notch),
                ("oval", 0.0),
            ] {
                let source = arrow(
                    &format!("width = pt({width})"),
                    &format!("{{ end = \"{kind}\", end_size = \"{size}\" }}"),
                );
                let plan = planned(&source).output;
                let paths = paths(&plan);
                let range = |axis: usize| {
                    let values = paths[1].points.iter().map(|point| point[axis]);
                    values.clone().fold(f64::MIN, f64::max) - values.fold(f64::MAX, f64::min)
                };
                assert_near(&[range(0), range(1)], &[extent * unit; 2]);
                assert_near(&[paths[0].points[1][0]], &[220.0 - inset * unit]);
            }
        }
    }
}

#[test]
fn a_translucent_line_with_round_ends_stays_translucent() {
    let source = arrow("width = pt(6), opacity = 50", "\"none\"");
    let options = render::PngOptions {
        dots_per_inch: 72,
        ..Default::default()
    };
    let page = render::paint_png(&planned(&source).output, &options)
        .unwrap()
        .output
        .remove(0);
    let mut reader = png::Decoder::new(Cursor::new(page.bytes))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let information = reader.next_frame(&mut pixels).unwrap();
    let start = (100 * information.width as usize + 120) * information.color_type.samples();
    // Half of 1D4ED8 upon white.
    for (channel, expected) in pixels[start..start + 3].iter().zip([142_u8, 167, 236]) {
        assert!(
            channel.abs_diff(expected) <= 1,
            "{:?}",
            &pixels[start..start + 3]
        );
    }
}

/// Returns the lines of the first line of text on the first page: the distance
/// of the upper edge below the baseline, and the thickness.
fn rules(source: &str) -> Vec<[f64; 2]> {
    let plan = planned(source).output;
    let line = &plan.pages[0].lines[0].line;
    line.decorations
        .iter()
        .map(|rule| [rule.y - rule.width / 2.0 - line.baseline, rule.width])
        .collect()
}

fn on_a_slide(text: &str) -> String {
    format!(
        "#document(body = false, page = {{ size = \"16:9\" }})\n#section[#box(position = {{ x = pt(50), y = pt(50), width = pt(300), height = pt(300) }})[{text}]]"
    )
}

#[test]
fn an_underline_takes_its_place_from_the_font_in_steps_of_the_office_grid() {
    // Aptos asks for 0.0488 and 0.0244 of its size, which is 1.46 and 0.73 points.
    let text = |style: &str| {
        format!("#span(font = \"Aptos\", size = pt(30))[#underline(style = \"{style}\")[Hxn]]")
    };
    let assert_rules = |source: &str, expected: &[[f64; 2]]| {
        let actual = rules(source);
        assert_eq!(actual.len(), expected.len(), "{actual:?}");
        for (actual, expected) in actual.iter().zip(expected) {
            assert_near(actual, expected);
        }
    };
    assert_rules(&text("single"), &[[1.44, 0.72]]);
    assert_rules(&text("double"), &[[0.72, 0.48], [2.16, 0.48]]);
    assert_rules(&on_a_slide(&text("single")), &[[1.0, 1.0]]);
    // The two lines touch where a single one is a point thick.
    assert_rules(&on_a_slide(&text("double")), &[[0.0, 1.0], [1.0, 1.0]]);
    let thick = "#span(font = \"Arial\", size = pt(48))[#underline(style = \"double\")[Hxn]]";
    assert_rules(&on_a_slide(thick), &[[1.0, 2.0], [7.0, 2.0]]);
}

#[test]
fn an_underline_runs_on_straight_through_a_larger_word_and_a_superscript() {
    for text in [
        "#underline[Small #span(size = pt(28))[big] small]",
        "#underline[Text#superscript[super] and more]",
    ] {
        assert_eq!(rules(text).len(), 1, "{text}");
        assert_eq!(rules(&on_a_slide(text)).len(), 1, "{text}");
    }
}

/// Returns the baselines of the lines of a box, from its upper edge.
fn baselines(text: &str) -> Vec<f64> {
    let plan = planned(&on_a_slide(text)).output;
    let lines = plan.pages[0].lines.iter();
    lines.map(|line| line.line.baseline - 50.0).collect()
}

#[test]
fn the_mark_that_ends_a_line_of_a_slide_moves_its_baseline() {
    // Arial rises 0.8103 of a line, and Aptos, the font of the theme, 0.7692.
    let arial = |text: &str| format!("#span(font = \"Arial\", size = pt(50))[{text}]");
    assert_near(&baselines(&arial("Hxn")), &[47.0]);
    assert_near(&baselines(&arial("Hxn Hxn Hxn Hxn Hxn")), &[49.0, 107.0]);
    let broken = format!("{}\\\n{}", arial("Hxn"), arial("Hxn"));
    assert_near(&baselines(&broken), &[47.0, 107.0]);
}

#[test]
fn a_marker_of_a_slide_looks_like_the_first_word() {
    let source = on_a_slide("- #span(size = pt(28), color = \"#dc2626\")[Large] words");
    let plan = planned(&source).output;
    let marker = &plan.pages[0].lines[0].line.fragments[0];
    assert_eq!(marker.text, "•");
    assert!(marker.style.list_marker);
    assert_eq!(marker.style.color, "DC2626");
    assert_near(&[marker.style.measurement.size_points], &[28.0]);
}

/// Returns the start of the last text of a box, from its left edge.
fn last_start(text: &str) -> f64 {
    let plan = planned(&on_a_slide(text)).output;
    let fragments = &plan.pages[0].lines[0].line.fragments;
    fragments.last().unwrap().x - 50.0
}

#[test]
fn the_letters_of_a_slide_are_whole_eighths_of_a_point_wide() {
    // A letter of Arial that is 5.336 points wide takes 5.375, and one of 6.67
    // points takes 6.625.
    let text = |size: u32| {
        format!("#span(font = \"Arial\", size = pt({size}))[AVAVAV#span(color = \"#dc2626\")[x]]")
    };
    assert_near(&[last_start(&text(8))], &[6.0 * 5.375]);
    assert_near(&[last_start(&text(10))], &[6.0 * 6.625]);
    // From twelve points, each of the five pairs is 0.0742 of the size closer.
    let distance = 6.0 * 8.0 - last_start(&text(12));
    assert!(
        (distance - 5.0 * 12.0 * 152.0 / 2048.0).abs() < 0.05,
        "{distance}"
    );
}

#[test]
fn a_pair_is_kerned_across_a_change_of_colour_but_not_of_size() {
    let second = |attributes: &str| {
        last_start(&format!(
            "#span(font = \"Arial\", size = pt(48))[A#span({attributes})[V]]"
        ))
    };
    let apart = second("size = pt(40)");
    let together = second("color = \"#dc2626\"");
    assert!((apart - together - 48.0 * 152.0 / 2048.0).abs() < 0.05);
}

/// Returns the top and the height of each highlight of the first page.
fn highlights(source: &str) -> Vec<[f64; 2]> {
    let plan = planned(source).output;
    plan.pages[0]
        .text_lines()
        .flat_map(|line| &line.highlights)
        .map(|highlight| [highlight.top, highlight.height])
        .collect()
}

#[test]
fn a_highlight_is_one_band_across_scripts_and_sizes() {
    let marked = |spacing: &str| {
        format!(
            "#document(margin = {{ all = pt(72) }})\n#paragraph(spacing = {{ line = {spacing} }})[\
             #span(font = \"Helvetica\", size = pt(20))[#highlight(fill = \"#ffff00\")[text \
             #superscript[high] #span(size = pt(10))[small] #subscript[low]]]]"
        )
    };
    // Word gives Helvetica a line of six fifths of the size, and leaves the space
    // free that a multiple adds.
    for multiple in ["1.0", "1.5"] {
        let bands = highlights(&marked(&format!(
            "{{ rule = \"multiple\", value = {multiple} }}"
        )));
        assert_eq!(bands.len(), 1, "{bands:?}");
        assert_near(&bands[0], &[72.0, 24.0]);
    }
    let bands = highlights(&marked("{ rule = \"exact\", value = pt(40) }"));
    assert_near(&bands[0], &[72.0, 40.0]);
}

#[test]
fn a_highlight_of_a_slide_is_as_high_as_a_single_line() {
    let marked = |multiple: &str| {
        let bands = highlights(&format!(
            "#document(body = false, page = {{ size = \"16:9\" }})\n#section[#box(position = {{ x = pt(20), y = pt(20), width = \
             pt(300), height = pt(200) }})[#paragraph(font = \"Helvetica\", size = pt(20), \
             spacing = {{ line = {{ rule = \"multiple\", value = {multiple} }} }})[#highlight(\
             fill = \"#ffff00\")[text #superscript[high]]]]]"
        ));
        assert_eq!(bands.len(), 1, "{bands:?}");
        bands[0]
    };
    let single = marked("1.0");
    assert_near(&single, &[20.0, 24.0]);
    assert_eq!(marked("1.5")[1], single[1]);
    // A close line lets its highlight and its letters rise above the frame.
    let close = marked("0.8");
    assert_eq!(close[1], single[1]);
    assert!(close[0] < 20.0);
}
