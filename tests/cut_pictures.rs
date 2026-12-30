//! A picture that states an outline or a kind of shape is cut to it in the
//! editable packages and in both native painters.
use mote::{layout::PageOperation, render, source::FileAssetResolver};
use std::{
    io::{Cursor, Read},
    path::Path,
};

const LOGO: &str = "tests/cases/assets/mote-logo.png";
const PART: &str = "outline = \"M 0.2 0.1 L 0.7 0.1 L 0.6 0.8 L 0.2 0.8 Z\"";

fn resolver() -> FileAssetResolver {
    FileAssetResolver::new(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn document(arguments: &str) -> String {
    format!(
        "#image(\"{LOGO}\", position = {{ x = pt(100), y = pt(100) }}, width = pt(200), \
         height = pt(100), {arguments})"
    )
}

fn slide(arguments: &str) -> String {
    format!(
        "#document(body = false, page = {{ size = \"16:9\" }})\n#section[\n#box(position = {{ \
         x = pt(100), y = pt(100), width = pt(200), height = pt(100) }}, fit = \"stretch\")\
         [#image(\"{LOGO}\", {arguments})]\n]\n"
    )
}

/// The part of each package that holds the picture.
fn packages(arguments: &str) -> [String; 2] {
    let part = |package: Vec<u8>, name: &str| {
        let mut archive = zip::ZipArchive::new(Cursor::new(package)).unwrap();
        let mut xml = String::new();
        let mut file = archive.by_name(name).unwrap();
        file.read_to_string(&mut xml).unwrap();
        xml
    };
    let word = mote::compile(&document(arguments)).unwrap();
    let powerpoint = mote::compile(&slide(arguments)).unwrap();
    [
        part(
            mote::docx::emit_with_assets(&word, &resolver(), None)
                .unwrap()
                .bytes,
            "word/document.xml",
        ),
        part(
            mote::pptx::emit_with_assets(&powerpoint, &resolver(), None)
                .unwrap()
                .bytes,
            "ppt/slides/slide1.xml",
        ),
    ]
}

fn operations(source: &str) -> Vec<PageOperation> {
    let plan = render::plan(&mote::compile(source).unwrap(), &resolver(), None).unwrap();
    assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
    let pages = plan.output.pages.into_iter();
    pages.flat_map(|page| page.operations).collect()
}

fn contours(source: &str) -> Vec<Vec<[f64; 2]>> {
    operations(source)
        .into_iter()
        .find_map(|operation| match operation {
            PageOperation::Image(image) => Some(image.contours),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_package_states_the_part_of_the_source_that_belongs_to_the_box_about_the_outline() {
    for xml in packages(PART) {
        let source = r#"<a:srcRect l="20000" t="10000" r="30000" b="20000"/>"#;
        assert!(xml.contains(source), "{xml}");
        assert!(xml.contains("<a:custGeom>"), "{xml}");
    }
    // The part is a share of what a crop leaves.
    for xml in packages(&format!("{PART}, crop = {{ left = 50 }}")) {
        let source = r#"<a:srcRect l="60000" t="10000" r="15000" b="20000"/>"#;
        assert!(xml.contains(source), "{xml}");
    }
    for xml in packages("kind = \"ellipse\"") {
        assert!(xml.contains(r#"<a:prstGeom prst="ellipse">"#), "{xml}");
        assert!(!xml.contains("<a:srcRect"), "{xml}");
    }
    for xml in packages("kind = \"round_rect\", corner_radius = pt(10)") {
        let geometry =
            r#"<a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val 10000"/>"#;
        assert!(xml.contains(geometry), "{xml}");
    }
    for xml in packages("kind = \"rectangle\"") {
        assert!(xml.contains(r#"<a:prstGeom prst="rect">"#), "{xml}");
    }
}

#[test]
fn an_outline_is_that_of_the_frame_and_is_flipped_with_the_picture() {
    let upright = [
        [140.0, 110.0],
        [240.0, 110.0],
        [220.0, 180.0],
        [140.0, 180.0],
    ];
    let flipped = [
        [260.0, 110.0],
        [160.0, 110.0],
        [180.0, 180.0],
        [260.0, 180.0],
    ];
    for write in [document, slide] {
        for (arguments, expected) in [
            (PART.to_owned(), upright),
            (format!("{PART}, flip_horizontal = true"), flipped),
            // The content moves within the outline, which stays.
            (format!("{PART}, content = {{ scale = 150 }}"), upright),
        ] {
            let contours = contours(&write(&arguments));
            assert_eq!(contours.len(), 1);
            for (point, expected) in contours[0].iter().zip(expected) {
                let distance = (point[0] - expected[0]).hypot(point[1] - expected[1]);
                assert!(distance < 0.001, "{point:?} {expected:?}");
            }
        }
        assert!(contours(&write("kind = \"rectangle\"")).is_empty());
    }
}

#[test]
fn the_corners_of_a_picture_have_the_stated_radius() {
    for write in [document, slide] {
        let contours = contours(&write("kind = \"round_rect\", corner_radius = pt(10)"));
        let near = |expected: [f64; 2]| {
            let mut points = contours[0].iter();
            points.any(|point| (point[0] - expected[0]).hypot(point[1] - expected[1]) < 0.001)
        };
        assert!(near([110.0, 100.0]) && near([100.0, 110.0]), "{contours:?}");
        let idle = write("kind = \"ellipse\", corner_radius = pt(10)");
        let plan = render::plan(&mote::compile(&idle).unwrap(), &resolver(), None).unwrap();
        assert_eq!(plan.warnings.len(), 1, "{:?}", plan.warnings);
        let expected = "corner_radius has an effect only on a round_rect image";
        assert!(plan.warnings[0].ends_with(expected), "{:?}", plan.warnings);
    }
}

#[test]
fn a_border_follows_the_outline_and_lies_beyond_it() {
    let arguments =
        "outline = \"M 0 0 L 1 0 L 1 1 L 0 1 Z\", border = { width = pt(4), color = \"#003a70\" }";
    for write in [document, slide] {
        let border = operations(&write(arguments))
            .into_iter()
            .find_map(|operation| match operation {
                PageOperation::Path(path) => Some(path),
                _ => None,
            })
            .unwrap();
        assert!(border.closed);
        let corners = [[98.0, 98.0], [302.0, 98.0], [302.0, 202.0], [98.0, 202.0]];
        for (point, corner) in border.points.iter().zip(corners) {
            assert!((point[0] - corner[0]).hypot(point[1] - corner[1]) < 0.001);
        }
    }
}

#[test]
fn both_painters_leave_out_what_lies_beyond_the_outline() {
    let plan = render::plan(&mote::compile(&document(PART)).unwrap(), &resolver(), None)
        .unwrap()
        .output;
    let options = render::PngOptions {
        dots_per_inch: 72,
        ..Default::default()
    };
    let page = render::paint_png(&plan, &options).unwrap().output.remove(0);
    let mut reader = png::Decoder::new(Cursor::new(page.bytes))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let information = reader.next_frame(&mut pixels).unwrap();
    let samples = information.color_type.samples();
    let mut painted = 0;
    for y in 0..information.height as usize {
        for x in 0..information.width as usize {
            let start = (y * information.width as usize + x) * samples;
            if pixels[start..start + 3] != [255; 3] {
                painted += 1;
                assert!(
                    (140..240).contains(&x) && (110..180).contains(&y),
                    "{x} {y}"
                );
            }
        }
    }
    assert!(painted > 0);
}

#[test]
fn a_picture_has_one_form_and_does_not_turn_its_content_within_it() {
    let refusal = |arguments: &str| mote::compile(&document(arguments)).unwrap_err().message;
    assert_eq!(
        refusal(&format!("{PART}, kind = \"ellipse\"")),
        "image takes a kind or an outline, not both"
    );
    assert_eq!(
        refusal("kind = \"ellipse\", content = { rotation = 10 }"),
        "image with a kind or an outline cannot turn its content"
    );
    assert!(refusal("outline = \"L 1 1\"").starts_with("image.outline: a contour begins"));
    assert!(mote::compile(&document("kind = \"circle\"")).is_err());
}
