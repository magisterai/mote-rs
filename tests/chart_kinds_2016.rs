//! The kinds of chart that Office has had since 2016, in the extended chart part and in native
//! output.
use mote::{
    layout::{PageOperation, PaintedPath},
    render,
    source::FileAssetResolver,
};
use std::io::{Cursor, Read};

struct Drawn {
    bars: Vec<[f64; 4]>,
    colors: Vec<String>,
    paths: Vec<PaintedPath>,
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
    let mut drawn = Drawn {
        bars: Vec::new(),
        colors: Vec::new(),
        paths: Vec::new(),
        texts: Vec::new(),
        warnings: rendered.warnings,
    };
    for operation in &page.operations {
        match operation {
            PageOperation::Path(path) => drawn.paths.push(path.clone()),
            PageOperation::Rectangle(bar) => {
                drawn.bars.push([bar.x, bar.top, bar.width, bar.height]);
                drawn.colors.push(bar.color.clone());
            }
            _ => {}
        }
    }
    for line in &page.lines {
        let parts = line.line.fragments.iter().map(|part| part.text.as_str());
        drawn.texts.push(parts.collect());
    }
    drawn
}

/// The parts of the package with a kind of chart part in their names.
fn parts(package: Vec<u8>) -> Vec<(String, String)> {
    let mut archive = zip::ZipArchive::new(Cursor::new(package)).unwrap();
    let names = archive.file_names().map(|name| name.unwrap().into_owned());
    let names: Vec<String> = names.collect();
    let mut parts = Vec::new();
    for name in names.into_iter().filter(|name| !name.ends_with(".xlsx")) {
        let mut content = String::new();
        let mut part = archive.by_name(&name).unwrap();
        part.read_to_string(&mut content).unwrap();
        parts.push((name, content));
    }
    parts
}

fn part(parts: &[(String, String)], name: &str) -> String {
    let found = parts.iter().find(|part| part.0 == name);
    found.unwrap_or_else(|| panic!("no part {name}")).1.clone()
}

fn markup(arguments: &str) -> String {
    let package = mote::docx::emit(&chart(arguments)).unwrap();
    part(&parts(package), "word/charts/chartEx1.xml")
}

const CASH: &str = "kind = \"waterfall\", totals = { \"Start\", \"End\" }, data = { categories = { \"Start\", \"Sales\", \"Costs\", \"End\" }, values = { 100, 60, -45, 115 } }";

#[test]
fn a_waterfall_stacks_changes_and_sets_its_totals_upon_the_axis() {
    let drawn = drawn(CASH);
    assert_eq!(drawn.colors, ["D97706", "2563EB", "059669", "D97706"]);
    assert_eq!(drawn.warnings, Vec::<String>::new());
    let [start, sales, costs, end] = drawn.bars[..] else {
        panic!("{:?}", drawn.bars)
    };
    let foot = |bar: [f64; 4]| bar[1] + bar[3];
    let near = |first: f64, second: f64| (first - second).abs() < 1e-6;
    assert!(near(foot(sales), start[1]) && near(costs[1], sales[1]));
    assert!(near(foot(costs), end[1]) && near(foot(start), foot(end)));
    let markup = markup(CASH);
    assert!(markup.contains("<cx:subtotals><cx:idx val=\"0\"/><cx:idx val=\"3\"/></cx:subtotals>"));
    assert!(markup.contains("<cx:f>Sheet1!$A$2:$A$5</cx:f>"));
}

#[test]
fn the_legend_of_a_waterfall_names_its_three_forms() {
    let drawn = drawn(&format!("{CASH}, legend = \"right\""));
    for name in ["Increase", "Decrease", "Total"] {
        assert!(drawn.texts.contains(&name.into()), "{:?}", drawn.texts);
    }
}

#[test]
fn a_histogram_counts_its_values_in_ranges_that_hold_their_upper_ends() {
    let values = "data = { values = { 1, 2, 3, 4, 5, 6, 9 } }";
    let halves = drawn(&format!(
        "kind = \"histogram\", bins = 2, data_labels = true, {values}"
    ));
    assert!(
        halves.texts.contains(&"[1, 5]".into()),
        "{:?}",
        halves.texts
    );
    assert!(halves.texts.contains(&"(5, 9]".into()));
    assert!(halves.texts.contains(&"5".into()) && halves.texts.contains(&"2".into()));
    let stated = drawn(&format!("kind = \"histogram\", bin_width = 2, {values}"));
    assert!(
        stated.texts.contains(&"(7, 9]".into()),
        "{:?}",
        stated.texts
    );
    let markup = markup(&format!("kind = \"histogram\", bin_width = 2, {values}"));
    assert!(markup.contains("<cx:binning intervalClosed=\"r\"><cx:binSize val=\"2\"/>"));
    let error = mote::compile("#chart(kind = \"histogram\", bins = 0, data = { values = { 1 } })");
    assert_eq!(
        error.unwrap_err().message,
        "bins must be a positive integer"
    );
    let error =
        mote::compile("#chart(kind = \"histogram\", bin_width = -1, data = { values = { 1 } })");
    assert_eq!(
        error.unwrap_err().message,
        "bin_width must be a positive number"
    );
}

#[test]
fn a_pareto_chart_sorts_its_bars_and_adds_up_their_shares() {
    let faults = "kind = \"pareto\", data = { categories = { \"Late\", \"Broken\", \"Dirty\" }, values = { 3, 6, 1 } }";
    let drawn = drawn(faults);
    let heights: Vec<f64> = drawn.bars.iter().map(|bar| bar[3]).collect();
    assert!(heights[0] > heights[1] && heights[1] > heights[2]);
    let place = |name: &str| drawn.texts.iter().position(|text| text == name).unwrap();
    assert!(place("Broken") < place("Late") && place("Late") < place("Dirty"));
    let [line] = &drawn.paths[..] else {
        panic!("{:?}", drawn.paths)
    };
    let heights: Vec<f64> = line.points.iter().map(|point| point[1]).collect();
    // The shares are 60, 90 and 100 per cent.
    let ratio = (heights[0] - heights[1]) / (heights[1] - heights[2]);
    assert!((ratio - 3.0).abs() < 1e-6, "{ratio}");
    let markup = markup(faults);
    assert!(markup.contains("layoutId=\"paretoLine\" ownerIdx=\"0\""));
}

#[test]
fn a_box_shows_the_quartiles_and_what_lies_beyond_the_whiskers() {
    let boxes = "kind = \"box_whisker\", data = { series = { { name = \"One\", values = { 12, 15, 17, 18, 20, 22, 24, 29, 61 } }, { name = \"Two\", values = { 8, 9, 14, 15 } } } }";
    let drawn = drawn(boxes);
    // Two boxes with two keys in the legend, and one outlier of two circles.
    assert_eq!((drawn.bars.len(), drawn.paths.len()), (4, 2));
    let markup = markup(boxes);
    assert_eq!(markup.matches("layoutId=\"boxWhisker\"").count(), 2);
    assert!(markup.contains("<cx:data id=\"1\">"));
}

const GARDEN: &str = "categories = { { \"Fruit\", \"Apple\" }, { \"Roots\", \"Beet\" }, { \"Fruit\", \"Plum\" } }, values = { 30, 40, 20 }";

#[test]
fn a_tree_of_categories_keeps_its_branches_together() {
    let map = format!("kind = \"treemap\", data = {{ {GARDEN} }}");
    let drawn = drawn(&map);
    let colors: Vec<_> = drawn
        .paths
        .iter()
        .map(|path| path.fill.as_ref().unwrap().color.as_str())
        .collect();
    assert_eq!(colors, ["2563EB", "2563EB", "059669"]);
    for name in ["Fruit", "Roots", "Apple", "Beet", "Plum"] {
        assert!(drawn.texts.contains(&name.into()), "{:?}", drawn.texts);
    }
    let markup = markup(&map);
    // The leaves come first, and the row of the plum follows that of the apple.
    let levels: Vec<&str> = markup.split("<cx:lvl ").collect();
    assert!(levels[1].contains("<cx:pt idx=\"1\">Plum</cx:pt>"));
    assert!(levels[2].contains("<cx:pt idx=\"1\">Fruit</cx:pt>"));
    assert!(markup.contains("<cx:f>Sheet1!$A$2:$B$4</cx:f>"));
    assert!(markup.contains("<cx:f>Sheet1!$C$2:$C$4</cx:f>"));
    // The second branch is the fourth of all nodes.
    assert!(
        markup.contains("<cx:dataPt idx=\"3\"><cx:spPr><a:solidFill><a:srgbClr val=\"059669\"/>")
    );
}

#[test]
fn a_sunburst_has_a_ring_for_each_level() {
    let sun = format!("kind = \"sunburst\", data = {{ {GARDEN} }}");
    let drawn = drawn(&sun);
    assert_eq!(drawn.paths.len(), 5);
    let top = |path: &PaintedPath| {
        let heights = path.points.iter().map(|point| point[1]);
        heights.fold(f64::INFINITY, f64::min)
    };
    // The greater branch begins at the top and goes before its first leaf, which lies without.
    assert!(top(&drawn.paths[1]) < top(&drawn.paths[0]));
}

#[test]
fn a_funnel_centres_its_bars() {
    let funnel = "kind = \"funnel\", data = { categories = { \"Visits\", \"Orders\" }, values = { 80, 20 } }";
    let drawn = drawn(funnel);
    let [visits, orders] = drawn.bars[..] else {
        panic!("{:?}", drawn.bars)
    };
    assert!((visits[2] / orders[2] - 4.0).abs() < 1e-6);
    let middle = |bar: [f64; 4]| bar[0] + bar[2] / 2.0;
    assert!((middle(visits) - middle(orders)).abs() < 1e-6);
}

#[test]
fn office_finds_the_companions_of_the_chart_and_others_a_notice() {
    let word = parts(mote::docx::emit(&chart(CASH)).unwrap());
    let relationships = part(&word, "word/charts/_rels/chartEx1.xml.rels");
    for name in ["../embeddings/chart1.xlsx", "style1.xml", "colors1.xml"] {
        assert!(relationships.contains(&format!("Target=\"{name}\"")));
    }
    let document = part(&word, "word/document.xml");
    assert!(document.contains("Requires=\"cx1\""));
    assert!(document.contains("This chart needs Office 2016 or later."));
    let slide = format!(
        "#document(body = false)\n#box(position = {{ x = pt(20), y = pt(20), width = pt(400), height = pt(220) }})[#chart({CASH})]"
    );
    let package = mote::pptx::emit(&mote::compile(&slide).unwrap()).unwrap();
    let slides = parts(package);
    let slide = part(&slides, "ppt/slides/slide1.xml");
    assert!(slide.contains("<mc:Fallback><p:sp>"));
    let types = part(&slides, "[Content_Types].xml");
    assert!(types.contains("/ppt/charts/colors1.xml"));
}

#[test]
fn arguments_without_an_effect_give_warnings() {
    let warnings = |arguments: &str| drawn(arguments).warnings.join("\n");
    let column = "data = { categories = { \"A\" }, values = { 1 } }";
    assert!(
        warnings(&format!("totals = {{ \"A\" }}, {column}"))
            .contains("totals has an effect only on a waterfall")
    );
    assert!(
        warnings(&format!(
            "kind = \"waterfall\", totals = {{ \"B\" }}, {column}"
        ))
        .contains("totals names \"B\", which is not a category")
    );
    assert!(
        warnings(&format!("kind = \"treemap\", gridlines = true, {column}"))
            .contains("gridlines has no effect on treemap charts")
    );
}
