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

#[test]
fn a_hidden_axis_leaves_its_room_to_the_plot() {
    let data =
        "data = { categories = { \"North\", \"South\" }, series = { { values = { 3, 4 } } } }";
    let gridlines = |axis: &str| {
        let resolver = FileAssetResolver::new(".").unwrap();
        let document = chart(&format!("kind = \"column\", {data}, axis = {{ {axis} }}"));
        let page = render::plan(&document, &resolver, None)
            .unwrap()
            .output
            .pages
            .remove(0);
        let rules = page
            .operations
            .iter()
            .filter_map(|operation| match operation {
                PageOperation::Rule(rule) => Some([rule.start, rule.end]),
                _ => None,
            });
        let [mut left, mut bottom] = [f64::INFINITY, 0.0_f64];
        for [start, _] in rules {
            left = left.min(start[0]);
            bottom = bottom.max(start[1]);
        }
        [left, bottom]
    };
    let texts =
        |axis: &str| drawn(&format!("kind = \"column\", {data}, axis = {{ {axis} }}")).texts;
    let title = "value = { title = \"Tonnes\", visible = false }";
    let [left, bottom] = gridlines("category = { visible = true }");
    assert!(gridlines(title)[0] < left);
    assert_eq!(gridlines(title)[1], bottom);
    assert_eq!(texts(title), ["North", "South"]);
    let category = "category = { visible = \"false\" }";
    assert_eq!(gridlines(category)[0], left);
    assert!(gridlines(category)[1] > bottom);
    assert!(!texts(category).contains(&"North".to_owned()));
    let markup = markup(&format!("{data}, axis = {{ {title} }}"));
    assert_eq!(markup.matches("<c:delete val=\"1\"/>").count(), 1);
    assert!(!markup.contains("Tonnes"));
    let error =
        mote::compile("#chart(data = { values = { 1 } }, axis = { value = { visible = 3 } })")
            .unwrap_err();
    assert_eq!(error.message, "axis.value.visible must be a boolean");
}

const CORNERS: &str = "data = { categories = { \"A\", \"B\", \"C\", \"D\" }, series = { { name = \"One\", values = { 1, 2, 3, 4 } }, { name = \"Two\", values = { 2, 2 } } } }";

#[test]
fn a_radar_chart_measures_its_values_from_the_centre() {
    let drawn = drawn(&format!("kind = \"radar\", legend = false, {CORNERS}"));
    let lines = drawn.lines();
    let [.., outermost, first, second] = &lines[..] else {
        panic!("{lines:?}")
    };
    let center = [(outermost[1][0] + outermost[3][0]) / 2.0, outermost[1][1]];
    let distance = |point: [f64; 2]| (point[0] - center[0]).hypot(point[1] - center[1]);
    let radius = distance(outermost[0]);
    for (point, value) in first.iter().zip([1.0, 2.0, 3.0, 4.0]) {
        assert!(
            (distance(*point) - radius * value / 4.0).abs() <= 1.5,
            "{first:?}"
        );
    }
    assert!(first[0][1] < center[1] && first[1][0] > center[0]);
    // A series of all categories returns to its beginning, and a shorter one does not.
    let closed: Vec<_> = drawn
        .paths
        .iter()
        .filter(|path| path.fill.is_none())
        .collect();
    assert!(closed[closed.len() - 2].closed && !closed[closed.len() - 1].closed);
    assert_eq!(second.len(), 2);
    assert_eq!(drawn.warnings, Vec::<String>::new());
}

#[test]
fn a_radar_chart_breaks_the_labels_beside_it() {
    let chart = |category: &str| {
        drawn(&format!(
            "kind = \"radar\", data = {{ categories = {{ \"A\", \"{category}\", \"C\" }}, values = {{ 1, 2, 3 }} }}"
        ))
    };
    assert!(chart("Short").texts.contains(&"Short".into()));
    let texts = chart("Communication with all of the customers").texts;
    assert!(
        texts
            .iter()
            .any(|text| text.trim() == "Communication with all"),
        "{texts:?}"
    );
}

#[test]
fn an_editable_radar_chart_has_no_axis_titles_and_no_label_position() {
    let arguments = format!(
        "kind = \"radar\", axis = {{ value = {{ title = \"Tonnes\" }} }}, data_labels = {{ position = \"top\" }}, {CORNERS}"
    );
    let markup = markup(&arguments);
    assert!(markup.contains("<c:radarChart><c:radarStyle val=\"marker\"/>"));
    assert!(!markup.contains("Tonnes") && !markup.contains("dLblPos"));
    assert!(!markup.contains("<c:smooth"));
    let warnings = drawn(&arguments).warnings;
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("axis.value.title has no effect on radar")),
        "{warnings:?}"
    );
}

const POINTS: &str = "data = { series = { { name = \"One\", x = { 10, 20, 50 }, values = { 1, 4, 2 } }, { name = \"Two\", x = { 30, 40 }, values = { 3 } } } }";

#[test]
fn a_scatter_chart_places_its_points_along_both_axes() {
    let drawn = drawn(&format!("kind = \"scatter\", legend = false, {POINTS}"));
    let points: Vec<_> = drawn
        .paths
        .iter()
        .map(|path| {
            let count = path.points.len() as f64;
            [0, 1].map(|axis| path.points.iter().map(|point| point[axis]).sum::<f64>() / count)
        })
        .collect();
    // The second place of the other series has no value.
    let [first, second, third, other] = points[..] else {
        panic!("{points:?}")
    };
    assert!(((third[0] - first[0]) / (second[0] - first[0]) - 4.0).abs() < 0.01);
    assert!(((first[1] - second[1]) / (first[1] - third[1]) - 3.0).abs() < 0.01);
    assert!((other[0] - (first[0] + (second[0] - first[0]) * 2.0)).abs() < 0.01);
    assert!(drawn.texts.contains(&"60".into()), "{:?}", drawn.texts);
    assert_eq!(drawn.warnings.len(), 1, "{:?}", drawn.warnings);
    assert!(drawn.warnings[0].contains("x has 2 entries for 1 values"));
}

#[test]
fn a_scatter_chart_leaves_out_zero_by_a_twentieth() {
    let texts = drawn(
        "kind = \"scatter\", data = { series = { { x = { 1998, 2020 }, values = { 30, 33 } } } }",
    )
    .texts;
    for label in ["1995", "2025", "29.5", "33.5"] {
        assert!(texts.contains(&label.to_owned()), "{texts:?}");
    }
}

#[test]
fn the_workbook_of_a_scatter_chart_holds_the_places_before_the_values() {
    let markup = markup(&format!(
        "kind = \"scatter\", data_labels = {{ position = \"inside_end\" }}, {POINTS}"
    ));
    for (tag, range) in [
        ("xVal", "$A$2:$A$4"),
        ("yVal", "$B$2:$B$4"),
        ("xVal", "$C$2:$C$3"),
        ("yVal", "$D$2"),
    ] {
        let reference = format!("<c:{tag}><c:numRef><c:f>Sheet1!{range}</c:f>");
        assert!(markup.contains(&reference), "{reference}");
    }
    assert_eq!(markup.matches("<c:valAx>").count(), 2);
    assert!(!markup.contains("<c:catAx>") && !markup.contains("dLblPos"));
}

/// A chart of columns with two further series, of which the last has the members stated.
fn mixed(kind: &str, members: &str) -> String {
    format!(
        "kind = \"{kind}\", data = {{ categories = {{ \"A\", \"B\" }}, series = {{ {{ name = \"One\", values = {{ 30, 60 }} }}, {{ name = \"Two\", values = {{ 20, 40 }} }}, {{ name = \"Three\", values = {{ 1, 2 }}, {members} }} }} }}"
    )
}

#[test]
fn a_series_may_be_a_line_on_an_axis_of_its_own() {
    let both = drawn(&mixed("column", "kind = \"line\", axis = \"secondary\""));
    let shared = drawn(&mixed("column", "kind = \"line\""));
    // The second axis ends at 2.5 and the first one at 70.
    assert!(
        both.texts.contains(&"2.5".into()) && both.texts.contains(&"70".into()),
        "{:?}",
        both.texts
    );
    assert!(!shared.texts.contains(&"2.5".into()));
    let rise = |drawn: &Drawn| {
        let lines = drawn.lines();
        assert_eq!(lines.len(), 1);
        lines[0][0][1] - lines[0][1][1]
    };
    assert!(rise(&both) > 20.0 * rise(&shared).max(1.0));
    assert_eq!(both.warnings, Vec::<String>::new());
}

#[test]
fn a_mixed_chart_holds_each_kind_with_its_axes_and_the_number_of_its_series() {
    let markup = markup(&mixed(
        "stacked_column",
        "kind = \"line\", axis = \"secondary\"",
    ));
    let (bars, lines) = markup.split_once("</c:barChart>").unwrap();
    assert_eq!(bars.matches("<c:ser>").count(), 2);
    assert!(lines.starts_with("<c:lineChart><c:grouping val=\"standard\"/>"));
    assert!(lines.contains("<c:idx val=\"2\"/><c:order val=\"2\"/>"));
    assert!(lines.contains("Sheet1!$D$2:$D$3"));
    assert_eq!(markup.matches("<c:valAx>").count(), 2);
    assert_eq!(markup.matches("<c:crosses val=\"max\"/>").count(), 1);
}

#[test]
fn a_hidden_first_axis_keeps_its_scale_beside_the_second() {
    let hidden = "axis = { value = { visible = false } }";
    let markup = markup(&format!(
        "{}, {hidden}",
        mixed("column", "axis = \"secondary\"")
    ));
    // The categories of the second axis are those deleted.
    assert_eq!(markup.matches("<c:delete val=\"1\"/>").count(), 1);
    assert!(markup.contains("<c:tickLblPos val=\"none\"/>"));
}

#[test]
fn the_second_axis_has_a_title_and_a_range_of_its_own() {
    let line = mixed("column", "kind = \"line\", axis = \"secondary\"");
    let arguments = |axis: &str| format!("{line}, axis = {{ secondary = {{ {axis} }} }}");
    let titled = arguments("title = \"Share\", minimum = 1, maximum = 3, step = 0.5");
    let drawn_titled = drawn(&titled);
    assert_eq!(drawn_titled.warnings, Vec::<String>::new());
    for text in ["Share", "1.5", "3", "70"] {
        assert!(
            drawn_titled.texts.contains(&text.to_owned()),
            "{:?}",
            drawn_titled.texts
        );
    }
    let axis = |markup: &str| {
        let start = markup.rfind("<c:valAx>").unwrap();
        markup[start..]
            .split("</c:valAx>")
            .next()
            .unwrap()
            .to_owned()
    };
    let titled = axis(&markup(&titled));
    assert!(
        titled.contains("<c:max val=\"3\"/><c:min val=\"1\"/>"),
        "{titled}"
    );
    assert!(titled.contains("<c:majorUnit val=\"0.5\"/>") && titled.contains("Share"));
    // An axis that is hidden keeps its scale, for which it is not deleted.
    let hidden = arguments("title = \"Share\", visible = false");
    let texts = drawn(&hidden).texts;
    assert!(
        !texts.contains(&"Share".into()) && !texts.contains(&"2.5".into()),
        "{texts:?}"
    );
    let hidden = axis(&markup(&hidden));
    assert!(hidden.contains("<c:delete val=\"0\"/>"), "{hidden}");
    assert!(hidden.contains("<c:tickLblPos val=\"none\"/>") && !hidden.contains("Share"));
    let idle = format!(
        "{}, axis = {{ secondary = {{ title = \"Share\" }} }}",
        mixed("column", "")
    );
    let warnings = drawn(&idle).warnings;
    assert!(
        warnings.len() == 1 && warnings[0].contains("axis.secondary has no effect"),
        "{warnings:?}"
    );
}

#[test]
fn a_scatter_chart_may_state_the_range_of_its_horizontal_axis() {
    let arguments = |axis: &str| {
        format!(
            "kind = \"scatter\", legend = false, axis = {{ category = {{ {axis} }} }}, {POINTS}"
        )
    };
    let stated = arguments("minimum = 15, maximum = 45, step = 10");
    let whole = drawn(&arguments("minimum = 0"));
    let part = drawn(&stated);
    assert!(
        part.texts.contains(&"35".into()) && !part.texts.contains(&"50".into()),
        "{:?}",
        part.texts
    );
    // The points at 10 and at 50 lie beyond the range.
    assert_eq!((whole.paths.len(), part.paths.len()), (4, 2));
    let markup = markup(&stated);
    let axis = markup.split("<c:valAx>").nth(1).unwrap();
    assert!(
        axis.contains("<c:max val=\"45\"/><c:min val=\"15\"/>"),
        "{axis}"
    );
    assert!(axis.contains("<c:majorUnit val=\"10\"/>"), "{axis}");
    let refusal = |axis: &str| {
        let source = format!("#chart({})", arguments(axis));
        mote::compile(&source).unwrap_err().message
    };
    assert_eq!(
        refusal("minimum = \"low\""),
        "axis.category.minimum must be a finite number"
    );
    assert_eq!(
        refusal("minimum = 3, maximum = 2"),
        "axis.category.minimum must be less than axis.category.maximum"
    );
}

#[test]
fn a_series_of_a_scatter_chart_may_join_its_points() {
    let arguments = |axis: &str| {
        format!(
            "kind = \"scatter\", legend = false, {axis} data = {{ series = {{ {{ x = {{ 1, 5 }}, values = {{ 1, 3 }} }}, {{ kind = \"line\", x = {{ 0, 10 }}, values = {{ 0, 10 }} }} }} }}"
        )
    };
    let whole = drawn(&arguments(""));
    assert_eq!(whole.lines().len(), 1);
    assert_eq!(whole.warnings, Vec::<String>::new());
    // The line ends where it leaves the ranges, here at 2 along the one and 6 up the other.
    let part = drawn(&arguments(
        "axis = { category = { minimum = 2, maximum = 8 }, value = { minimum = 0, maximum = 6 } },",
    ));
    let resolver = FileAssetResolver::new(".").unwrap();
    let document = chart(&arguments(
        "axis = { category = { minimum = 2, maximum = 8 }, value = { minimum = 0, maximum = 6 } },",
    ));
    let plan = render::plan(&document, &resolver, None).unwrap().output;
    let gridlines = plan.pages[0]
        .operations
        .iter()
        .filter_map(|operation| match operation {
            PageOperation::Rule(rule) => Some([rule.start, rule.end]),
            _ => None,
        });
    let points: Vec<_> = gridlines.flatten().collect();
    let extreme = |axis: usize, sign: f64| {
        let along = points.iter().map(|point| sign * point[axis]);
        sign * along.fold(f64::NEG_INFINITY, f64::max)
    };
    let (left, right) = (extreme(0, -1.0), extreme(0, 1.0));
    let (top, bottom) = (extreme(1, -1.0), extreme(1, 1.0));
    let [line] = &part.lines()[..] else {
        panic!("{:?}", part.lines())
    };
    let expected = [
        [left, bottom - (bottom - top) / 3.0],
        [left + (right - left) * 2.0 / 3.0, top],
    ];
    assert_eq!(line.len(), 2, "{line:?}");
    for (point, expected) in line.iter().zip(expected) {
        assert!(
            (point[0] - expected[0]).hypot(point[1] - expected[1]) < 1.0,
            "{line:?} {expected:?}"
        );
    }
    let markup = markup(&arguments(""));
    let mut series = markup.split("<c:ser>").skip(1);
    assert!(
        series
            .next()
            .unwrap()
            .contains("<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>")
    );
    assert!(
        series
            .next()
            .unwrap()
            .contains("<c:spPr><a:ln w=\"25400\"><a:solidFill>")
    );
}

#[test]
fn a_line_is_not_measured_by_shares() {
    let document = chart(&mixed("percent_stacked_column", "kind = \"line\""));
    let error = mote::docx::emit(&document).unwrap_err();
    assert!(
        error.to_string().contains("requires axis = \"secondary\""),
        "{error}"
    );
    let document = chart(&mixed(
        "percent_stacked_column",
        "kind = \"line\", axis = \"secondary\"",
    ));
    assert!(mote::docx::emit(&document).is_ok());
}

#[test]
fn a_kind_or_an_axis_without_effect_is_reported() {
    let warnings = drawn(&mixed("bar", "axis = \"secondary\"")).warnings;
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("entry 3 axis has no effect on bar charts")),
        "{warnings:?}"
    );
    let warnings = drawn(&mixed("column", "kind = \"pie\"")).warnings;
    assert!(
        warnings.iter().any(|warning| warning
            .contains("entry 3 kind has no effect unless it is one of line, column, area")),
        "{warnings:?}"
    );
}
