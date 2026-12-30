//! Bubble and stock charts, divided pies, filled radar charts, curves, and charts of several
//! forms, in the editable chart and in native output.
use mote::{
    layout::{PageOperation, PaintedPath, Rule},
    render,
    source::FileAssetResolver,
};
use std::io::{Cursor, Read};

struct Drawn {
    paths: Vec<PaintedPath>,
    rules: Vec<Rule>,
    texts: Vec<String>,
    warnings: Vec<String>,
}

fn chart(arguments: &str) -> mote::model::Document {
    let source = format!("#chart({arguments}, width = pt(400), height = pt(220))");
    mote::compile(&source).unwrap()
}

fn drawn(arguments: &str) -> Drawn {
    let resolver = FileAssetResolver::new(".").unwrap();
    let rendered = render::plan(&chart(arguments), &resolver, None).unwrap();
    let page = &rendered.output.pages[0];
    let (mut paths, mut rules) = (Vec::new(), Vec::new());
    for operation in &page.operations {
        match operation {
            PageOperation::Path(path) => paths.push(path.clone()),
            PageOperation::Rule(rule) => rules.push(rule.clone()),
            _ => {}
        }
    }
    let text = |line: &mote::layout::PlacedTextLine| {
        let parts = line.line.fragments.iter();
        parts.map(|part| part.text.as_str()).collect()
    };
    Drawn {
        paths,
        rules,
        texts: page.lines.iter().map(text).collect(),
        warnings: rendered.warnings,
    }
}

fn markup(arguments: &str) -> String {
    let package = mote::docx::emit(&chart(arguments)).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(package)).unwrap();
    let mut markup = String::new();
    let mut part = archive.by_name("word/charts/chart1.xml").unwrap();
    part.read_to_string(&mut markup).unwrap();
    markup
}

/// The middle and the width of a painted path.
fn extent(path: &PaintedPath) -> ([f64; 2], f64) {
    let along = |axis: usize| path.points.iter().map(move |point| point[axis]);
    let least = |axis| along(axis).fold(f64::INFINITY, f64::min);
    let most = |axis| along(axis).fold(f64::NEG_INFINITY, f64::max);
    let middle = [0, 1].map(|axis| (least(axis) + most(axis)) / 2.0);
    (middle, most(0) - least(0))
}

#[test]
fn the_area_of_a_bubble_tells_its_size() {
    let bubbles = "kind = \"bubble\", data = { series = { { x = { 1, 2, 3 }, values = { 1, 2, 3 }, sizes = { 4, 1, 0 } } } }";
    let drawn = drawn(bubbles);
    let [large, small] = &drawn.paths[..] else {
        panic!("{:?}", drawn.paths)
    };
    let ratio = extent(large).1 / extent(small).1;
    assert!((ratio - 2.0).abs() < 0.01, "{ratio}");
    assert_eq!(drawn.warnings, Vec::<String>::new());
    let markup = markup(bubbles);
    assert!(markup.contains("<c:bubbleSize><c:numRef><c:f>Sheet1!$C$2:$C$4</c:f>"));
    assert!(markup.contains("<c:bubbleScale val=\"100\"/>"));
}

const PRICES: &str = "{ name = \"High\", values = { 9, 8 } }, { name = \"Low\", values = { 4, 3 } }, { name = \"Close\", values = { 8, 4 } }";

#[test]
fn a_stock_chart_joins_the_prices_of_each_day() {
    let closing = format!(
        "kind = \"stock\", legend = false, data = {{ categories = {{ \"Mon\", \"Tue\" }}, series = {{ {PRICES} }} }}"
    );
    let upright = |drawn: &Drawn| {
        let rules = drawn.rules.iter();
        rules.filter(|rule| rule.start[0] == rule.end[0]).count()
    };
    let without_bars = drawn(&closing);
    assert_eq!((upright(&without_bars), without_bars.paths.len()), (2, 2));
    let opening = closing.replace(
        "series = { ",
        "series = { { name = \"Open\", values = { 5, 7 } }, ",
    );
    let with_bars = drawn(&opening);
    let fills: Vec<_> = with_bars
        .paths
        .iter()
        .map(|path| path.fill.as_ref().unwrap().color.clone())
        .collect();
    // The price of the first day rose, and that of the second fell.
    assert_eq!(fills, ["FFFFFF", "595959"]);
    let markup = markup(&opening);
    assert!(markup.contains("<c:hiLowLines>") && markup.contains("<c:upDownBars>"));
    let error = mote::docx::emit(&chart("kind = \"stock\", data = { values = { 1, 2 } }"));
    let error = error.unwrap_err().to_string();
    assert!(
        error.contains("a stock chart has the series high, low and close"),
        "{error}"
    );
}

#[test]
fn a_divided_pie_sets_its_last_parts_beside_it() {
    let pie = |kind: &str, more: &str| {
        format!(
            "kind = \"{kind}\", legend = false, data_labels = {{ category = true }}, data = {{ categories = {{ \"A\", \"B\", \"C\", \"D\" }}, values = {{ 40, 30, 20, 10 }} }}{more}"
        )
    };
    let third = drawn(&pie("pie_of_pie", ""));
    // Two parts and that for the others form the first pie, and two the second one.
    assert_eq!(third.paths.len(), 5);
    let (first, second) = (extent(&third.paths[2]).0, extent(&third.paths[3]).0);
    assert!(second[0] > first[0]);
    assert!(third.texts.contains(&"Other".into()), "{:?}", third.texts);
    assert_eq!(third.warnings, Vec::<String>::new());
    let stated = drawn(&pie("bar_of_pie", ", split = 1"));
    assert_eq!(stated.paths.len(), 4);
    let markup = markup(&pie("bar_of_pie", ", split = 1"));
    assert!(markup.contains("<c:ofPieType val=\"bar\"/>"));
    assert!(markup.contains("<c:splitType val=\"pos\"/><c:splitPos val=\"1\"/>"));
    let error = mote::compile(&format!("#chart({})", pie("pie_of_pie", ", split = 0")));
    assert_eq!(
        error.unwrap_err().message,
        "split must be a positive integer"
    );
}

const LINES: &str = "data = { categories = { \"A\", \"B\", \"C\", \"D\" }, series = { { name = \"One\", values = { 1, 5, 5, 1 } }, { name = \"Two\", values = { 2, 3, 2, 3 }, smooth = false, markers = true } } }";

#[test]
fn a_line_may_be_a_curve_and_have_no_marks() {
    let drawn = drawn(&format!(
        "kind = \"line\", legend = false, smooth = true, markers = false, {LINES}"
    ));
    let is_line = |path: &&PaintedPath| path.fill.is_none();
    let lines: Vec<_> = drawn.paths.iter().filter(is_line).collect();
    // What a series states goes before what the chart does.
    assert!(lines[0].points.len() > 40 && lines[1].points.len() == 4);
    assert_eq!(drawn.paths.len(), 2 + 4);
    let highest = |path: &PaintedPath| {
        path.points
            .iter()
            .map(|point| point[1])
            .fold(f64::INFINITY, f64::min)
    };
    let second = lines[0]
        .points
        .iter()
        .find(|point| (point[1] - highest(lines[0])).abs() < 1e-9);
    assert!(second.is_some());
    let markup = markup(&format!(
        "kind = \"line\", smooth = true, markers = false, {LINES}"
    ));
    let mut series = markup.split("<c:ser>").skip(1);
    let first = series.next().unwrap();
    assert!(first.contains("<c:symbol val=\"none\"/>") && first.contains("<c:smooth val=\"1\"/>"));
    let second = series.next().unwrap();
    assert!(
        second.contains("<c:symbol val=\"circle\"/>") && second.contains("<c:smooth val=\"0\"/>")
    );
}

#[test]
fn a_filled_radar_chart_has_areas_without_marks() {
    let radar = "kind = \"filled_radar\", gridlines = false, legend = false, data = { categories = { \"A\", \"B\", \"C\" }, values = { 1, 2, 3 } }";
    let drawn = drawn(radar);
    assert_eq!(drawn.paths.len(), 1);
    assert!(drawn.paths[0].fill.is_some() && drawn.paths[0].closed);
    assert!(markup(radar).contains("<c:radarStyle val=\"filled\"/>"));
}

#[test]
fn areas_columns_and_lines_stand_in_one_chart_in_that_order() {
    let mixed = "kind = \"column\", data = { categories = { \"A\", \"B\" }, series = { { name = \"Bars\", values = { 1, 2 } }, { name = \"Line\", kind = \"line\", values = { 2, 1 } }, { name = \"Hills\", kind = \"area\", values = { 3, 2 } } } }";
    let drawn = drawn(mixed);
    assert_eq!(drawn.warnings, Vec::<String>::new());
    let place = |name: &str| drawn.texts.iter().position(|text| text == name).unwrap();
    assert!(place("Hills") < place("Bars") && place("Bars") < place("Line"));
    let markup = markup(mixed);
    let place = |tag: &str| markup.find(tag).unwrap();
    assert!(place("<c:areaChart>") < place("<c:barChart>"));
    assert!(place("<c:barChart>") < place("<c:lineChart>"));
}

#[test]
fn the_legend_of_a_mixed_chart_has_the_key_of_each_form() {
    let keys = |kind: &str| {
        let series = "{ name = \"One\", values = { 1, 2 } }, { name = \"Two\", kind = \"area\", values = { 2, 1 } }";
        let drawn = drawn(&format!(
            "kind = \"{kind}\", gridlines = false, axis = {{ category = {{ visible = false }}, value = {{ visible = false }} }}, data = {{ categories = {{ \"A\", \"B\" }}, series = {{ {series} }} }}"
        ));
        drawn.rules.len()
    };
    // The key of the line is the only rule, as that of the area is a square.
    assert_eq!(keys("line"), 1);
}

#[test]
fn the_sector_of_the_others_is_paler_where_the_palette_begins_anew() {
    let pie = |count: usize| {
        let values = vec!["1"; count].join(", ");
        format!(
            "kind = \"pie_of_pie\", split = 1, legend = false, data = {{ values = {{ {values} }} }}"
        )
    };
    let others = |count: usize| {
        let drawn = drawn(&pie(count));
        drawn.paths[count - 1].fill.as_ref().unwrap().color.clone()
    };
    assert_eq!(others(5), "0891B2");
    assert_eq!(others(6), "92B1F5");
    assert!(markup(&pie(6)).contains("92B1F5"));
}
