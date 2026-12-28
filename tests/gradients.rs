//! Gradients of shapes, boxes and pages in every output.
use mote::{
    layout::{GradientArea, PageOperation},
    render,
    source::FileAssetResolver,
};

fn plan(source: &str) -> render::Rendered<mote::layout::DocumentTextPlan> {
    let resolver = FileAssetResolver::new(".").unwrap();
    render::plan_with_fonts(&mote::compile(source).unwrap(), &resolver, None, None).unwrap()
}
fn shape(rest: &str) -> String {
    format!(
        "#document(body = false, page = {{ width = pt(300), height = pt(200) }})\n#shape(position = {{ x = pt(50), y = pt(50), width = pt(200), height = pt(100) }}, {rest})"
    )
}
/// The color of a pixel of the page at a point.
fn pixel(source: &str, [x, y]: [usize; 2]) -> [u8; 3] {
    let painted = render::paint_png(&plan(source).output, &Default::default()).unwrap();
    let page = &painted.output[0];
    let mut reader = png::Decoder::new(std::io::Cursor::new(&page.bytes))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut pixels).unwrap();
    let start = (y * page.width as usize + x) * 4;
    [pixels[start], pixels[start + 1], pixels[start + 2]]
}
fn near(actual: [u8; 3], expected: [u8; 3]) -> bool {
    actual
        .iter()
        .zip(expected)
        .all(|(first, second)| first.abs_diff(second) <= 4)
}

#[test]
fn colors_run_from_edge_to_edge_or_from_the_middle() {
    let colors = "gradient = { \"#ff0000\", \"#0000ff\" }";
    let down = shape(&format!("fill = {{ {colors} }}"));
    assert!(near(pixel(&down, [150, 51]), [252, 0, 3]));
    assert!(near(pixel(&down, [60, 100]), [127, 0, 127]));
    let across = shape(&format!("fill = {{ {colors}, angle = 0 }}"));
    assert!(near(pixel(&across, [51, 140]), [253, 0, 2]));
    assert!(near(pixel(&across, [200, 60]), [63, 0, 191]));
    let radial = shape(&format!("fill = {{ {colors}, kind = \"radial\" }}"));
    assert!(near(pixel(&radial, [150, 100]), [253, 0, 2]));
    assert!(near(pixel(&radial, [51, 51]), [2, 0, 253]));
}

#[test]
fn a_gradient_turns_with_its_shape_and_lies_behind_a_page() {
    let turned =
        shape("rotation = 90, fill = { gradient = { \"#ff0000\", \"#0000ff\" }, angle = 0 }");
    let page = &plan(&turned).output.pages[0];
    let axis = page
        .operations
        .iter()
        .find_map(|operation| match operation {
            PageOperation::Path(path) => match path.fill.as_ref()?.gradient.as_ref()?.area {
                GradientArea::Axis(ends) => Some(ends),
                GradientArea::Circle { .. } => None,
            },
            _ => None,
        });
    let [start, end] = axis.unwrap();
    assert!(
        (start[0] - 150.0).abs() < 1e-6 && start[1].abs() < 1e-6,
        "{start:?}"
    );
    assert!(
        (end[0] - 150.0).abs() < 1e-6 && (end[1] - 200.0).abs() < 1e-6,
        "{end:?}"
    );
    let behind = "#document(page = { width = pt(300), height = pt(200) }, background = { gradient = { \"#ff0000\", \"#0000ff\" } })\n\nText.";
    assert!(near(pixel(behind, [10, 100]), [127, 0, 127]));
}

#[test]
fn colors_without_a_position_stand_between_their_neighbors() {
    let source = shape(
        "fill = { gradient = { \"#ff0000\", \"#00ff00\", { color = \"#0000ff\", position = 40 }, \"#000000\" } }",
    );
    let page = &plan(&source).output.pages[0];
    let places = page
        .operations
        .iter()
        .find_map(|operation| match operation {
            PageOperation::Path(path) => {
                let gradient = path.fill.as_ref()?.gradient.as_ref()?;
                Some(
                    gradient
                        .stops
                        .iter()
                        .map(|(place, _)| *place)
                        .collect::<Vec<_>>(),
                )
            }
            _ => None,
        });
    assert_eq!(places.unwrap(), [0.0, 0.2, 0.4, 1.0]);
}

#[test]
fn an_invalid_gradient_is_an_error() {
    for (fill, message) in [
        ("{ gradient = { \"#ff0000\" } }", "two colors"),
        ("{ gradient = { \"red\", \"#ff0000\" } }", "hex color"),
        (
            "{ gradient = { \"#ff0000\", \"#00ff00\" }, kind = \"conic\" }",
            "kind",
        ),
        (
            "{ gradient = { \"#ff0000\", \"#00ff00\" }, angel = 3 }",
            "unknown fill.angel",
        ),
        (
            "{ gradient = { { color = \"#ff0000\", position = 90 }, { color = \"#00ff00\", position = 10 } } }",
            "ascend",
        ),
        (
            "{ gradient = { { color = \"#ff0000\", position = 190 }, \"#00ff00\" } }",
            "0 to 100",
        ),
    ] {
        let error = mote::compile(&shape(&format!("fill = {fill}"))).unwrap_err();
        assert!(error.message.contains(message), "{fill}: {}", error.message);
    }
}

/// The sheet on which turned objects are painted reaches beyond the page.
#[test]
fn a_turned_group_is_whole_where_it_would_pass_the_edge_before_it_is_turned() {
    let source = "#document(body = false, page = { width = pt(300), height = pt(200) })\n#group(position = { x = pt(0), y = pt(0) }, rotation = 90)[\n#shape(position = { x = pt(-60), y = pt(80), width = pt(180), height = pt(40) }, fill = \"#ff0000\")\n]";
    for y in [15, 100, 185] {
        assert_eq!(pixel(source, [30, y]), [255, 0, 0], "{y}");
    }
}
