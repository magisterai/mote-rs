//! A line with a route turns between its ends, by the connector presets of DrawingML.
use mote::{layout::PageOperation, render, source::FileAssetResolver};
use std::path::Path;

fn deck(objects: &str) -> mote::model::Document {
    mote::compile(&format!(
        "#document(body = false, page = {{ size = \"16:9\" }})\n#section[\n{objects}\n]\n"
    ))
    .unwrap()
}

/// The points of the lines of a deck, rounded to a tenth of a point.
fn courses(objects: &str) -> Vec<Vec<[f64; 2]>> {
    let document = deck(objects);
    let resolver = FileAssetResolver::new(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let planned = render::plan(&document, &resolver, None).unwrap().output;
    planned.pages[0]
        .operations
        .iter()
        .filter_map(|operation| match operation {
            PageOperation::Path(path) if !path.closed => Some(
                path.points
                    .iter()
                    .map(|point| point.map(|length| (length * 10.0).round() / 10.0))
                    .collect(),
            ),
            _ => None,
        })
        .collect()
}

fn slide(objects: &str) -> String {
    let package = mote::pptx::emit(&deck(objects)).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(package)).unwrap();
    let mut part = archive.by_name("ppt/slides/slide1.xml").unwrap();
    let mut markup = String::new();
    std::io::Read::read_to_string(&mut part, &mut markup).unwrap();
    markup
}

const SHAPES: &str = r#"#shape(name = "first", position = { x = pt(100), y = pt(100), width = pt(40), height = pt(20) })
#shape(name = "second", position = { x = pt(200), y = pt(200), width = pt(40), height = pt(20) })
"#;

fn joined(from: &str, to: &str, route: &str) -> String {
    format!(
        "{SHAPES}#line(from = {{ shape = \"first\", side = \"{from}\" }}, to = {{ shape = \"second\", side = \"{to}\" }}, route = \"{route}\")"
    )
}

#[test]
fn an_elbow_leaves_and_reaches_a_shape_on_the_stated_sides() {
    let expected: [(&str, &str, &[[f64; 2]]); 5] = [
        (
            "right",
            "left",
            &[
                [140.0, 110.0],
                [170.0, 110.0],
                [170.0, 210.0],
                [200.0, 210.0],
            ],
        ),
        (
            "right",
            "top",
            &[[140.0, 110.0], [220.0, 110.0], [220.0, 200.0]],
        ),
        (
            "right",
            "right",
            &[
                [140.0, 110.0],
                [258.0, 110.0],
                [258.0, 210.0],
                [240.0, 210.0],
            ],
        ),
        (
            "left",
            "top",
            &[
                [100.0, 110.0],
                [82.0, 110.0],
                [82.0, 155.0],
                [220.0, 155.0],
                [220.0, 200.0],
            ],
        ),
        (
            "top",
            "bottom",
            &[
                [120.0, 100.0],
                [120.0, 82.0],
                [170.0, 82.0],
                [170.0, 238.0],
                [220.0, 238.0],
                [220.0, 220.0],
            ],
        ),
    ];
    for (from, to, points) in expected {
        assert_eq!(courses(&joined(from, to, "elbow")), [points], "{from} {to}");
    }
}

#[test]
fn a_curve_has_the_ends_of_the_elbow_and_no_corner() {
    let courses = courses(&joined("right", "left", "curved"));
    let [course] = &courses[..] else {
        panic!("{courses:?}")
    };
    assert_eq!(course[0], [140.0, 110.0]);
    assert_eq!(course[course.len() - 1], [200.0, 210.0]);
    assert!(course.len() > 10);
}

#[test]
fn an_end_at_a_point_follows_the_other_end() {
    let line = |from: &str, to: &str| {
        courses(&format!(
            "{SHAPES}#line(from = {from}, to = {to}, route = \"elbow\")"
        ))
        .remove(0)
    };
    let shape = r#"{ shape = "first", side = "right" }"#;
    // Ahead of the shape, and behind the side at which the line leaves it.
    assert_eq!(
        line(shape, "{ x = pt(180), y = pt(50) }"),
        [[140.0, 110.0], [160.0, 110.0], [160.0, 50.0], [180.0, 50.0]]
    );
    assert_eq!(
        line("{ x = pt(60), y = pt(50) }", shape),
        [[60.0, 50.0], [158.0, 50.0], [158.0, 110.0], [140.0, 110.0]]
    );
    // Two points: along the longer distance first, and straight where there is one alone.
    assert_eq!(
        line("{ x = pt(0), y = pt(0) }", "{ x = pt(20), y = pt(60) }"),
        [[0.0, 0.0], [0.0, 30.0], [20.0, 30.0], [20.0, 60.0]]
    );
    let level = line("{ x = pt(0), y = pt(9) }", "{ x = pt(20), y = pt(9) }");
    assert!(level.iter().all(|point| point[1] == 9.0));
}

#[test]
fn a_turned_shape_gives_the_direction_of_its_site() {
    let course = courses(
        r#"#shape(name = "turned", rotation = 90, position = { x = pt(100), y = pt(100), width = pt(40), height = pt(20) })
#line(from = { shape = "turned", side = "right" }, to = { x = pt(300), y = pt(300) }, route = "elbow")"#,
    );
    assert_eq!(
        course,
        [[
            [120.0, 130.0],
            [120.0, 215.0],
            [300.0, 215.0],
            [300.0, 300.0]
        ]]
    );
}

#[test]
fn a_package_holds_the_connector_with_its_adjustments() {
    let markup = slide(&joined("top", "bottom", "curved"));
    assert!(
        markup.contains(r#"<a:xfrm rot="5400000" flipV="1">"#),
        "{markup}"
    );
    assert!(markup.contains(concat!(
        r#"prst="curvedConnector5"><a:avLst><a:gd name="adj1" fmla="val -15000"/>"#,
        r#"<a:gd name="adj2" fmla="val 50000"/><a:gd name="adj3" fmla="val 115000"/>"#
    )));
    let markup = slide(&joined("right", "top", "elbow"));
    assert!(markup.contains(r#"prst="bentConnector2"><a:avLst/>"#));
    let markup = slide(&joined("right", "top", "straight"));
    assert!(markup.contains(r#"prst="line"><a:avLst/>"#));
}

#[test]
fn a_group_reaches_as_far_as_the_route() {
    let markup = slide(&format!("#group[\n{}\n]", joined("left", "right", "elbow")));
    let (_, frame) = markup.split_once("<a:chExt cx=\"").unwrap();
    let (_, frame) = frame.split_once("<a:chExt cx=\"").unwrap();
    let width: f64 = frame.split('"').next().unwrap().parse().unwrap();
    // From 18 points before the first shape to 18 points after the second.
    assert!((width / 12700.0 - 176.0).abs() < 0.01, "{width}");
}

#[test]
fn a_route_is_one_of_three() {
    let error = mote::compile(
        "#line(from = { x = pt(0), y = pt(0) }, to = { x = pt(9), y = pt(9) }, route = \"round\")",
    )
    .unwrap_err();
    assert!(error.message.contains("route"), "{}", error.message);
}

#[test]
fn the_course_of_a_line_is_told_as_it_is_painted() {
    let line = "#line(from = { x = pt(100), y = pt(100) }, to = { x = pt(300), y = pt(200) }, route = \"elbow\")";
    let document = deck(line);
    let elements = document.sections[0].content.iter();
    let attributes = elements
        .filter_map(|node| match node {
            mote::model::Content::Element(element) => Some(&element.attributes),
            mote::model::Content::Text(_) => None,
        })
        .next()
        .unwrap();
    let course = mote::layout::line_course(attributes);
    let rounded = |point: &[f64; 2]| point.map(|length| (length * 10.0).round() / 10.0);
    let course: Vec<_> = course.iter().map(rounded).collect();
    assert_eq!(vec![course.clone()], courses(line));
    assert_eq!(
        course,
        [
            [100.0, 100.0],
            [200.0, 100.0],
            [200.0, 200.0],
            [300.0, 200.0]
        ]
    );
}
