use mote::{
    layout::DocumentTextPlan,
    render::{self, PngOptions},
    source::FileAssetResolver,
};
use std::{fs, io::Cursor, path::Path};

fn fixture(name: &str) -> DocumentTextPlan {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = root.join(format!("tests/fixtures/native-output/{name}.mote"));
    let document = mote::compile(&fs::read_to_string(&source).unwrap()).unwrap();
    let resolver = FileAssetResolver::new(root).unwrap();
    render::plan(&document, &resolver, Some(source.as_os_str()))
        .unwrap()
        .output
}
fn decode(bytes: &[u8]) -> (png::OutputInfo, Vec<u8>) {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    pixels.truncate(info.buffer_size());
    (info, pixels)
}
#[test]
fn core_and_declared_fonts_generate_deterministic_pdf_and_png_pages() {
    for name in ["core", "truetype", "cff", "blocks", "columns"] {
        let plan = fixture(name);
        let first = render::paint_pdf(&plan).unwrap();
        assert_eq!(first, render::paint_pdf(&plan).unwrap());
        assert!(first.starts_with(b"%PDF-1.7"));
        assert!(first.ends_with(b"%%EOF"));
        let pages = render::paint_png(&plan, &PngOptions::default())
            .unwrap()
            .output;
        assert_eq!(
            pages.len(),
            match name {
                "columns" => 3,
                "core" | "blocks" => 2,
                _ => 1,
            }
        );
        let repeated = render::paint_png(&plan, &PngOptions::default())
            .unwrap()
            .output;
        for (page, repeated) in pages.iter().zip(repeated) {
            assert_eq!(page.bytes, repeated.bytes);
            let (info, pixels) = decode(&page.bytes);
            assert_eq!(
                info.width,
                if matches!(name, "blocks" | "columns") {
                    420
                } else {
                    360
                }
            );
            assert_eq!(
                info.height,
                match name {
                    "core" => 300,
                    "blocks" => 510,
                    "columns" => 340,
                    _ => 240,
                }
            );
            assert_eq!(info.color_type, png::ColorType::Rgba);
            assert!(
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|pixel| pixel[3] == 255)
            );
            let foreground = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|pixel| pixel[..3] != [255, 255, 255])
                .count();
            assert!(foreground > 100, "{name} page is blank");
        }
    }
}
#[test]
fn resolution_scales_pixels_without_changing_pagination() {
    let plan = fixture("core");
    let output = render::paint_png(
        &plan,
        &PngOptions {
            dots_per_inch: 144,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(output.output.len(), 2);
    for page in output.output {
        assert_eq!((page.width, page.height), (720, 600));
        let reader = png::Decoder::new(Cursor::new(page.bytes))
            .read_info()
            .unwrap();
        let density = reader.info().pixel_dims.unwrap();
        assert_eq!(density.unit, png::Unit::Meter);
        assert_eq!(density.xppu, 5669);
    }
}
#[test]
fn invalid_geometry_and_excessive_raster_allocations_are_rejected() {
    let mut plan = fixture("core");
    for resolution in [0, 9601] {
        assert!(
            render::paint_png(
                &plan,
                &PngOptions {
                    dots_per_inch: resolution,
                    ..Default::default()
                }
            )
            .is_err()
        );
    }
    assert!(
        render::paint_png(
            &plan,
            &PngOptions {
                maximum_page_pixels: 10,
                ..Default::default()
            }
        )
        .is_err()
    );
    plan.pages[0].lines[0].line.fragments[0].x = f64::NAN;
    assert!(render::paint_pdf(&plan).is_err());
    assert!(render::paint_png(&plan, &PngOptions::default()).is_err());
}
#[test]
fn font_substitution_and_missing_glyphs_are_reported_before_painting() {
    let document=mote::compile("#font(name=\"missing\",files={regular=\"missing.ttf\"})\n#paragraph[#span(font=\"missing\")[a\u{12000}\u{12000}]]").unwrap();
    let resolver = FileAssetResolver::from_current_directory().unwrap();
    let output = render::emit_pdf(&document, &resolver, None).unwrap();
    assert!(
        output
            .warnings
            .iter()
            .any(|warning| warning.contains("could not be read"))
    );
    assert_eq!(
        output
            .warnings
            .iter()
            .filter(|warning| warning.contains("U+12000"))
            .count(),
        1
    );
}

/// Writes a refreshed raster and its digest and length in `capture.json`.
fn refresh_expected(name: &str, bytes: &[u8]) {
    use sha2::{Digest, Sha256};
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/native-output");
    let previous = fs::read(folder.join(name)).unwrap();
    fs::write(folder.join(name), bytes).unwrap();
    let manifest = fs::read_to_string(folder.join("capture.json")).unwrap();
    let entry = manifest.find(&format!("\"{name}\"")).unwrap();
    let (before, after) = manifest.split_at(entry);
    let end = after.find('}').unwrap();
    let updated = after[..end]
        .replace(
            &format!("{:x}", Sha256::digest(&previous)),
            &format!("{:x}", Sha256::digest(bytes)),
        )
        .replace(
            &format!("\"bytes\": {}", previous.len()),
            &format!("\"bytes\": {}", bytes.len()),
        );
    fs::write(
        folder.join("capture.json"),
        format!("{before}{updated}{}", &after[end..]),
    )
    .unwrap();
}

#[test]
fn declared_font_rasters_match_frozen_coverage_with_explicit_edge_tolerance() {
    for name in ["truetype", "cff"] {
        let plan = fixture(name);
        let output = render::paint_png(&plan, &PngOptions::default()).unwrap();
        let expected = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "tests/fixtures/native-output/expected/{name}-1.png"
        )))
        .unwrap();
        let (expected_info, expected) = decode(&expected);
        let (actual_info, actual) = decode(&output.output[0].bytes);
        assert_eq!(
            (actual_info.width, actual_info.height),
            (expected_info.width, expected_info.height)
        );
        let mut total = 0_u64;
        let mut foreground_channels = 0_u64;
        let mut maximum = 0;
        for (expected, actual) in expected
            .as_chunks::<4>()
            .0
            .iter()
            .zip(actual.as_chunks::<4>().0.iter())
        {
            if expected[..3] != [255, 255, 255] || actual[..3] != [255, 255, 255] {
                for channel in 0..3 {
                    let difference = expected[channel].abs_diff(actual[channel]);
                    maximum = maximum.max(difference);
                    total += u64::from(difference);
                    foreground_channels += 1;
                }
            }
        }
        let mean = total as f64 / foreground_channels as f64;
        let within = maximum <= 48 && mean <= 8.0;
        if std::env::var_os("MOTE_REFRESH_CAPTURES").is_some() {
            if !within {
                refresh_expected(&format!("expected/{name}-1.png"), &output.output[0].bytes);
            }
            continue;
        }
        assert!(within, "{name}: maximum={maximum}, foreground mean={mean}");
    }
}

#[test]
fn fractional_paper_sizes_cover_the_complete_canvas_at_each_resolution() {
    let resolver = FileAssetResolver::from_current_directory().unwrap();
    for (paper, orientation, resolution, expected) in [
        ("a4", "portrait", 72, (596, 842)),
        ("a4", "landscape", 72, (842, 596)),
        ("a5", "portrait", 72, (420, 596)),
        ("a5", "landscape", 72, (596, 420)),
        ("a4", "portrait", 96, (794, 1123)),
        ("a5", "portrait", 96, (560, 794)),
    ] {
        let document = mote::compile(&format!(
            "#document(page={{size=\"{paper}\",orientation=\"{orientation}\"}})\nText"
        ))
        .unwrap();
        let output = render::emit_png(
            &document,
            &resolver,
            None,
            &PngOptions {
                dots_per_inch: resolution,
                ..Default::default()
            },
        )
        .unwrap();
        let page = &output.output[0];
        assert_eq!(
            (page.width, page.height),
            expected,
            "{paper} {orientation} at {resolution} DPI"
        );
    }
}

#[test]
fn pdf_fitted_font_sizes_preserve_their_font_format_precision() {
    use std::io::Read;
    for name in ["core", "truetype", "cff"] {
        let mut plan = fixture(name);
        for page in &mut plan.pages {
            for line in &mut page.lines {
                for fragment in &mut line.line.fragments {
                    fragment.style.measurement.size_points = 5.83587646484375;
                }
            }
        }
        let bytes = render::paint_pdf(&plan).unwrap();
        let mut text_streams = String::new();
        for (offset, marker) in bytes.windows(7).enumerate() {
            if marker == b"stream\n" {
                let mut decoded = String::new();
                if flate2::read::ZlibDecoder::new(&bytes[offset + 7..])
                    .read_to_string(&mut decoded)
                    .is_ok()
                    && decoded.contains(" Tf")
                {
                    text_streams.push_str(&decoded);
                }
            }
        }
        if name == "cff" {
            assert!(text_streams.contains(" 5.8358765 Tf"));
        } else {
            assert!(text_streams.contains(" 5.84 Tf"));
            assert!(!text_streams.contains(" 5.8358765 Tf"));
        }
        assert_eq!(
            plan.pages[0].lines[0].line.fragments[0]
                .style
                .measurement
                .size_points,
            5.83587646484375
        );
    }
}

#[test]
fn a_page_of_whole_pixels_has_no_column_or_row_more() {
    let document =
        mote::compile("#document(body = false, page = { size = \"16:9\" })\n\nText.").unwrap();
    let resolver = FileAssetResolver::new(".").unwrap();
    let plan = render::plan_with_fonts(&document, &resolver, None, None).unwrap();
    for (dots_per_inch, size) in [(96, (1280, 720)), (150, (2000, 1125)), (300, (4000, 2250))] {
        let options = PngOptions {
            dots_per_inch,
            ..Default::default()
        };
        let pages = render::paint_png(&plan.output, &options).unwrap().output;
        assert_eq!((pages[0].width, pages[0].height), size);
    }
}
