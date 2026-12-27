//! A shape that states its own outline has it in the editable packages and in
//! both native painters.
use mote::{layout::PageOperation, render, source::FileAssetResolver};
use std::{
    io::{Cursor, Read},
    path::Path,
};

const HOLE: &str = "M 0 0 H 1 V 1 H 0 Z M 0.25 0.25 H 0.75 V 0.75 H 0.25 Z";
const HOLE_THE_OTHER_WAY: &str = "M 0 0 H 1 V 1 H 0 Z M 0.25 0.25 V 0.75 H 0.75 V 0.25 Z";

fn shape(arguments: &str) -> String {
    let position = "position = { x = pt(100), y = pt(100), width = pt(200), height = pt(100) }";
    format!("#shape({position}, {arguments})")
}

fn slide(objects: &str) -> String {
    format!("#document(body = false, page = {{ size = \"16:9\" }})\n#section[\n{objects}\n]\n")
}

fn refusal(source: &str) -> String {
    mote::compile(source).unwrap_err().message
}

fn part(package: Vec<u8>, name: &str) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(package)).unwrap();
    let mut xml = String::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

fn planned(source: &str) -> render::Rendered<mote::layout::DocumentTextPlan> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let resolver = FileAssetResolver::new(root).unwrap();
    render::plan(&mote::compile(source).unwrap(), &resolver, None).unwrap()
}

/// Returns the colour at a point of the first page, stated in points.
fn painted(source: &str, [x, y]: [usize; 2]) -> [u8; 3] {
    let options = render::PngOptions {
        dots_per_inch: 72,
        ..Default::default()
    };
    let page = render::paint_png(&planned(source).output, &options)
        .unwrap()
        .output
        .remove(0);
    let mut reader = png::Decoder::new(Cursor::new(page.bytes))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let information = reader.next_frame(&mut pixels).unwrap();
    let samples = information.color_type.samples();
    let start = (y * information.width as usize + x) * samples;
    pixels[start..start + 3].try_into().unwrap()
}

#[test]
fn both_packages_hold_the_outline_as_an_editable_path() {
    let shape =
        shape("fill = \"#003a70\", outline = \"M 0 0 L 1 0 Q 1 1 0.8 1 C 0.5 1 0.2 1 0 0.5 Z\"");
    let document = mote::docx::emit(&mote::compile(&shape).unwrap()).unwrap();
    let presentation = mote::pptx::emit(&mote::compile(&slide(&shape)).unwrap()).unwrap();
    for xml in [
        part(document, "word/document.xml"),
        part(presentation, "ppt/slides/slide1.xml"),
    ] {
        let path = concat!(
            r#"<a:path w="2540000" h="1270000">"#,
            r#"<a:moveTo><a:pt x="0" y="0"/></a:moveTo>"#,
            r#"<a:lnTo><a:pt x="2540000" y="0"/></a:lnTo>"#,
            r#"<a:quadBezTo><a:pt x="2540000" y="1270000"/><a:pt x="2032000" y="1270000"/></a:quadBezTo>"#,
            r#"<a:cubicBezTo><a:pt x="1270000" y="1270000"/><a:pt x="508000" y="1270000"/><a:pt x="0" y="635000"/></a:cubicBezTo>"#,
            r#"<a:close/></a:path>"#
        );
        assert!(xml.contains(path), "{xml}");
        assert!(
            xml.contains(r#"<a:rect l="0" t="0" r="r" b="b"/>"#),
            "{xml}"
        );
        // Four corners, and the middles of the two straight edges.
        assert_eq!(xml.matches("<a:cxn ").count(), 6);
        assert!(!xml.contains("<a:prstGeom"), "{xml}");
    }
}

#[test]
fn a_contour_within_another_leaves_a_hole_whichever_way_it_runs() {
    for outline in [HOLE, HOLE_THE_OTHER_WAY] {
        let source = slide(&shape(&format!(
            "fill = \"#c2410c\", outline = \"{outline}\""
        )));
        assert_eq!(painted(&source, [110, 110]), [0xc2, 0x41, 0x0c]);
        assert_eq!(painted(&source, [200, 150]), [0xff; 3]);
    }
}

#[test]
fn an_open_contour_is_a_line_and_is_filled_as_if_it_were_closed() {
    let paths = |arguments: &str| {
        let plan = planned(&slide(&shape(arguments))).output;
        let operations = plan.pages.into_iter().flat_map(|page| page.operations);
        operations
            .filter_map(|operation| match operation {
                PageOperation::Path(path) => Some((path.closed, path.fill.is_some())),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let outline = "outline = \"M 0 1 L 0.5 0 L 1 1\", border = { width = pt(2) }";
    assert_eq!(paths(outline), [(false, false)]);
    assert_eq!(
        paths(&format!("fill = \"#fde68a\", {outline}")),
        [(true, true), (false, false)]
    );
}

/// Returns the share of black at each of some heights of a page, stated in
/// points, across the point `x`.
fn shares(source: &str, x: f64, heights: &[f64]) -> Vec<f64> {
    let options = render::PngOptions {
        dots_per_inch: 288,
        ..Default::default()
    };
    let page = render::paint_png(&planned(source).output, &options)
        .unwrap()
        .output
        .remove(0);
    let mut reader = png::Decoder::new(Cursor::new(page.bytes))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let information = reader.next_frame(&mut pixels).unwrap();
    let samples = information.color_type.samples();
    let share = |height: &f64| {
        let row = (height * 4.0).round() as usize;
        let column = (x * 4.0).round() as usize;
        1.0 - f64::from(pixels[(row * information.width as usize + column) * samples]) / 255.0
    };
    heights.iter().map(share).collect()
}

#[test]
fn a_shadow_fades_as_that_of_office_does() {
    // The shares were read from the transparency of the shadow of a blur of six
    // points and an opacity of 60 percent in PowerPoint's export, at each point
    // from three beyond the edge to three within it. Word's agrees with them.
    let office = [0.07, 0.16, 0.31, 0.49, 0.68, 0.83, 0.93];
    let source = slide(&shape(
        "fill = \"#ffffff\", shadow = { color = \"#000000\", opacity = 60, blur = pt(6), \
         distance = pt(40), angle = 90 }",
    ));
    let heights = [243.0, 242.0, 241.0, 240.0, 239.0, 238.0, 237.0];
    for (native, office) in shares(&source, 200.0, &heights).into_iter().zip(office) {
        assert!((native / 0.6 - office).abs() < 0.03, "{native} {office}");
    }
}

#[test]
fn a_shadow_follows_every_contour_the_border_and_the_opacity() {
    let shadow = "shadow = { color = \"#000000\", opacity = 100, blur = pt(0), distance = pt(120), angle = 90 }";
    let share = |arguments: &str, x: f64, height: f64| {
        shares(
            &slide(&shape(&format!("{arguments}, {shadow}"))),
            x,
            &[height],
        )[0]
        .round()
    };
    let parted = "fill = \"#003a70\", outline = \"M 0 0 H 0.4 V 1 H 0 Z M 0.6 0 H 1 V 1 H 0.6 Z\"";
    assert_eq!(
        [120.0, 200.0, 280.0].map(|x| share(parted, x, 270.0)),
        [1.0, 0.0, 1.0]
    );
    let open = format!("fill = \"#003a70\", outline = \"{HOLE}\"");
    assert_eq!([110.0, 200.0].map(|x| share(&open, x, 270.0)), [1.0, 0.0]);
    // A shape without a fill casts the shadow of its border alone.
    let border = "border = { width = pt(10), color = \"#003a70\" }";
    assert_eq!([98.0, 200.0].map(|x| share(border, x, 270.0)), [1.0, 0.0]);
    let filled = format!("fill = \"#003a70\", {border}");
    assert_eq!([98.0, 200.0].map(|x| share(&filled, x, 270.0)), [1.0, 1.0]);
    // A shadow fades with the fill of its shape.
    let faint = "fill = \"#003a70\", opacity = 40";
    let shares = shares(
        &slide(&shape(&format!("{faint}, {shadow}"))),
        200.0,
        &[270.0],
    );
    assert!((shares[0] - 0.4).abs() < 0.01, "{shares:?}");
}

#[test]
fn a_dash_runs_on_along_a_curve_and_round_a_corner() {
    // An ellipse of 200 by 100 points has a length of 484 points, which holds
    // seventeen dashes of sixteen points and as many gaps of twelve.
    let gaps = |arguments: &str| {
        let source = slide(&shape(arguments));
        let points = (0..720).map(|step| f64::from(step).to_radians() / 2.0);
        let painted: Vec<bool> = points
            .map(|angle| {
                let (x, y) = (200.0 + 100.0 * angle.cos(), 150.0 + 50.0 * angle.sin());
                (x, y)
            })
            .map(|(x, y)| painted(&source, [x as usize, y as usize]) != [0xff; 3])
            .collect();
        painted
            .windows(2)
            .filter(|pair| pair[0] && !pair[1])
            .count()
    };
    let border = "border = { color = \"#000000\", width = pt(4), style = \"dashed\" }";
    let count = gaps(&format!("kind = \"ellipse\", {border}"));
    assert!((15..=19).contains(&count), "{count}");
}

#[test]
fn a_line_meets_the_middle_of_a_straight_edge() {
    let slanted = shape("name = \"slanted\", outline = \"M 0.2 0 L 1 0 L 0.8 1 L 0 1 Z\"");
    let line = |site: &str| {
        let source = slide(&format!(
            "{slanted}\n#line(from = {{ shape = \"slanted\", {site} }}, to = {{ x = pt(500), y = pt(150) }})"
        ));
        let plan = planned(&source).output;
        plan.pages[0]
            .operations
            .iter()
            .find_map(|operation| match operation {
                PageOperation::Path(path) if path.points.len() == 2 => Some(path.points[0]),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(line("side = \"right\""), [280.0, 150.0]);
    assert_eq!(line("side = \"top\""), [220.0, 100.0]);
    // The corners come first, in the order of the outline.
    assert_eq!(line("site = 1"), [300.0, 100.0]);
}

#[test]
fn a_shape_has_a_kind_or_an_outline() {
    let both = shape("kind = \"ellipse\", outline = \"M 0 0 L 1 1\"");
    assert_eq!(refusal(&both), "shape takes a kind or an outline, not both");
    let wrong = shape("outline = \"M 0 0 l 1 1\"");
    assert_eq!(
        refusal(&wrong),
        "shape.outline: l is not a command; the commands are M, L, H, V, C, Q and Z"
    );
    // A stated one replaces a default of the scope.
    for (default, stated, held) in [
        ("kind = \"ellipse\"", "outline = \"M 0 0 L 1 1\"", "outline"),
        ("outline = \"M 0 0 L 1 1\"", "kind = \"ellipse\"", "kind"),
    ] {
        let source = format!("#set shape({default})\n{}", shape(stated));
        let model = format!("{:?}", mote::compile(&source).unwrap().content);
        for name in ["kind", "outline"] {
            assert_eq!(
                model.contains(&format!("{name:?}: ")),
                name == held,
                "{model}"
            );
        }
    }
}
