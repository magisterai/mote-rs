//! A line whose end names a shape meets that shape at a connection site, the
//! point that the `cxnLst` of its preset definition gives and to which
//! PowerPoint attaches a connector.
use mote::{layout::PageOperation, render, source::FileAssetResolver};
use std::path::Path;

const KINDS: [&str; 167] = [
    "rectangle",
    "round_rect",
    "ellipse",
    "triangle",
    "diamond",
    "hexagon",
    "chevron",
    "cloud",
    "parallelogram",
    "trapezoid",
    "terminator",
    "document",
    "predefined_process",
    "manual_input",
    "preparation",
    "delay",
    "off_page_connector",
    "stored_data",
    "cylinder",
    "cube",
    "pentagon",
    "octagon",
    "right_triangle",
    "plus",
    "right_arrow",
    "left_arrow",
    "up_arrow",
    "down_arrow",
    "left_right_arrow",
    "notched_right_arrow",
    "home_plate",
    "circular_arrow",
    "rect_callout",
    "round_rect_callout",
    "ellipse_callout",
    "snip_rect",
    "round_top_rect",
    "folded_corner",
    "frame",
    "pie",
    "arc",
    "donut",
    "block_arc",
    "left_brace",
    "right_brace",
    "star4",
    "star5",
    "heart",
    "lightning_bolt",
    "teardrop",
    "non_isosceles_trapezoid",
    "heptagon",
    "decagon",
    "dodecagon",
    "star6",
    "star7",
    "star8",
    "star10",
    "star12",
    "star16",
    "star24",
    "star32",
    "round_single_rect",
    "round_diagonal_rect",
    "snip_round_rect",
    "snip_top_rect",
    "snip_diagonal_rect",
    "plaque",
    "pie_wedge",
    "no_symbol",
    "striped_right_arrow",
    "bent_up_arrow",
    "up_down_arrow",
    "left_up_arrow",
    "left_right_up_arrow",
    "quad_arrow",
    "left_arrow_callout",
    "right_arrow_callout",
    "up_arrow_callout",
    "down_arrow_callout",
    "left_right_arrow_callout",
    "up_down_arrow_callout",
    "quad_arrow_callout",
    "bent_arrow",
    "u_turn_arrow",
    "left_circular_arrow",
    "left_right_circular_arrow",
    "curved_right_arrow",
    "curved_left_arrow",
    "curved_up_arrow",
    "curved_down_arrow",
    "swoosh_arrow",
    "sun",
    "moon",
    "smiley_face",
    "explosion1",
    "explosion2",
    "bevel",
    "half_frame",
    "l_shape",
    "diagonal_stripe",
    "chord",
    "left_bracket",
    "right_bracket",
    "bracket_pair",
    "brace_pair",
    "callout1",
    "callout2",
    "callout3",
    "accent_callout1",
    "accent_callout2",
    "accent_callout3",
    "border_callout1",
    "border_callout2",
    "border_callout3",
    "accent_border_callout1",
    "accent_border_callout2",
    "accent_border_callout3",
    "cloud_callout",
    "ribbon",
    "ribbon_up",
    "curved_ribbon",
    "curved_ribbon_up",
    "left_right_ribbon",
    "vertical_scroll",
    "horizontal_scroll",
    "wave",
    "double_wave",
    "input_output",
    "internal_storage",
    "multidocument",
    "manual_operation",
    "punched_card",
    "punched_tape",
    "summing_junction",
    "or",
    "collate",
    "sort",
    "merge",
    "offline_storage",
    "magnetic_tape",
    "magnetic_disk",
    "magnetic_drum",
    "display",
    "action_button_blank",
    "action_button_home",
    "action_button_help",
    "action_button_information",
    "action_button_forward_next",
    "action_button_back_previous",
    "action_button_end",
    "action_button_beginning",
    "action_button_return",
    "action_button_document",
    "action_button_sound",
    "action_button_movie",
    "gear6",
    "gear9",
    "math_plus",
    "math_minus",
    "math_multiply",
    "math_divide",
    "math_equal",
    "math_not_equal",
    "corner_tabs",
    "square_tabs",
    "plaque_tabs",
];

/// The kinds whose definitions set a site apart from their outline, such as the middle
/// of the upper end of a disk.
const APART: [&str; 7] = [
    "cloud_callout",
    "multidocument",
    "magnetic_disk",
    "magnetic_drum",
    "gear6",
    "gear9",
    "square_tabs",
];

fn deck(objects: &str) -> String {
    format!("#document(body = false, page = {{ size = \"16:9\" }})\n#section[\n{objects}\n]\n")
}

/// A path that native output fills: its points, and whether it is closed.
type Outline = (Vec<[f64; 2]>, bool);

/// Returns the paths that native output fills for the one shape of the slide,
/// and the start of each line.
fn outlines_and_starts(source: &str) -> (Vec<Outline>, Vec<[f64; 2]>) {
    let document = mote::compile(source).unwrap();
    let resolver = FileAssetResolver::new(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let plan = render::plan(&document, &resolver, None).unwrap();
    let mut outlines = Vec::new();
    let mut starts = Vec::new();
    for operation in &plan.output.pages[0].operations {
        let PageOperation::Path(path) = operation else {
            continue;
        };
        if path.fill.is_some() {
            outlines.push((path.points.clone(), path.closed));
            let further = path.further.iter();
            outlines.extend(further.map(|points| (points.clone(), true)));
        } else {
            starts.push(path.points[0]);
        }
    }
    (outlines, starts)
}

/// Returns the distance from `point` to the nearest edge of the path
/// `outline`.
fn distance(point: [f64; 2], (outline, closed): &Outline) -> f64 {
    (0..outline.len() - usize::from(!closed))
        .map(|index| {
            let start = outline[index];
            let end = outline[(index + 1) % outline.len()];
            let edge = [end[0] - start[0], end[1] - start[1]];
            let length = edge[0] * edge[0] + edge[1] * edge[1];
            let along = if length == 0.0 {
                0.0
            } else {
                (((point[0] - start[0]) * edge[0] + (point[1] - start[1]) * edge[1]) / length)
                    .clamp(0.0, 1.0)
            };
            (point[0] - start[0] - along * edge[0]).hypot(point[1] - start[1] - along * edge[1])
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn every_site_of_every_kind_lies_on_the_outline_that_native_output_draws() {
    let line = |end: &str| {
        format!(
            "#line(from = {{ shape = \"Target\", {end} }}, to = {{ x = inch(0.5), y = inch(0.5) }})\n"
        )
    };
    for transform in ["", "rotation = 30, flip_horizontal = true,"] {
        for kind in KINDS {
            let shape = format!(
                "#shape(name = \"Target\", kind = \"{kind}\", {transform} fill = \"#dce6f1\", position = {{ x = inch(3), y = inch(2), width = inch(1.8), height = inch(1.1) }})\n"
            );
            // The sites of a kind are those that a line may name.
            let sites = (0..)
                .map(|site| format!("site = {site}"))
                .take_while(|end| mote::compile(&deck(&format!("{shape}{}", line(end)))).is_ok());
            let ends: Vec<String> = ["top", "bottom", "left", "right"]
                .map(|side| format!("side = \"{side}\""))
                .into_iter()
                .chain(sites)
                .collect();
            assert!(ends.len() >= 6, "{kind}");
            let lines: String = ends.iter().map(|end| line(end)).collect();
            let (outlines, starts) = outlines_and_starts(&deck(&format!("{shape}{lines}")));
            assert_eq!(starts.len(), ends.len(), "{kind}");
            // The third site of a block arc is the centre of its frame, which
            // the arc does not pass.
            let centre = (kind == "block_arc").then(|| starts[6]);
            for (end, start) in ends.iter().zip(starts) {
                if centre == Some(start) || APART.contains(&kind) {
                    continue;
                }
                let distance = outlines
                    .iter()
                    .map(|outline| distance(start, outline))
                    .fold(f64::INFINITY, f64::min);
                assert!(distance < 0.5, "{kind} {transform} {end}: {distance}");
            }
        }
    }
}

#[test]
fn a_side_takes_the_site_that_faces_it_nearest_its_middle() {
    let source = deck(
        r#"#shape(name = "Input", kind = "parallelogram", position = { x = inch(1), y = inch(2), width = inch(1.8), height = inch(0.8) })
#shape(name = "Ship", kind = "chevron", position = { x = inch(4), y = inch(2), width = inch(1.8), height = inch(0.8) })
#line(from = { shape = "Input", side = "right" }, to = { shape = "Ship", side = "left" }, arrow = "triangle")"#,
    );
    let document = mote::compile(&source).unwrap();
    let json: serde_json::Value =
        serde_json::from_str(&mote::json::to_json(&document).unwrap()).unwrap();
    let line = &json["content"][2]["attributes"];
    // The right site of the parallelogram lies an eighth of its height within
    // the frame, and the left site of the chevron at its notch.
    assert_eq!(line["from"]["x"]["text"], "194.4pt");
    assert_eq!(line["from"]["y"]["text"], "172.8pt");
    assert_eq!(line["from"]["site"], 2.0);
    assert_eq!(line["to"]["x"]["text"], "316.8pt");
    assert_eq!(line["to"]["site"], 1.0);
}

#[test]
fn a_pptx_connector_records_the_shapes_and_sites_that_it_joins() {
    let source = deck(
        r#"#line(from = { shape = "First", side = "bottom" }, to = { shape = "Third", site = 3 })
#shape(name = "First", kind = "hexagon", position = { x = inch(1), y = inch(1), width = inch(2), height = inch(1) })
#shape(name = "Third", kind = "ellipse", position = { x = inch(7), y = inch(1), width = inch(2), height = inch(1) })
#group[
  #shape(name = "Second", kind = "ellipse", position = { x = inch(4), y = inch(3), width = inch(2), height = inch(1) })
  #line(from = { shape = "Second", side = "top" }, to = { x = inch(6), y = inch(1) })
]"#,
    );
    let document = mote::compile(&source).unwrap();
    let resolver = FileAssetResolver::new(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let package =
        mote::pptx::emit_with_options(&document, &resolver, None, &Default::default()).unwrap();
    assert_eq!(package.warnings, Vec::<String>::new());
    let xml = slide_xml(package.bytes);
    let tree = roxmltree::Document::parse(&xml).unwrap();
    let identifier = |name: &str| {
        tree.descendants()
            .find(|node| node.has_tag_name("cNvPr") && node.attribute("name") == Some(name))
            .unwrap()
            .attribute("id")
            .unwrap()
            .to_owned()
    };
    let connections: Vec<_> = tree
        .descendants()
        .filter(|node| node.has_tag_name("stCxn") || node.has_tag_name("endCxn"))
        .map(|node| {
            (
                node.tag_name().name().to_owned(),
                node.attribute("id").unwrap().to_owned(),
                node.attribute("idx").unwrap().to_owned(),
            )
        })
        .collect();
    let connection =
        |kind: &str, name: &str, site: &str| (kind.to_owned(), identifier(name), site.to_owned());
    // The bottom of a hexagon has two sites, the right of which comes first.
    assert_eq!(
        connections,
        [
            connection("stCxn", "First", "1"),
            connection("endCxn", "Third", "3"),
            connection("stCxn", "Second", "0"),
        ]
    );
}

#[test]
fn a_line_names_one_shape_of_its_own_slide_or_group() {
    let shape = r#"#shape(name = "Box", position = { x = inch(1), y = inch(1), width = inch(1), height = inch(1) })"#;
    for (objects, message) in [
        (
            format!(
                r#"{shape} #line(from = {{ shape = "Other", side = "top" }}, to = {{ x = inch(3), y = inch(3) }})"#
            ),
            "line.from names shape \"Other\", which its slide or group does not hold",
        ),
        (
            format!(
                r#"{shape} {shape} #line(from = {{ x = inch(3), y = inch(3) }}, to = {{ shape = "Box", side = "top" }})"#
            ),
            "line.to names shape \"Box\", which more than one shape bears",
        ),
        (
            format!(
                r#"#group[{shape}] #line(from = {{ shape = "Box", side = "top" }}, to = {{ x = inch(3), y = inch(3) }})"#
            ),
            "line.from names shape \"Box\", which its slide or group does not hold",
        ),
        (
            format!(
                r#"{shape} #line(from = {{ shape = "Box", site = 4 }}, to = {{ x = inch(3), y = inch(3) }})"#
            ),
            "line.from: site 4 does not exist; the shape has sites 0 to 3",
        ),
        (
            format!(
                r#"{shape} #line(from = {{ shape = "Box" }}, to = {{ x = inch(3), y = inch(3) }})"#
            ),
            "line.from requires a side or a site of its shape",
        ),
        (
            format!(
                r#"{shape} #line(from = {{ shape = "Box", side = "top", x = inch(1) }}, to = {{ x = inch(3), y = inch(3) }})"#
            ),
            "line.from takes a shape or x and y, not both",
        ),
    ] {
        let error = mote::compile(&deck(&objects)).unwrap_err();
        assert_eq!(error.message, message);
    }
}

fn slide_xml(bytes: Vec<u8>) -> String {
    use std::io::{Cursor, Read};
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    archive
        .by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}
