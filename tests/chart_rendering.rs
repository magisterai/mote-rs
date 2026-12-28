#[allow(dead_code)]
#[path = "support/native_capture.rs"]
mod capture;
#[path = "support/chart_capture.rs"]
mod charts;
use mote::{render, source::FileAssetResolver};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

#[test]
fn native_bar_charts_preserve_geometry_paint_order_and_independent_pngs() {
    compare_captures(
        "chart-native-bars",
        &["kinds", "appearance", "labels", "flow"],
    );
}

#[test]
fn native_line_and_area_charts_preserve_paths_markers_and_labels() {
    compare_captures("chart-native-curves", &["kinds", "legends", "data"]);
}

#[test]
fn native_pie_and_doughnut_charts_preserve_sectors_labels_and_backgrounds() {
    compare_captures(
        "chart-native-pie",
        &["defaults", "legends", "labels", "data"],
    );
}

#[test]
fn default_chart_sectors_preserve_sampling_at_five_degree_boundaries() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/charts");
    let folder = root.join("captured/defaults");
    let source = fs::read_to_string(root.join("defaults.mote")).unwrap();
    let manifest: Value =
        serde_json::from_slice(&fs::read(folder.join("capture.json")).unwrap()).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(source.as_bytes())),
        manifest["source_sha256"]
    );
    let expected = fs::read(folder.join("radial-geometry.json")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&expected)),
        manifest["radial_geometry_sha256"]
    );
    let document = mote::compile(&source).unwrap();
    let resolver = FileAssetResolver::new(&root).unwrap();
    let plan = render::plan(&document, &resolver, None).unwrap().output;
    let sectors: Vec<_> = plan.pages[0]
        .operations
        .iter()
        .filter_map(|operation| match operation {
            mote::layout::PageOperation::Path(path) if path.fill.is_some() => Some(&path.points),
            _ => None,
        })
        .collect();
    let sectors = serde_json::to_value(sectors).unwrap();
    let expected = serde_json::from_slice(&expected).unwrap();
    if capture::refreshing() {
        if capture::mismatch(&sectors, &expected, "default radial sectors").is_some() {
            capture::replace_json_recorded(
                &folder,
                "capture.json",
                "radial-geometry.json",
                &sectors,
            );
        }
    } else {
        capture::compare(&sectors, &expected, "default radial sectors");
    }
}

fn compare_captures(collection: &str, cases: &[&str]) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(collection);
    let resolver = FileAssetResolver::new(&root).unwrap();
    for &case in cases {
        let source = fs::read_to_string(root.join(format!("{case}.mote"))).unwrap();
        let folder = root.join("captured").join(case);
        let manifest: Value =
            serde_json::from_slice(&fs::read(folder.join("capture.json")).unwrap()).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(source.as_bytes())),
            manifest["source_sha256"]
        );
        let document = mote::compile(&source).unwrap();
        let original = document.clone();
        let plan = render::plan(&document, &resolver, None).unwrap();
        assert_eq!(document, original);
        // The bar label case joins a category, a series name and a value in
        // each data label, which its narrow label frames reduce.
        let reduced_labels = collection == "chart-native-bars" && case == "labels";
        assert!(
            plan.warnings.iter().all(|warning| reduced_labels
                && warning.starts_with("the data labels of a chart on page ")),
            "{case}: {:?}",
            plan.warnings
        );
        assert_eq!(
            plan.warnings.is_empty(),
            !reduced_labels,
            "{case}: {:?}",
            plan.warnings
        );
        let geometry = fs::read(folder.join("geometry.json")).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(&geometry)),
            manifest["geometry_sha256"]
        );
        let projection = charts::projection(&plan.output);
        let expected: Value = serde_json::from_slice(&geometry).unwrap();
        if capture::refreshing() {
            if capture::mismatch(&projection, &expected, case).is_some() {
                capture::replace_json_recorded(
                    &folder,
                    "capture.json",
                    "geometry.json",
                    &projection,
                );
            }
        } else {
            capture::compare(&projection, &expected, case);
        }
        let pages = render::paint_png(&plan.output, &Default::default())
            .unwrap()
            .output;
        assert_eq!(
            pages.len(),
            manifest["native_png_files"].as_object().unwrap().len()
        );
        for page in pages {
            let name = format!("reference-{}.png", page.number);
            let expected = fs::read(folder.join(&name)).unwrap();
            assert_eq!(
                format!("{:x}", Sha256::digest(&expected)),
                manifest["native_png_files"][&name]
            );
            let (width, height, expected) = capture::pixels(&expected);
            let (actual_width, actual_height, actual) = capture::pixels(&page.bytes);
            assert_eq!((width, height), (actual_width, actual_height));
            let mut maximum = 0u8;
            let mut sum = 0u64;
            let mut count = 0u64;
            let mut edges = 0usize;
            for (actual, expected) in actual
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected.as_chunks::<4>().0)
            {
                if actual[..3] == [255; 3] && expected[..3] == [255; 3] {
                    continue;
                }
                let differences: Vec<_> = (0..3)
                    .map(|channel| actual[channel].abs_diff(expected[channel]))
                    .collect();
                edges += usize::from(differences.iter().any(|difference| *difference > 64));
                for difference in differences {
                    maximum = maximum.max(difference);
                    sum += u64::from(difference);
                    count += 1;
                }
            }
            let mean = sum as f64 / count.max(1) as f64;
            let (maximum_limit, mean_limit, edge_limit) = match (collection, case) {
                ("chart-native-bars", "appearance") => (88, 0.5, 4),
                ("chart-native-curves", "data") => (92, 2.5, 1),
                ("chart-native-curves", "legends") => (88, 0.6, 4),
                ("chart-native-pie", "data") if page.number == 1 => (48, 8.5, 0),
                ("chart-native-pie", "data") => (92, 0.3, 1),
                ("chart-native-pie", "legends") => (56, 0.2, 0),
                // More multiline text is visible outside the sectors. Retain
                // the peak-error bound while accounting for the larger share
                // of glyph edges in this page's nonwhite pixels.
                ("chart-native-pie", "labels") if page.number == 2 => (48, 1.2, 0),
                ("chart-native-pie", _) => (48, 1.0, 0),
                _ => (64, 2.0, 0),
            };
            let within = maximum <= maximum_limit && mean <= mean_limit && edges <= edge_limit;
            if capture::refreshing() {
                if !within {
                    capture::replace_recorded(&folder, "capture.json", &name, &page.bytes);
                }
                continue;
            }
            assert!(
                within,
                "{case}/{name}: maximum {maximum}, mean {mean}, edges {edges}"
            );
        }
    }
}

#[test]
fn native_chart_support_boundaries_and_numeric_failures_are_explicit() {
    let resolver = FileAssetResolver::new(".").unwrap();
    for source in [
        "#chart(data={values={'Inf'}})",
        "#chart(kind='pie',data={values={'1e308','1e308'}})",
        "#chart(kind='stacked_column',data={series={{values={'1e308'}},{values={'1e308'}}}})",
    ] {
        let document = mote::compile(source).unwrap();
        assert!(
            render::plan(&document, &resolver, None).is_err(),
            "{source}"
        );
    }
}

#[test]
fn chart_attributes_without_a_native_effect_are_reported() {
    let resolver = FileAssetResolver::new(".").unwrap();
    let document =
        mote::compile("#chart(data={values={1}},axis={value={major_unit=10}},style='Retained')")
            .unwrap();
    let plan = render::plan(&document, &resolver, None).unwrap();
    assert!(
        plan.warnings
            .iter()
            .any(|warning| warning.contains("axis.value.major_unit"))
    );
    assert!(
        plan.warnings
            .iter()
            .any(|warning| warning.contains("style"))
    );
}

#[test]
fn a_chart_in_a_cell_is_drawn_and_gives_the_row_its_height() {
    let document = mote::compile(
        "#table[#row[#cell[#chart(width=inch(2),height=inch(1.5),data={values={1}})]]]\n\nBelow.",
    )
    .unwrap();
    let resolver = FileAssetResolver::new(".").unwrap();
    let plan = render::plan(&document, &resolver, None).unwrap();
    assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
    let page = &plan.output.pages[0];
    let bars = page
        .operations
        .iter()
        .filter(|operation| matches!(operation, mote::layout::PageOperation::Rectangle(_)));
    assert!(bars.count() > 0);
    let below = page
        .lines
        .iter()
        .find(|line| line.line.fragments[0].text.starts_with("Below"));
    assert!(below.unwrap().top > 72.0 + 108.0);
}

#[test]
fn zero_size_charts_end_fill_continuity_without_consuming_flow_space() {
    let resolver = FileAssetResolver::new(".").unwrap();
    let first = "#paragraph(fill='#eee')[First]";
    let second = "#paragraph(fill='#eee')[Second]";
    let without_chart = mote::compile(&format!("{first}\n{second}")).unwrap();
    let with_chart = mote::compile(&format!(
        "{first}\n#chart(width=0,data={{values={{1}}}})\n{second}"
    ))
    .unwrap();
    let plain = render::plan(&without_chart, &resolver, None)
        .unwrap()
        .output;
    let divided = render::plan(&with_chart, &resolver, None).unwrap().output;
    assert_eq!(plain.pages[0].lines, divided.pages[0].lines);
    let rectangles = |plan: &mote::layout::DocumentTextPlan| {
        plan.pages[0]
            .operations
            .iter()
            .filter(|operation| matches!(operation, mote::layout::PageOperation::Rectangle(_)))
            .count()
    };
    assert_eq!(rectangles(&plain), 3);
    assert_eq!(rectangles(&divided), 2);
}

#[test]
fn single_category_line_and_area_charts_render_without_degenerate_paths() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/chart-native-curves/unsupported");
    let resolver = FileAssetResolver::new(&root).unwrap();
    for case in ["single-line", "single-area"] {
        let source = fs::read_to_string(root.join(format!("{case}.mote"))).unwrap();
        let document = mote::compile(&source).unwrap();
        let plan = render::plan(&document, &resolver, None).unwrap().output;
        for operation in &plan.pages[0].operations {
            if let mote::layout::PageOperation::Path(path) = operation {
                assert!(path.points.len() >= if path.closed { 3 } else { 2 });
            }
        }
        assert!(!render::paint_pdf(&plan).unwrap().is_empty());
        assert_eq!(
            render::paint_png(&plan, &Default::default())
                .unwrap()
                .output
                .len(),
            1
        );
        assert!(mote::docx::emit(&document).is_ok());
    }
}

#[test]
fn native_curve_chart_warnings_describe_retained_properties() {
    let resolver = FileAssetResolver::new(".").unwrap();
    for (kind, labels, expected) in [
        ("line", "{position='bottom'}", "automatic placement around"),
        ("area", "true", "omitted from native area"),
        ("stacked_area", "true", "omitted from native area"),
        ("percent_stacked_area", "true", "omitted from native area"),
    ] {
        let source = format!(
            "#chart(kind='{kind}',data={{values={{1,2,3}}}},data_labels={labels},gap_width=100,overlap=20)"
        );
        let document = mote::compile(&source).unwrap();
        let plan = render::plan(&document, &resolver, None).unwrap();
        for fragment in [expected, ".gap_width", ".overlap"] {
            assert!(
                plan.warnings
                    .iter()
                    .any(|warning| warning.contains(fragment)),
                "{kind}: {fragment}: {:?}",
                plan.warnings
            );
        }
    }
}

#[test]
fn native_radial_chart_warnings_describe_automatic_placement() {
    let resolver = FileAssetResolver::new(".").unwrap();
    for kind in ["pie", "doughnut"] {
        let source = format!(
            "#chart(kind='{kind}',data={{values={{1,2,3}}}},data_labels={{position='outside_end'}},axis={{value={{title='Unused'}}}},gridlines=true,gap_width=100,overlap=20)"
        );
        let plan = render::plan(&mote::compile(&source).unwrap(), &resolver, None).unwrap();
        for fragment in [
            "automatic radial placement",
            ".axis",
            ".gridlines",
            ".gap_width",
            ".overlap",
        ] {
            assert!(
                plan.warnings
                    .iter()
                    .any(|warning| warning.contains(fragment)),
                "{kind}: {fragment}: {:?}",
                plan.warnings
            );
        }
    }
}

#[test]
fn bar_labels_paint_after_all_series_marks() {
    let source = "#chart(data={categories={'Category'},series={{values={2}},{values={4}}}},legend=false,data_labels=true,colors={'#123456','#654321'})";
    let resolver = FileAssetResolver::new(".").unwrap();
    let document = mote::compile(source).unwrap();
    let planned = render::plan(&document, &resolver, None).unwrap();
    let page = &planned.output.pages[0];
    let last_bar = page.operations.iter().rposition(|operation| matches!(operation, mote::layout::PageOperation::Rectangle(rectangle) if matches!(rectangle.color.as_str(), "123456" | "654321"))).unwrap();
    let first_label = page
        .operations
        .iter()
        .position(|operation| {
            if let mote::layout::PageOperation::Text(index) = operation {
                let text: String = page.lines[*index]
                    .line
                    .fragments
                    .iter()
                    .map(|fragment| fragment.text.as_str())
                    .collect();
                text == "2" || text == "4"
            } else {
                false
            }
        })
        .unwrap();
    assert!(first_label > last_bar);
}

#[test]
fn percentage_charts_normalize_finite_values_with_overflowing_total_magnitude() {
    let source = "#chart(kind='percent_stacked_column',data={series={{values={'-1e308'}},{values={'1e308'}}}},legend=false,data_labels={percent=true})";
    let resolver = FileAssetResolver::new(".").unwrap();
    let document = mote::compile(source).unwrap();
    let planned = render::plan(&document, &resolver, None).unwrap();
    let labels: Vec<_> = planned.output.pages[0]
        .lines
        .iter()
        .map(|line| {
            line.line
                .fragments
                .iter()
                .map(|fragment| fragment.text.as_str())
                .collect::<String>()
        })
        .collect();
    assert!(labels.iter().any(|label| label == "-50%"));
    assert!(labels.iter().any(|label| label == "50%"));
    assert!(
        render::paint_pdf(&planned.output)
            .unwrap()
            .starts_with(b"%PDF-")
    );
    assert_eq!(
        render::paint_png(&planned.output, &Default::default())
            .unwrap()
            .output
            .len(),
        1
    );
}

#[test]
fn nearby_line_labels_separate_in_both_layouts_and_series_orders() {
    use mote::layout::PageOperation;
    let resolver = FileAssetResolver::new(".").unwrap();
    for presentation in [false, true] {
        for reversed in [false, true] {
            let series = [
                "{name='Web',values={12,18,16,24,30}}",
                "{name='Mobile',values={8,10,15,18,24}}",
            ];
            let ordered = if reversed {
                [series[1], series[0]]
            } else {
                series
            };
            let chart = format!(
                "#chart(kind='line',width=pt(340),height=pt(320),data={{categories={{'W1','W2','W3','W4','W5'}},series={{{},{}}}}},data_labels=true,legend='bottom')",
                ordered[0], ordered[1]
            );
            let source = if presentation {
                format!(
                    "#document(body=false,page={{width=pt(360),height=pt(340)}})\n#section[#box(position={{x=pt(10),y=pt(10),width=pt(340),height=pt(320)}})[{chart}]]"
                )
            } else {
                chart
            };
            let planned = render::plan(&mote::compile(&source).unwrap(), &resolver, None).unwrap();
            let page = &planned.output.pages[0];
            let markers: Vec<_> = page
                .operations
                .iter()
                .filter_map(|operation| {
                    let PageOperation::Path(path) = operation else {
                        return None;
                    };
                    if path.fill.is_none() || path.stroke.is_some() {
                        return None;
                    }
                    let minimum = path
                        .points
                        .iter()
                        .fold([f64::INFINITY; 2], |result, point| {
                            [result[0].min(point[0]), result[1].min(point[1])]
                        });
                    let maximum = path
                        .points
                        .iter()
                        .fold([f64::NEG_INFINITY; 2], |result, point| {
                            [result[0].max(point[0]), result[1].max(point[1])]
                        });
                    Some([
                        (minimum[0] + maximum[0]) / 2.0,
                        (minimum[1] + maximum[1]) / 2.0,
                    ])
                })
                .collect();
            // Ten data markers precede the two legend keys.
            let upper = markers[if reversed { 7 } else { 2 }];
            let lower = markers[if reversed { 2 } else { 7 }];
            let label = |text: &str| {
                page.lines
                    .iter()
                    .find(|line| {
                        line.line
                            .fragments
                            .iter()
                            .map(|fragment| fragment.text.as_str())
                            .collect::<String>()
                            == text
                            && line
                                .line
                                .fragments
                                .first()
                                .is_some_and(|fragment| (fragment.x - upper[0]).abs() < 20.0)
                    })
                    .unwrap()
            };
            let above = label("16");
            let below = label("15");
            assert!(above.top + above.line.height < upper[1] - 2.5);
            assert!(below.top > lower[1] + 2.5);
            assert!((above.line.fragments[0].x - below.line.fragments[0].x).abs() < 1e-9);
            assert!(
                render::paint_pdf(&planned.output)
                    .unwrap()
                    .starts_with(b"%PDF-")
            );
            assert_eq!(
                render::paint_png(&planned.output, &Default::default())
                    .unwrap()
                    .output
                    .len(),
                1
            );
        }
    }
}
