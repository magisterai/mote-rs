//! Pages without a body, on which things stand where they are put, beside text
//! that makes its own pages.
use mote::{
    layout::{DocumentTextPlan, PageOperation},
    render::plan,
    source::FileAssetResolver,
};
use std::io::{Cursor, Read};

const FREE: &str = "#document(body=false,page={size='16:9'},margin={top=pt(50),left=pt(60),\
                    right=pt(60),bottom=pt(40)})\n";

fn planned(source: &str) -> (DocumentTextPlan, Vec<String>) {
    let resolver = FileAssetResolver::new(".").unwrap();
    let document = mote::compile(source).unwrap();
    let planned = plan(&document, &resolver, None).unwrap();
    (planned.output, planned.warnings)
}

/// The text of each page, line by line, with the place of its first letter upon the
/// baseline.
fn lines(plan: &DocumentTextPlan) -> Vec<Vec<(String, [f64; 2])>> {
    let line = |line: &mote::layout::TextLine| {
        let text: String = line
            .fragments
            .iter()
            .map(|fragment| fragment.text.as_str())
            .collect();
        let place = line
            .fragments
            .first()
            .map_or([0.0; 2], |first| [first.x.round(), first.baseline.round()]);
        (text.trim().to_owned(), place)
    };
    plan.pages
        .iter()
        .map(|page| page.text_lines().map(line).collect())
        .collect()
}

fn text(plan: &DocumentTextPlan) -> Vec<Vec<String>> {
    lines(plan)
        .into_iter()
        .map(|page| page.into_iter().map(|(text, _)| text).collect())
        .collect()
}

fn part(package: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(package)).unwrap();
    let mut content = String::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_string(&mut content)
        .unwrap();
    content
}

#[test]
fn a_page_ends_where_a_break_stands_and_nowhere_else() {
    for page_break in ["+++", "++++++", "#break()"] {
        let source = format!("# One\n\nText\n\n---\n\n# Still one\n{page_break}\nTwo");
        let expected = [vec!["One", "Text", "Still one"], vec!["Two"]];
        assert_eq!(text(&planned(&source).0), expected, "{page_break}");
        let (free, warnings) = planned(&format!("{FREE}{source}"));
        assert_eq!(text(&free), expected, "{page_break}");
        assert!(warnings.is_empty(), "{warnings:?}");
    }
    // What stands before and behind a break may be empty.
    assert_eq!(planned(&format!("{FREE}+++\nTwo\n\n+++")).0.pages.len(), 3);
}

#[test]
fn loose_content_is_stacked_within_the_margins_and_disregards_what_has_a_place() {
    let placed = "#shape(position={x=pt(300),y=pt(55),width=pt(90),height=pt(30)})[Placed]";
    let stacked = "#shape(position={width=pt(90),height=pt(30)})[Stacked]";
    let source = format!("{FREE}First\n\n{placed}\n\nSecond\n\n{stacked}\n\nLast");
    let (plan, warnings) = planned(&source);
    assert!(warnings.is_empty(), "{warnings:?}");
    let [page] = lines(&plan).try_into().unwrap();
    let place = |text: &str| page.iter().find(|(line, _)| line == text).unwrap().1;
    // A line of eighteen points is 21.6 high, of which 17 lie above the baseline,
    // and the pieces of the stack are 7.2 apart.
    assert_eq!(place("First"), [60.0, 67.0]);
    assert_eq!(place("Second"), [60.0, 88.0]);
    assert_eq!(place("Stacked"), [60.0, 117.0]);
    assert_eq!(place("Last"), [60.0, 155.0]);
    assert_eq!(place("Placed"), [300.0, 72.0]);
}

#[test]
fn too_much_text_leaves_its_page_with_a_warning() {
    let source = format!("{FREE}{}", "A line of text.\n\n".repeat(40));
    let (plan, warnings) = planned(&source);
    assert_eq!(plan.pages.len(), 1);
    let sizes: Vec<_> = plan.pages[0]
        .text_lines()
        .flat_map(|line| &line.fragments)
        .map(|fragment| fragment.style.measurement.size_points)
        .collect();
    assert!(sizes.len() >= 40 && sizes.iter().all(|size| *size == 18.0));
    let [warning] = warnings.try_into().unwrap();
    assert!(warning.contains("exceeds its margins") && warning.contains("+++"));
}

#[test]
fn parts_with_and_without_a_body_follow_each_other() {
    let source = "#footer[#page_number() of #page_number(kind='total')]\n\
        #section(body=false,background='#112233')[Cover]\n\
        Text\n\n+++\n\nMore text\n\n\
        #section(body=false)[This is page #page_number()]\n\n\
        #section(body=false,page={orientation='landscape'})[One\n\n+++\n\nTwo]\n\n\
        The end";
    let (plan, _) = planned(source);
    let expected = [
        vec!["Cover", "1 of 7"],
        vec!["Text", "2 of 7"],
        vec!["More text", "3 of 7"],
        vec!["This is page 4", "4 of 7"],
        vec!["One", "5 of 7"],
        vec!["Two", "6 of 7"],
        vec!["The end", "7 of 7"],
    ];
    assert_eq!(text(&plan), expected);
    let widths = plan.pages.iter().map(|page| page.geometry.unwrap().width);
    assert_eq!(
        widths.collect::<Vec<_>>(),
        [612.0, 612.0, 612.0, 612.0, 792.0, 792.0, 612.0]
    );
    let PageOperation::Rectangle(background) = &plan.pages[0].operations[0] else {
        panic!("the background is painted first");
    };
    assert_eq!(background.color, "112233");
}

/// Word has every part, and PowerPoint the pages without a body.
#[test]
fn each_output_takes_the_parts_that_it_can_hold() {
    let document = mote::compile(
        "Text\n\n#section(body=false,background='#112233')[\
         #shape(position={x=pt(72),y=pt(90),width=pt(100),height=pt(50)})[Placed]\n\nLoose]",
    )
    .unwrap();
    let resolver = FileAssetResolver::new(".").unwrap();
    let word = mote::docx::emit_with_assets(&document, &resolver, None).unwrap();
    assert!(word.warnings.is_empty(), "{:?}", word.warnings);
    let body = part(&word.bytes, "word/document.xml");
    assert_eq!(body.matches("<w:sectPr>").count(), 2);
    assert_eq!(body.matches("relativeFrom=\"page\"").count(), 4);
    assert!(body.contains("<wp:posOffset>914400</wp:posOffset>"));
    assert!(part(&word.bytes, "word/header1.xml").contains("behindDoc=\"1\""));
    let slides = mote::pptx::emit_with_warnings(&document).unwrap();
    assert_eq!(
        slides.warnings,
        ["the text of the document is left out of the presentation"]
    );
    let slide = part(&slides.bytes, "ppt/slides/slide1.xml");
    assert!(slide.contains("Placed") && slide.contains("Loose") && !slide.contains(">Text<"));
}

#[test]
fn a_loose_arrow_joins_the_shapes_beside_it() {
    let shape = |name: &str, x: i32| {
        format!(
            "#shape(name='{name}',position={{x=pt({x}),y=pt(100),width=pt(50),height=pt(20)}})[]\n"
        )
    };
    let line = "#line(from={shape='a',side='right'},to={shape='b',side='left'})\n";
    // Each page has shapes of its own.
    let page = shape("a", 100) + &shape("b", 200) + line;
    let document = mote::compile(&format!("{FREE}{page}\n+++\n{page}")).unwrap();
    let ends: Vec<_> = document
        .content
        .iter()
        .filter_map(|node| match node {
            mote::model::Content::Element(line) => line.attributes.get("to"),
            _ => None,
        })
        .collect();
    assert_eq!(ends.len(), 2);
    assert!(ends.iter().all(|end| end.to_text().contains("200")));
    let unplaced = "#shape(name='a',position={width=pt(9),height=pt(9)})[]\n";
    let source = format!("{FREE}{unplaced}{}{line}", shape("b", 200));
    let error = mote::compile(&source).unwrap_err().to_string();
    assert!(error.contains("states no place"), "{error}");
}

#[test]
fn a_body_is_a_boolean() {
    assert!(mote::compile("#document(body='none')").is_err());
    assert!(mote::compile("#section(body=1)[Text]").is_err());
}

/// Word sets lines, spaces and borders by other rules than a slide, so that a page
/// without a body states them.
#[test]
fn word_sets_a_page_without_a_body_as_a_slide() {
    let document = mote::compile(&format!(
        "{FREE}#set paragraph(spacing={{before=pt(4),after=pt(6)}})\n\
         #box(position={{x=pt(60),y=pt(50),width=pt(300),height=pt(200)}})[\
         #paragraph[First]\n\n#paragraph[Second]\n\n\
         #paragraph[#span(size=pt(30))[Large]#line_break()small]]\n\
         #box(position={{x=pt(400),y=pt(50),width=pt(60),height=pt(20)}},text={{fit='shrink'}})\
         [More text than the box can hold]\n\
         #group(position={{x=pt(100),y=pt(300)}})[\
         #box(position={{x=pt(5),y=pt(5),width=pt(100),height=pt(50)}})[| a | b |\n|---|---|\n| 1 | 2 |\n]]"
    ))
    .unwrap();
    let word = mote::docx::emit(&document).unwrap();
    let body = part(&word, "word/document.xml");
    let spacing = |before: u32, after: u32, line: u32| {
        format!(
            "<w:spacing w:before=\"{before}\" w:after=\"{after}\" w:line=\"{line}\" w:lineRule=\"exact\"/>"
        )
    };
    // The space before a paragraph is added to that after the one above it, and
    // lines of several sizes are paragraphs of their own.
    assert_eq!(body.matches(&spacing(0, 200, 432)).count(), 2, "{body}");
    assert_eq!(body.matches(&spacing(0, 0, 720)).count(), 1);
    assert_eq!(body.matches(&spacing(0, 120, 432)).count(), 1);
    let (before, _) = body.split_once("More text").unwrap();
    let (_, size) = before.rsplit_once("<w:sz w:val=\"").unwrap();
    let (size, _) = size.split_once('"').unwrap();
    assert!(size.parse::<u32>().unwrap() < 36, "the text is shrunk");
    // The group has its place on the page, and its table one in the group.
    assert!(body.contains("<wp:posOffset>1333500</wp:posOffset>"));
    assert!(body.contains("<wpg:wgp>") && body.contains("<w:tblGrid>"));
}

/// What the positions of words do not show: a page has the background of its theme,
/// and a picture the border of its box, for which Word needs a stated room.
#[test]
fn word_has_the_background_of_the_theme_and_the_borders_of_boxes() {
    let document = mote::compile(
        "#document(body=false,page={size='16:9'},background='#fff7ed')#section[\
         #box(position={width=pt(80),height=pt(40)},border={color='#2563eb',width=pt(2)})[\
         #image(src='tests/fixtures/images/assets/pattern.png')]\
         #group(position={x=pt(100),y=pt(50)},rotation=90)[\
         #shape(position={width=pt(20),height=pt(10)})[]\
         #group(position={x=pt(60)})[#shape(position={width=pt(20),height=pt(10)})[]]]]",
    )
    .unwrap();
    let word = mote::docx::emit(&document).unwrap();
    let header = part(&word, "word/header1.xml");
    assert!(header.contains("FFF7ED") && header.contains("behindDoc=\"1\""));
    let body = part(&word, "word/document.xml");
    assert!(body.contains("<wp:effectExtent l=\"25400\"") && body.contains("<a:ln w=\"25400\">"));
    // The group turns about the frame that a slide gives it, in which the inner
    // group has no place yet.
    assert!(body.contains("<a:ext cx=\"254000\" cy=\"127000\"/><a:chOff x=\"0\" y=\"0\"/>"));
    assert!(body.contains("<a:off x=\"762000\" y=\"0\"/>"), "{body}");
}

/// A drawing with a place covers the text of its page, wherever the source states
/// it, unless it lies behind the text.
#[test]
fn a_drawing_lies_in_front_of_the_text_or_behind_it() {
    let shape = |fill: &str, wrap: &str| {
        format!(
            "#shape(position={{x=pt(72),y=pt(72),width=pt(90),height=pt(30)}},fill='{fill}'{wrap})[]\n\n"
        )
    };
    let order = |plan: &DocumentTextPlan| {
        let named = |operation: &PageOperation| match operation {
            PageOperation::Path(path) => path.fill.as_ref().map(|fill| fill.color.clone()),
            PageOperation::Text(_) => Some("text".into()),
            _ => None,
        };
        let mut order: Vec<String> = plan.pages[0].operations.iter().filter_map(named).collect();
        order.dedup();
        order
    };
    let drawings = shape("#111111", "") + &shape("#222222", ",wrap='behind'");
    for body in ["", "#document(body=false)\n"] {
        let (plan, warnings) = planned(&format!("{body}First\n\n{drawings}Second"));
        assert_eq!(order(&plan), ["222222", "text", "111111"], "{body}");
        assert!(warnings.is_empty(), "{warnings:?}");
    }
    let document = mote::compile(&format!("Text\n\n{drawings}")).unwrap();
    let word = part(&mote::docx::emit(&document).unwrap(), "word/document.xml");
    let behind: Vec<_> = word.matches("behindDoc=\"1\"").collect();
    assert_eq!(
        (behind.len(), word.matches("behindDoc=\"0\"").count()),
        (1, 1)
    );
    assert!(mote::compile("#line(wrap='square')").is_err());
}

#[test]
fn a_loose_line_is_drawn_on_a_page_of_text() {
    let source = "Text\n\n#line(from={x=pt(80),y=pt(300)},to={x=pt(200),y=pt(320)})";
    let (plan, warnings) = planned(source);
    assert_eq!(text(&plan), [["Text"]]);
    assert!(warnings.is_empty(), "{warnings:?}");
    let word = mote::docx::emit(&mote::compile(source).unwrap()).unwrap();
    assert!(part(&word, "word/document.xml").contains("prst=\"line\""));
}

/// A plan tells which of its pages have no body, and an empty document that has none
/// is one empty page.
#[test]
fn a_plan_tells_the_pages_without_a_body() {
    let without_body = |source: &str| -> Vec<bool> {
        let (plan, _) = planned(source);
        plan.pages.iter().map(|page| page.without_body).collect()
    };
    let mixed = "Text\n\n#section(body=false)[a\n\n+++\n\nb]\n\nMore";
    assert_eq!(without_body(mixed), [false, true, true, false]);
    assert_eq!(
        without_body("#document(body=false,page={size=\"16:9\"})\n\n# A\n\n+++\n\n# B"),
        [true, true]
    );
    assert_eq!(without_body("#document(body=false)"), [true]);
    assert!(without_body("").is_empty());
}

/// Each text of a page without a body has the font, the size and the color of the
/// styles of its document, and the measures of a slide where none is stated.
#[test]
fn the_styles_of_a_document_reach_all_text_of_its_pages() {
    let looks = |declarations: &str| {
        let content = "Paragraph\n\n- Item\n\n# Head\n\n#shape(position={x=pt(9),y=pt(9),width=pt(99),height=pt(40)})[- Shape]";
        let (plan, warnings) = planned(&format!(
            "{declarations}\n\n#section(body=false)[{content}]"
        ));
        assert!(warnings.is_empty(), "{warnings:?}");
        let fragments = plan.pages[0]
            .lines
            .iter()
            .flat_map(|line| &line.line.fragments);
        fragments
            .filter(|fragment| !fragment.text.trim().is_empty())
            .map(|fragment| {
                let style = &fragment.style;
                (
                    fragment.text.trim().to_owned(),
                    style.measurement.size_points,
                    style.color.clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    let size = |looks: &[(String, f64, String)], text: &str| {
        looks
            .iter()
            .find(|(shown, ..)| shown == text)
            .unwrap_or_else(|| panic!("{text} in {looks:?}"))
            .1
    };
    let styled = looks("#style \"Normal\" (run={size=pt(22),color='#cc0000'})");
    assert!(
        styled
            .iter()
            .all(|(_, _, color)| color.eq_ignore_ascii_case("CC0000")),
        "{styled:?}"
    );
    let bare = looks("");
    for (text, stated, unstated) in [
        ("Paragraph", 22.0, 18.0),
        ("Item", 22.0, 18.0),
        ("Shape", 22.0, 18.0),
        ("Head", 36.0, 36.0),
    ] {
        assert_eq!(
            (size(&styled, text), size(&bare, text)),
            (stated, unstated),
            "{text}"
        );
    }
    assert_eq!(size(&looks("#document(default_size=pt(14))"), "Item"), 14.0);
}

#[test]
fn a_document_and_a_section_give_their_pages_a_background_and_a_layout() {
    let slots = "#box(slot='title')[A]#box(slot='left')[B]#box(slot='right')[C]";
    for source in [
        format!("#document(body=false,background='#eef5ea',layout='two_column')\n{slots}"),
        format!("#section(body=false,background='#eef5ea',layout='two_column')[{slots}]"),
    ] {
        let (plan, warnings) = planned(&source);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(text(&plan), [["A", "B", "C"]]);
        let word = mote::docx::emit(&mote::compile(&source).unwrap()).unwrap();
        assert!(part(&word, "word/header1.xml").contains("EEF5EA"));
    }
    assert!(mote::compile("#section(body=false)[#box(slot='title')[A]]").is_err());
}

/// A page break that ends a section makes no empty page where the next page is
/// begun by a section, or by the end of the section itself.
#[test]
fn a_page_break_at_the_end_of_a_section_makes_no_empty_page() {
    let count = |source: &str| planned(source).0.pages.len();
    for (source, pages) in [
        ("a\n\n+++\n\n#section(body=false)[b]", 2),
        ("a\n\n#break()\n\n#section[b]", 2),
        ("#section[a\n\n+++\n]\n\nb", 2),
        ("#section[a]\n\n+++\n\n#section[b]", 2),
        ("a\n\n+++\n\n+++\n\n#section[b]", 3),
        // What follows a section, and the end of a source, keep their page.
        ("#section[a]\n\n+++\n\nb", 3),
        ("#document(body=false)\na\n\n+++\n", 2),
        // A section that continues a page begins on the one after the break.
        (
            "a\n\n+++\n\n#section(properties={start='continuous'})[b]",
            2,
        ),
    ] {
        assert_eq!(count(source), pages, "{source}");
    }
}

#[test]
fn the_background_of_a_section_lies_behind_its_text() {
    let source = "#document(background='#fdf6e3')\n#header[Head]\n#shape(position={x=pt(9),y=pt(9),width=pt(9),height=pt(9)},fill='#111111',wrap='behind')[]\n\nOne\n\n+++\n\nTwo\n\n#section(background='#1f3a5f')[Three]";
    let (plan, warnings) = planned(source);
    assert!(warnings.is_empty(), "{warnings:?}");
    let first = |page: &mote::layout::TextPage| match &page.operations[0] {
        PageOperation::Rectangle(paper) => (paper.width, paper.color.clone()),
        other => panic!("{other:?}"),
    };
    let backgrounds: Vec<_> = plan.pages.iter().map(first).collect();
    let width = plan.geometry.width;
    assert_eq!(
        backgrounds,
        [
            (width, "FDF6E3".into()),
            (width, "FDF6E3".into()),
            (width, "1F3A5F".into())
        ]
    );
    let word = mote::docx::emit(&mote::compile(source).unwrap()).unwrap();
    for (header, color) in [
        ("word/header1.xml", "FDF6E3"),
        ("word/header2.xml", "1F3A5F"),
    ] {
        let header = part(&word, header);
        assert!(
            header.contains(color) && header.contains("behindDoc=\"1\"") && header.contains("Head"),
            "{header}"
        );
    }
}

#[test]
fn notes_of_a_slide_belong_to_the_page_on_which_they_stand() {
    let source = "#document(body=false)\nOne\n\n#notes[First.\n\n- A\n- *B*]\n\n+++\n\nTwo\n\n+++\n\n#section(body=false)[#notes[Stated] Three #notes[Written]]";
    let document = mote::compile(source).unwrap();
    let (plan, warnings) = planned(source);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(text(&plan), [["One"], ["Two"], ["Three"]]);
    let slides = mote::pptx::emit(&document).unwrap();
    for (name, notes) in [
        ("ppt/notesSlides/notesSlide1.xml", &["First.", "A", "B"][..]),
        ("ppt/notesSlides/notesSlide2.xml", &["Stated", "Written"]),
    ] {
        let written = part(&slides, name);
        for note in notes {
            assert!(
                written.contains(&format!("<a:t>{note}</a:t>")),
                "{note} in {written}"
            );
        }
    }
    let resolver = FileAssetResolver::from_current_directory().unwrap();
    let word = mote::docx::emit_with_assets(&document, &resolver, None).unwrap();
    assert!(word.warnings.is_empty(), "{:?}", word.warnings);
}

#[test]
fn notes_belong_to_what_holds_them_and_are_never_printed() {
    let source = "One\n\n#notes[Of the document]\n\nTwo\n\n#section[Three #notes[Of the section]]\n\n#section(body=false)[#notes[Of the page] Four]";
    let document = mote::compile(source).unwrap();
    assert_eq!(document.notes.len(), 1);
    let counts: Vec<_> = document
        .sections
        .iter()
        .map(|section| section.notes.len())
        .collect();
    assert_eq!(counts, [0, 1, 0]);
    let (plan, warnings) = planned(source);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        text(&plan),
        [vec!["One", "Two"], vec!["Three"], vec!["Four"]]
    );
    let model: serde_json::Value =
        serde_json::from_str(&mote::json::to_json(&document).unwrap()).unwrap();
    assert!(model["notes"].to_string().contains("Of the document"));
    assert!(
        model["sections"][1]["notes"]
            .to_string()
            .contains("Of the section")
    );
    let slides = mote::pptx::emit(&document).unwrap();
    assert!(part(&slides, "ppt/notesSlides/notesSlide1.xml").contains("<a:t>Of the page</a:t>"));
}

/// A style serves the text of a document and its pages without a body alike, and no
/// output finds fault with what only one of them uses.
#[test]
fn a_style_for_the_text_raises_no_warning_on_the_other_pages() {
    let style = "#style \"Heading2\" (paragraph={keep_with_next=true})\n";
    for content in [
        "Text",
        "Text\n\n#section(body=false,background='#eeeeee')[Page]",
    ] {
        for background in ["", "#document(background='#fdf6e3')\n"] {
            let source = format!("{style}{background}{content}");
            assert!(
                planned(&source).1.is_empty(),
                "{source}: {:?}",
                planned(&source).1
            );
            let resolver = FileAssetResolver::from_current_directory().unwrap();
            let word =
                mote::docx::emit_with_assets(&mote::compile(&source).unwrap(), &resolver, None);
            assert!(word.unwrap().warnings.is_empty(), "{source}");
        }
    }
}

/// What needs a text to flow costs a page without a body a warning, and never the
/// page.
#[test]
fn content_that_needs_a_text_does_not_stop_a_page() {
    let content = "#label('head')\n# Head\n\nText#footnote[Note] and [^md], see #ref('head') or [above](#head) on \
                   #ref('head', kind='page'), #bookmark('b')[marked].\n\n#figure(numbering={enabled=true})[\n\
                   #table[#row[#cell[1#endnote[Note]]]]\n#caption[Caption]\n]\n\n#break(type='line')\n\n#break(type='column')\n\nEnd\n\n[^md]: Note";
    for declaration in [
        "#document(body=false)",
        "#document(body=false,page={size=\"16:9\"})",
    ] {
        let source = format!("{declaration}\n\n{content}");
        let (plan, warnings) = planned(&source);
        let shown = text(&plan).concat().join("|");
        for part in ["see Head or above on", "marked.", "1", "Caption", "End"] {
            assert!(shown.contains(part), "{part} in {shown}");
        }
        for lost in ["footnote", "endnote", "label", "ref", "bookmark", "figure"] {
            assert!(
                warnings.iter().any(|warning| warning.starts_with(lost)),
                "{lost} in {warnings:?}"
            );
        }
        let document = mote::compile(&source).unwrap();
        mote::docx::emit(&document).unwrap();
        mote::pptx::emit(&document).unwrap();
    }
}

#[test]
fn a_heading_stands_apart_from_the_text_below_it_unless_its_style_says_how_far() {
    let distance = |declarations: &str| {
        let source =
            format!("#document(body=false)\n{declarations}\n# Title\n\nText\n\n## Smaller\n\nMore");
        let (plan, _) = planned(&source);
        let baselines: Vec<_> = plan.pages[0]
            .text_lines()
            .map(|line| line.baseline)
            .collect();
        [baselines[1] - baselines[0], baselines[3] - baselines[2]]
    };
    let stated = |after: &str| {
        let style = |level| {
            format!("#style(name='Heading{level}',paragraph={{spacing={{after=pt({after})}}}})\n")
        };
        distance(&(style(1) + &style(2)))
    };
    let (usual, none, wide) = (distance(""), stated("0"), stated("20"));
    for index in 0..2 {
        assert!(
            (usual[index] - none[index] - 7.2).abs() < 0.6,
            "{usual:?} {none:?}"
        );
        assert!(
            (wide[index] - none[index] - 20.0).abs() < 0.6,
            "{wide:?} {none:?}"
        );
    }
}

#[test]
fn a_footer_stands_below_the_slots_of_every_layout() {
    for (layout, slot) in [
        ("title_and_content", "content"),
        ("two_column", "right"),
        ("comparison", "left"),
        ("image_and_caption", "caption"),
        ("chart_and_caption", "caption"),
    ] {
        for size in ["16:9", "4:3"] {
            let source = format!(
                "#document(body=false,page={{size='{size}'}})\n#footer[Footer]\n#section(layout='{layout}')[#box(slot='{slot}',vertical_alignment='bottom')[Last]]"
            );
            let (plan, warnings) = planned(&source);
            assert!(warnings.is_empty(), "{warnings:?}");
            let bottom = |text: &str| {
                let mut lines = plan.pages[0].text_lines();
                let line = lines
                    .find(|line| line.fragments[0].text.contains(text))
                    .unwrap();
                [line.baseline - line.height, line.baseline]
            };
            assert!(
                bottom("Last")[1] + 4.0 < bottom("Footer")[0],
                "{layout} {size}"
            );
        }
    }
}
