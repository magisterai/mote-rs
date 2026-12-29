//! The kinds of chart whose series are points joined by lines, in the editable
//! chart and in native output.
use mote::{
    layout::{PageOperation, PaintedPath},
    render,
    source::FileAssetResolver,
};
use std::io::{Cursor, Read};

struct Drawn {
    paths: Vec<PaintedPath>,
    texts: Vec<String>,
    warnings: Vec<String>,
}
impl Drawn {
    /// The points of the lines, of which each series has one, to a whole point.
    fn lines(&self) -> Vec<Vec<[f64; 2]>> {
        let is_line = |path: &&PaintedPath| path.stroke.is_some() && path.fill.is_none();
        let paths = self.paths.iter().filter(is_line);
        paths
            .map(|path| {
                path.points
                    .iter()
                    .map(|point| point.map(f64::round))
                    .collect()
            })
            .collect()
    }
}

fn chart(arguments: &str) -> mote::model::Document {
    mote::compile(&format!(
        "#chart({arguments}, width = pt(400), height = pt(220))"
    ))
    .unwrap()
}

fn drawn(arguments: &str) -> Drawn {
    let resolver = FileAssetResolver::new(".").unwrap();
    let rendered = render::plan(&chart(arguments), &resolver, None).unwrap();
    let page = &rendered.output.pages[0];
    Drawn {
        paths: page
            .operations
            .iter()
            .filter_map(|operation| match operation {
                PageOperation::Path(path) => Some(path.clone()),
                _ => None,
            })
            .collect(),
        texts: page
            .lines
            .iter()
            .map(|line| {
                line.line
                    .fragments
                    .iter()
                    .map(|part| part.text.as_str())
                    .collect()
            })
            .collect(),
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

const SIGNED: &str = "data = { categories = { \"A\", \"B\" }, series = { { name = \"One\", values = { 2, 5 } }, { name = \"Two\", values = { 2, -3 } } } }";

#[test]
fn stacked_lines_add_the_values_beneath_them_whatever_their_signs() {
    let drawn = drawn(&format!(
        "kind = \"stacked_line\", axis = {{ value = {{ minimum = 0, maximum = 8 }} }}, {SIGNED}"
    ));
    let [first, second] = &drawn.lines()[..] else {
        panic!("{:?}", drawn.lines())
    };
    // The levels are 2 and 5, and 4 and 2.
    assert_eq!(first[0][1], second[1][1]);
    let unit = (first[0][1] - first[1][1]) / 3.0;
    assert!((first[0][1] - second[0][1] - 2.0 * unit).abs() <= 1.0);
    assert_eq!(drawn.warnings, Vec::<String>::new());
}

#[test]
fn the_shares_of_stacked_lines_bound_their_scale() {
    let arguments = |values: &str| {
        format!(
            "kind = \"percent_stacked_line\", data = {{ categories = {{ \"A\", \"B\" }}, series = {{ {{ values = {{ 1, {values} }} }}, {{ values = {{ 3, 6 }} }} }} }}"
        )
    };
    let texts = drawn(&arguments("2")).texts;
    assert!(
        texts.contains(&"100%".into()) && texts.contains(&"0%".into()),
        "{texts:?}"
    );
    let texts = drawn(&arguments("-2")).texts;
    assert!(
        texts.contains(&"-40%".into()) && !texts.contains(&"-60%".into()),
        "{texts:?}"
    );
}

#[test]
fn a_side_legend_names_stacked_lines_from_above() {
    let order = |legend: &str| {
        let texts = drawn(&format!(
            "kind = \"stacked_line\", legend = \"{legend}\", {SIGNED}"
        ))
        .texts;
        let position = |name: &str| texts.iter().position(|text| text == name).unwrap();
        position("One") < position("Two")
    };
    assert!(order("top"));
    assert!(!order("right"));
}

#[test]
fn an_editable_line_chart_states_how_it_is_stacked() {
    for (kind, grouping) in [
        ("line", "standard"),
        ("stacked_line", "stacked"),
        ("percent_stacked_line", "percentStacked"),
    ] {
        let markup = markup(&format!("kind = \"{kind}\", {SIGNED}"));
        assert!(
            markup.contains(&format!("<c:lineChart><c:grouping val=\"{grouping}\"/>")),
            "{kind}"
        );
    }
}
