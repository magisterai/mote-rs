//! Pictures with a place of their own, tables that begin beside the text, and lines
//! between paragraphs.
use mote::{
    layout::{DocumentTextPlan, PageOperation, PlacedTextLine, TextPage},
    render,
    source::FileAssetResolver,
};

const PICTURE: &str = "tests/cases/assets/mote-logo.png";

fn planned(source: &str) -> DocumentTextPlan {
    let resolver = FileAssetResolver::new(".").unwrap();
    let planned = render::plan(&mote::compile(source).unwrap(), &resolver, None).unwrap();
    assert_eq!(planned.warnings, Vec::<String>::new());
    planned.output
}

fn line<'page>(page: &'page TextPage, text: &str) -> &'page PlacedTextLine {
    let holds = |line: &&PlacedTextLine| {
        let fragments = line.line.fragments.iter();
        fragments
            .map(|fragment| fragment.text.as_str())
            .collect::<String>()
            .contains(text)
    };
    page.lines
        .iter()
        .find(holds)
        .unwrap_or_else(|| panic!("{text}"))
}

fn pictures(page: &TextPage) -> Vec<(usize, [f64; 4])> {
    let operations = page.operations.iter().enumerate();
    operations
        .filter_map(|(index, operation)| match operation {
            PageOperation::Image(image) => Some((index, image.clip)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_picture_with_a_place_takes_no_room_and_lies_before_or_behind_the_text() {
    let text = |picture: &str| format!("First.\n\n{picture}\n\nSecond.\n");
    let shape = "#shape(position = { x = pt(1), y = pt(1), width = pt(1), height = pt(1) })[]";
    let expected = line(&planned(&text(shape)).pages[0], "Second").top;
    for (wrap, before_text) in [("in_front", false), ("behind", true)] {
        let picture = format!(
            "#image(\"{PICTURE}\", position = {{ x = pt(300), y = pt(-20) }}, width = pt(64), height = pt(24), wrap = \"{wrap}\")"
        );
        let plan = planned(&text(&picture));
        let page = &plan.pages[0];
        let [(index, bounds)] = pictures(page)[..] else {
            panic!("one picture")
        };
        assert_eq!(bounds, [300.0, -20.0, 64.0, 24.0]);
        assert!((line(page, "Second").top - expected).abs() < 1e-6);
        let first_text = page
            .operations
            .iter()
            .position(|operation| matches!(operation, PageOperation::Text(_)))
            .unwrap();
        assert_eq!(index < first_text, before_text, "{wrap}");
    }
}

#[test]
fn the_place_of_a_picture_holds_on_a_page_without_a_body_and_in_a_cell() {
    let picture = format!(
        "#image(\"{PICTURE}\", position = {{ x = pt(100), y = pt(50) }}, width = pt(64), height = pt(24))"
    );
    let slide =
        format!("#document(body = false, page = {{ size = \"16:9\" }})\n\n{picture}\n\nText.\n");
    let plan = planned(&slide);
    let front = pictures(&plan.pages[0])[0];
    assert_eq!(front.1, [100.0, 50.0, 64.0, 24.0]);
    // The picture that the source states last lies beneath the box before it.
    let layers = "#document(body = false, page = { size = \"16:9\" })\n\n#section[\n#box(position = { x = pt(90), y = pt(40), width = pt(200), height = pt(60) })[Over it.]\n\nPICTURE\n]\n";
    let behind = picture.replace("height = pt(24))", "height = pt(24), wrap = \"behind\")");
    let plan = planned(&layers.replace("PICTURE", &behind));
    let text = plan.pages[0]
        .operations
        .iter()
        .position(|operation| matches!(operation, PageOperation::Text(_)));
    assert!(pictures(&plan.pages[0])[0].0 < text.unwrap());
    let cell = format!("#table(width = pt(200))[#row[#cell[One] #cell[Two\n\n{picture}]]]\n");
    let plan = planned(&cell);
    let bounds = pictures(&plan.pages[0])[0].1;
    // The second cell begins in the middle of the table, half a border from the text.
    assert!((bounds[0] - 272.25).abs() < 0.01, "{bounds:?}");
    assert!((bounds[1] - line(&plan.pages[0], "Two").top - 50.0).abs() < 0.01);
}

#[test]
fn a_position_of_a_picture_holds_its_place_alone() {
    let error = mote::compile("#image(\"a.png\", position = { x = pt(1), width = pt(5) })");
    let message = error.unwrap_err().to_string();
    assert!(message.contains("image.position takes x, y and anchor alone; state width beside it"));
}

#[test]
fn a_table_on_the_left_moves_by_its_indent() {
    let left = |attributes: &str| {
        let source = format!("#table(width = pt(200){attributes})[#row[#cell[Cell]]]\n");
        line(&planned(&source).pages[0], "Cell").line.x
    };
    let own = left("");
    assert!((left(", indent = pt(30)") - own - 30.0).abs() < 1e-6);
    assert!((left(", indent = pt(-30)") - own + 30.0).abs() < 1e-6);
    let centred = left(", alignment = \"center\"");
    assert_eq!(left(", alignment = \"center\", indent = pt(-30)"), centred);
    let source = "#table(indent = pt(-30))[#row[#cell[Cell]]]\n";
    let package = mote::docx::emit(&mote::compile(source).unwrap()).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(package)).unwrap();
    let document = std::io::read_to_string(archive.by_name("word/document.xml").unwrap()).unwrap();
    assert!(document.contains(r#"<w:tblInd w:w="-600" w:type="dxa"/>"#));
}

#[test]
fn a_line_stands_between_paragraphs_with_the_same_borders_alone() {
    let source = "#style \"Entry\" extends \"Normal\" (paragraph = { spacing = { before = pt(0), after = pt(10) }, border = { between = { style = \"single\", width = pt(2), space = pt(3) } } })

Before.

#paragraph \"Entry\"[One]

#paragraph \"Entry\"[Two]

#paragraph \"Entry\"[Three]

After.
";
    let plan = planned(source);
    let page = &plan.pages[0];
    let rules: Vec<_> = page
        .operations
        .iter()
        .filter_map(|operation| match operation {
            PageOperation::Rule(rule) => Some(rule.start[1]),
            _ => None,
        })
        .collect();
    let [one, two, three] = ["One", "Two", "Three"].map(|text| line(page, text));
    assert_eq!(rules.len(), 2);
    for (rule, [upper, lower]) in rules.iter().zip([[one, two], [two, three]]) {
        // The space between the paragraphs, that above the line, and half its width.
        let foot = upper.top + upper.line.height;
        assert!((rule - foot - 14.0).abs() < 1e-6, "{rule} {foot}");
        // The lower paragraph begins with the line, below the space above it.
        assert!((lower.top - foot - 13.0).abs() < 1e-6);
    }
}
