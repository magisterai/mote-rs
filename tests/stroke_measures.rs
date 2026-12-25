//! The borders of pictures and the heads of lines have the measures that
//! PowerPoint and Word give them.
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
        "#presentation(size = \"wide\")\n#slide[#box(position = {{ x = pt(50), y = pt(50), width = pt(100), height = pt(60) }}, fit = \"stretch\")[{document}]]"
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
        "#presentation(size = \"wide\")\n#slide[#line(from = {{ x = pt(20), y = pt(100) }}, to = {{ x = pt(220), y = pt(100) }}, border = {{ color = \"#1d4ed8\", {border} }}, cap = \"round\", arrow = {arrow})]"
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
