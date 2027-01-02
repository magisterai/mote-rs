//! The text of a document that runs about shapes, pictures and tables. The places are those of
//! Word, which the probes `text-around-*` compare in full.
use mote::{
    layout::{DocumentTextPlan, LayoutMemory, PageOperation},
    render,
    source::FileAssetResolver,
};

const SENTENCE: &str = "The quick brown fox jumps over the lazy dog while the sun sets behind the hills and the river runs on. ";
/// The colour of the objects, by which a plan tells them from all else.
const COLOR: &str = "DBEAFE";

fn plan(source: &str) -> DocumentTextPlan {
    planned(source, &mut LayoutMemory::default())
}
fn planned(source: &str, memory: &mut LayoutMemory) -> DocumentTextPlan {
    let document = mote::compile(source).unwrap_or_else(|error| panic!("{error}\n{source}"));
    let resolver = FileAssetResolver::new("tests/fixtures/images/assets").unwrap();
    render::plan_with_memory(&document, &resolver, None, None, memory)
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
        .output
}
fn letter(content: &str) -> String {
    format!(
        "#document(default_font = \"Helvetica\", default_size = pt(11), page = {{ size = \"letter\" }})\n\n{content}"
    )
}
fn object(arguments: &str, [width, height]: [f64; 2], kind: &str) -> String {
    format!(
        "#group({arguments})[\n#shape(position = {{ x = pt(0), y = pt(0), width = pt({width}), height = pt({height}) }}, kind = \"{kind}\", fill = \"#{COLOR}\")\n]\n\n"
    )
}
/// The pieces of the lines of a page: the ends of each and the height of its baseline.
fn pieces(plan: &DocumentTextPlan, page: usize) -> Vec<[f64; 3]> {
    let mut pieces: Vec<[f64; 3]> = Vec::new();
    for placed in &plan.pages[page].lines {
        for fragment in placed
            .line
            .fragments
            .iter()
            .filter(|fragment| !fragment.text.trim().is_empty())
        {
            let end = fragment.x + fragment.width;
            match pieces.last_mut() {
                Some([_, last, height])
                    if *height == fragment.baseline && fragment.x - *last < 8.0 =>
                {
                    *last = end;
                }
                _ => pieces.push([fragment.x, end, fragment.baseline]),
            }
        }
    }
    pieces
}
fn words(plan: &DocumentTextPlan) -> String {
    let lines = plan.pages.iter().flat_map(|page| &page.lines);
    let fragments = lines.flat_map(|placed| &placed.line.fragments);
    let text: String = fragments
        .map(|fragment| format!("{} ", fragment.text))
        .collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// The edges of the objects of a page: left, top, right and bottom.
fn objects(plan: &DocumentTextPlan, page: usize) -> Vec<[f64; 4]> {
    let operations = plan.pages[page].operations.iter();
    operations
        .filter_map(|operation| match operation {
            PageOperation::Path(path)
                if path.fill.as_ref().is_some_and(|fill| fill.color == COLOR) =>
            {
                let edge = |axis: usize, choose: fn(f64, f64) -> f64| {
                    path.points
                        .iter()
                        .map(|point| point[axis])
                        .reduce(choose)
                        .unwrap()
                };
                Some([
                    edge(0, f64::min),
                    edge(1, f64::min),
                    edge(0, f64::max),
                    edge(1, f64::max),
                ])
            }
            _ => None,
        })
        .collect()
}
fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 0.3, "{found} for {expected}");
}

#[test]
fn a_text_runs_beside_an_object_and_whole_below_it() {
    for (side, start, room) in [
        ("right", 72.0, [72.0, 387.0]),
        ("left", 225.0, [225.0, 540.0]),
    ] {
        let arguments = format!("alignment = \"{side}\", wrap = \"square\"");
        let source = object(&arguments, [144.0, 40.0], "rectangle") + &SENTENCE.repeat(4);
        let plan = plan(&letter(&source));
        let pieces = pieces(&plan, 0);
        // Three lines meet the object, which a line of one point holds above the first.
        for piece in &pieces[..3] {
            near(piece[0], start);
            assert!(piece[1] <= room[1] + 0.05, "{piece:?}");
        }
        near(pieces[3][0], 72.0);
        assert!(pieces[3][1] > 500.0);
        let [left, top, right, _] = objects(&plan, 0)[0];
        near(top, 72.0);
        near(
            if side == "right" { right } else { left },
            if side == "right" { 540.0 } else { 72.0 },
        );
    }
}

#[test]
fn a_line_runs_on_behind_an_object_in_its_middle() {
    let source = object(
        "alignment = \"center\", wrap = \"square\"",
        [144.0, 30.0],
        "rectangle",
    );
    let pieces = pieces(&plan(&letter(&(source + &SENTENCE.repeat(3)))), 0);
    near(pieces[0][0], 72.0);
    near(pieces[1][0], 387.0);
    assert_eq!(pieces[0][2], pieces[1][2]);
}

#[test]
fn a_text_stops_above_an_object_and_goes_on_below_it() {
    let source = format!(
        "Above\n\n{}Below",
        object("wrap = \"top_and_bottom\"", [100.0, 60.0], "rectangle")
    );
    let plan = plan(&letter(&source));
    let [_, top, _, bottom] = objects(&plan, 0)[0];
    let tops: Vec<_> = plan.pages[0].lines.iter().map(|line| line.top).collect();
    assert!(tops[0] < top);
    // The paragraph that holds the object stands below it as well.
    near(
        tops[1] + plan.pages[0].lines[1].line.height,
        bottom + 1.0 + plan.pages[0].lines[0].line.height,
    );
}

#[test]
fn a_gap_is_filled_from_a_quarter_of_an_inch_if_the_word_fits() {
    let gap = |width: f64, text: &str| {
        let source = object("wrap = \"square\"", [459.0 - width, 40.0], "rectangle") + text;
        pieces(&plan(&letter(&source)), 0)
    };
    // "The" is 18.96 points wide, and "quick" 26.9.
    assert_eq!(gap(18.0, "The quick fox.").len(), 1);
    near(gap(19.0, "The quick fox.")[0][0], 521.0);
    assert_eq!(gap(19.0, "The quick fox.").len(), 2);
    assert_eq!(gap(27.0, "The quick fox.").len(), 3);
    // A letter that would fit is not set into a narrower gap.
    assert_eq!(gap(14.0, "A fox.").len(), 1);
    // A long word is never divided there.
    let pieces = gap(60.0, "A incomprehensibilities end.");
    near(pieces[0][0], 480.0);
    near(pieces[1][0], 72.0);
}

#[test]
fn a_text_follows_the_outline_of_an_object() {
    let source = object("wrap = \"tight\"", [140.0, 140.0], "ellipse") + &SENTENCE.repeat(9);
    let lines = pieces(&plan(&letter(&source)), 0);
    let starts: Vec<_> = lines.iter().take(9).map(|piece| piece[0]).collect();
    let widest = starts.iter().copied().fold(0.0, f64::max);
    // The middle of the circle reaches furthest, and its top and its foot least.
    near(widest, 72.0 + 140.0 + 9.0);
    assert!(
        starts[0] < widest - 5.0 && starts[8] < widest - 20.0,
        "{starts:?}"
    );
    assert!(starts[..5].is_sorted() && starts[5..].is_sorted_by(|first, second| first >= second));
}

#[test]
fn the_text_before_an_object_with_a_place_gives_way_as_well() {
    let fixed = format!(
        "#shape(position = {{ x = pt(300), y = pt(100), width = pt(160), height = pt(60) }}, fill = \"#{COLOR}\", wrap = \"square\")\n\n"
    );
    let source = letter(&format!("{}\n\n{fixed}{SENTENCE}", SENTENCE.repeat(8)));
    let plan = plan(&source);
    for [left, right, baseline] in pieces(&plan, 0) {
        if (102.0..160.0).contains(&baseline) {
            assert!(
                right <= 291.1 || left >= 468.9,
                "{left} to {right} at {baseline}"
            );
        }
    }
}

#[test]
fn a_table_beside_an_object_keeps_to_the_room_there() {
    let table = |width: f64| {
        let source = object("wrap = \"square\"", [150.0, 100.0], "rectangle")
            + &format!(
                "#table[ #row[ #cell(width = pt({width}))[Cell] #cell(width = pt({width}))[Two] ] ]\n"
            );
        pieces(&plan(&letter(&source)), 0)[0]
    };
    near(table(154.0)[0], 237.25);
    // One that is wider than the room stands below.
    near(table(155.0)[0], 78.25);
    assert!(table(155.0)[2] > 172.0);
}

#[test]
fn a_text_runs_about_a_table() {
    let source = format!(
        "#table(alignment = \"right\", wrap = \"square\")[ #row[ #cell(width = pt(80))[One] ] #row[ #cell[Two] ] ]\n\n{}",
        SENTENCE.repeat(4)
    );
    let pieces = pieces(&plan(&letter(&source)), 0);
    let text: Vec<_> = pieces.iter().filter(|piece| piece[0] < 100.0).collect();
    assert!(text[0][1] < 452.0 && text[1][1] < 452.0);
    assert!(text[4][1] > 470.0);
}

#[test]
fn shading_and_borders_leave_an_object_free() {
    let source = object(
        "alignment = \"center\", wrap = \"square\"",
        [150.0, 110.0],
        "rectangle",
    ) + &format!(
        "#paragraph(fill = \"#FDE68A\", border = {{ all = {{ width = pt(1), color = \"#cc3333\" }} }})[{}]\n",
        SENTENCE.repeat(2)
    );
    let plan = plan(&letter(&source));
    let [left, _, right, bottom] = objects(&plan, 0)[0];
    for operation in &plan.pages[0].operations {
        let ends = match operation {
            PageOperation::Rectangle(area) if area.color == "FDE68A" => {
                [area.x, area.x + area.width, area.top]
            }
            PageOperation::Rule(rule) if rule.start[1] == rule.end[1] => {
                [rule.start[0], rule.end[0], rule.start[1]]
            }
            _ => continue,
        };
        let is_beside = ends[1] < left || ends[0] > right || ends[2] >= bottom;
        assert!(is_beside, "{ends:?} with the object from {left} to {right}");
    }
}

#[test]
fn a_picture_that_is_cut_goes_with_its_outline() {
    let source = |arguments: &str| {
        format!(
            "#image(\"pattern.png\", width = pt(120), height = pt(80), kind = \"ellipse\"{arguments})\n"
        )
    };
    let shown = |source: &str| {
        let plan = plan(&letter(source));
        let mut operations = plan.pages[0].operations.iter();
        let image = operations.find_map(|operation| match operation {
            PageOperation::Image(image) => Some(image),
            _ => None,
        });
        let image = image.unwrap();
        let left = image.contours[0].iter().map(|[x, _]| *x);
        (image.clip, left.fold(f64::INFINITY, f64::min))
    };
    let (clip, left) = shown(&source(", alignment = \"right\", wrap = \"tight\""));
    near(clip[0], 420.0);
    near(left, 420.0);
    assert_eq!(clip, shown(&source(", alignment = \"right\"")).0);
}

#[test]
fn an_object_keeps_its_distance_from_its_paragraph() {
    let text = SENTENCE.repeat(6);
    let of = |position: &str| {
        format!(
            "#shape(position = {{ width = pt(100), height = pt(50), {position} }}, fill = \"#{COLOR}\", wrap = \"square\")"
        )
    };
    let shape = of("x = pt(120), y = pt(40), anchor = \"paragraph\"");
    let higher = plan(&letter(&format!("{shape}\n\n{text}")));
    let [left, top, ..] = objects(&higher, 0)[0];
    near(left, 72.0 + 120.0);
    near(top, 72.0 + 40.0);
    // The paragraph goes down, and the object with it. One upon the page stays.
    let lower = plan(&letter(&format!("One.\n\nTwo.\n\n{shape}\n\n{text}")));
    let way = objects(&lower, 0)[0][1] - top;
    let first = |plan: &DocumentTextPlan, word: &str| {
        let lines = plan.pages[0].lines.iter();
        let mut starts = lines.filter(|placed| placed.line.fragments[0].text.starts_with(word));
        starts.next().unwrap().top
    };
    near(way, first(&lower, "The") - first(&higher, "The"));
    assert!(way > 20.0, "{way}");
    let fixed = of("x = pt(192), y = pt(112)");
    let fixed = plan(&letter(&format!("One.\n\nTwo.\n\n{fixed}\n\n{text}")));
    near(objects(&fixed, 0)[0][1], 112.0);
    // The first two lines are whole, and the next are parted.
    let parted = pieces(&higher, 0);
    assert!(
        parted[0][1] > 480.0 && parted[2][1] < 192.0 - 8.0,
        "{parted:?}"
    );
}

#[test]
fn an_object_that_moves_with_the_text_is_kept_on_its_page() {
    let at = |x: f64, y: f64, wrap: &str, lead: usize| {
        let text = SENTENCE.repeat(lead);
        let shape = format!(
            "#shape(position = {{ x = pt({x}), y = pt({y}), width = pt(120), height = pt(70), anchor = \"paragraph\" }}, fill = \"#{COLOR}\", wrap = \"{wrap}\")"
        );
        let plan = plan(&letter(&format!(
            "{text}\n\n{shape}\n\n{}",
            SENTENCE.repeat(3)
        )));
        let found =
            (0..plan.pages.len()).find_map(|page| Some((page, *objects(&plan, page).first()?)));
        let (page, [left, top, ..]) = found.unwrap();
        (page, left, top)
    };
    // A letter is 612 points wide, and its text ends at 720.
    assert_eq!(at(450.0, 20.0, "square", 2).1, 612.0 - 120.0);
    assert_eq!(at(-100.0, 20.0, "square", 2).1, 0.0);
    assert_eq!(at(450.0, 20.0, "in_front", 2).1, 72.0 + 450.0);
    assert_eq!(
        at(150.0, 140.0, "square", 33),
        (0, 72.0 + 150.0, 720.0 - 70.0)
    );
    assert_eq!(at(150.0, -400.0, "square", 2), (0, 72.0 + 150.0, 72.0));
    // It is not moved above its paragraph, but both go to the next page.
    let (page, _, top) = at(150.0, 10.0, "square", 37);
    assert_eq!((page, top), (1, 72.0 + 10.0));
}

#[test]
fn a_picture_and_a_table_keep_their_distance_as_well() {
    let place = "position = { x = pt(60), y = pt(30), anchor = \"paragraph\" }, wrap = \"square\"";
    for source in [
        format!("#image(\"pattern.png\", width = pt(80), height = pt(40), {place})"),
        format!("#table(width = pt(80), {place})[ #row[ #cell[#span(color = \"#{COLOR}\")[A]] ] ]"),
    ] {
        let plan = plan(&letter(&format!("{source}\n\n{}", SENTENCE.repeat(4))));
        let parted = pieces(&plan, 0);
        let beside = |piece: &&[f64; 3]| piece[0] > 72.0 + 60.0 + 80.0;
        assert!(
            parted.iter().filter(beside).count() >= 2,
            "{source}: {parted:?}"
        );
        assert!(parted[0][1] > 480.0, "{source}: {parted:?}");
    }
}

#[test]
fn an_anchor_needs_a_place_and_the_text_of_a_document() {
    for source in [
        "#shape(position = { width = pt(9), height = pt(9), anchor = \"paragraph\" })",
        "#image(\"pattern.png\", position = { x = pt(1), anchor = \"margin\" })",
        "#table(position = { x = pt(1), width = pt(9) })[ #row[ #cell[A] ] ]",
    ] {
        assert!(mote::compile(source).is_err(), "{source}");
    }
    let kept = "#shape(position = { x = pt(9), y = pt(9), width = pt(9), height = pt(9), anchor = \"paragraph\" })";
    let told = |source: &str| {
        let document = mote::compile(source).unwrap();
        let resolver = FileAssetResolver::new(".").unwrap();
        let warnings = render::plan(&document, &resolver, None).unwrap().warnings;
        warnings
            .iter()
            .any(|warning| warning.contains("position.anchor has no effect here"))
    };
    assert!(!told(&format!("{kept}\n\nText")));
    assert!(told(&format!("#document(body = false)\n\n{kept}")));
    assert!(told(&format!("#table[ #row[ #cell[{kept}] ] ]")));
}

#[test]
fn a_wrap_that_has_no_effect_is_told() {
    for source in [
        "#table[ #row[ #cell[#shape(position = { width = pt(9), height = pt(9) }, wrap = \"square\")] ] ]",
        "#header[#shape(position = { width = pt(9), height = pt(9) }, wrap = \"tight\")]\n\nText",
        "#document(body = false)\n\n#shape(position = { x = pt(9), y = pt(9), width = pt(9), height = pt(9) }, wrap = \"square\")",
    ] {
        let document = mote::compile(source).unwrap();
        let resolver = FileAssetResolver::new(".").unwrap();
        let warnings = render::plan(&document, &resolver, None).unwrap().warnings;
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("wrap has no effect here")),
            "{warnings:?}"
        );
    }
    for source in [
        "#table(wrap = \"square\")[ #row[ #cell[A] ] ]\n\nText",
        "#image(\"pattern.png\", wrap = \"square\")\n\nText",
        "#group(wrap = \"tight\")[#shape(position = { width = pt(9), height = pt(9) })]\n\nText",
    ] {
        let warnings = plan(source).warnings;
        let told = warnings.iter().find(|warning| warning.contains("wrap"));
        assert!(told.is_none(), "{told:?}");
    }
    for source in [
        "#line(from = { x = pt(0), y = pt(0) }, to = { x = pt(9), y = pt(9) }, wrap = \"square\")",
        "#table(wrap = \"tight\")[ #row[ #cell[A] ] ]",
        "#shape(position = { width = pt(9), height = pt(9) }, wrap = \"through\")",
    ] {
        assert!(mote::compile(source).is_err(), "{source}");
    }
}

/// Numbers that are the same in each run.
struct Numbers(u64);
impl Numbers {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % limit
    }
    fn one<'item>(&mut self, items: &[&'item str]) -> &'item str {
        items[self.below(items.len() as u64) as usize]
    }
}

fn document(numbers: &mut Numbers) -> String {
    let mut source = format!(
        "#document(default_font = \"Helvetica\", default_size = pt({}), page = {{ size = \"{}\" }}, columns = {{ count = {}, gap = pt(20) }})\n\n",
        numbers.below(7) + 8,
        numbers.one(&["letter", "a4"]),
        numbers.below(3) / 2 + 1,
    );
    let mut word = 0;
    let mut text = |numbers: &mut Numbers, most: u64| {
        let count = numbers.below(most) + 1;
        let words = (0..count).map(|_| {
            word += 1;
            format!("w{word}{}", "x".repeat(numbers.below(9) as usize))
        });
        words.collect::<Vec<_>>().join(" ")
    };
    for _ in 0..numbers.below(12) + 3 {
        let size = [numbers.below(260) + 2, numbers.below(220) + 2];
        let wrap = numbers.one(&["square", "square", "tight", "top_and_bottom"]);
        let kind = numbers.one(&["rectangle", "ellipse", "diamond", "triangle", "cloud"]);
        let side = numbers.one(&["left", "center", "right"]);
        let turned = numbers.one(&["", "", ", rotation = 30", ", rotation = 80"]);
        let size_of = format!("width = pt({}), height = pt({})", size[0], size[1]);
        source += &match numbers.below(16) {
            0..=3 => format!(
                "#group(alignment = \"{side}\", wrap = \"{wrap}\"{turned})[\n#shape(position = {{ x = pt(0), y = pt(0), {size_of} }}, kind = \"{kind}\", fill = \"#{COLOR}\")\n]"
            ),
            4 => format!(
                "#shape(position = {{ x = pt({}), y = pt({}), {size_of} }}, kind = \"{kind}\", fill = \"#{COLOR}\", wrap = \"{wrap}\"{turned})",
                numbers.below(400),
                numbers.below(600)
            ),
            5 => format!(
                "- {}\n  - {}\n- {}",
                text(numbers, 30),
                text(numbers, 30),
                text(numbers, 9)
            ),
            6 => format!("## {}", text(numbers, 5)),
            7 => format!(
                "#table[ #row[ #cell[{}] #cell[{}] ] ]",
                text(numbers, 4),
                text(numbers, 4)
            ),
            8 => format!(
                "#paragraph(alignment = \"{}\", fill = \"#FDE68A\", indent = {{ left = pt({}), first_line = pt(12) }})[{}]",
                numbers.one(&["justify", "center", "right"]),
                numbers.below(60),
                text(numbers, 90)
            ),
            9 => "+++".into(),
            10 | 11 => format!(
                "#shape(position = {{ x = pt({}), y = pt({}), {size_of}, anchor = \"paragraph\" }}, kind = \"{kind}\", fill = \"#{COLOR}\", wrap = \"{wrap}\"{turned})",
                numbers.below(300),
                numbers.below(230) as i64 - 80
            ),
            12 => format!("{}\\\n{}", text(numbers, 20), text(numbers, 20)),
            _ => text(numbers, 160),
        };
        source += "\n\n";
    }
    source
}

#[test]
fn no_word_is_lost_or_lies_upon_an_object_in_any_document() {
    let mut numbers = Numbers(7);
    for round in 0..400 {
        let source = document(&mut numbers);
        let plan = plan(&source);
        let unstable = plan
            .warnings
            .iter()
            .any(|warning| warning.contains("did not stabilize"));
        assert!(!unstable, "round {round} does not settle:\n{source}");
        // The words bear numbers, and stand in their order.
        let text = words(&plan);
        let order: Vec<u32> = text
            .split(|sign: char| !sign.is_alphanumeric())
            .filter_map(|word| word.strip_prefix('w')?.trim_end_matches('x').parse().ok())
            .collect();
        let count = source.split(|sign: char| !sign.is_alphanumeric());
        let count = count.filter(|word| {
            word.strip_prefix('w')
                .is_some_and(|rest| rest.starts_with(|sign: char| sign.is_ascii_digit()))
        });
        assert_eq!(
            order.len(),
            count.count(),
            "round {round}:\n{source}\n{text}"
        );
        let disorder = order.windows(2).find(|pair| pair[0] > pair[1]);
        assert!(
            disorder.is_none(),
            "round {round}: {disorder:?}\n{source}\n{text}"
        );
        if source.contains("tight") || source.contains("rotation") {
            continue;
        }
        for page in 0..plan.pages.len() {
            for [left, top, right, bottom] in objects(&plan, page) {
                for [start, end, baseline] in pieces(&plan, page) {
                    let is_beside = end <= left + 0.5 || start >= right - 0.5;
                    let is_apart = baseline <= top + 0.5 || baseline - 4.0 >= bottom;
                    assert!(
                        is_beside || is_apart,
                        "round {round}, page {page}: {start} to {end} at {baseline} upon {left}, {top}, {right}, {bottom}\n{source}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_document_that_is_edited_is_laid_out_as_a_new_one() {
    let mut numbers = Numbers(11);
    for round in 0..60 {
        let mut memory = LayoutMemory::default();
        let mut source = document(&mut numbers);
        for _ in 0..4 {
            let kept = planned(&source, &mut memory);
            assert!(
                kept.pages == plan(&source).pages,
                "round {round}:\n{source}"
            );
            // A word comes in front of one of the texts.
            let is_word = |place: &usize| source.as_bytes()[place + 2].is_ascii_digit();
            let places = source.match_indices(" w").map(|(place, _)| place);
            let places: Vec<_> = places.filter(is_word).collect();
            if places.is_empty() {
                break;
            }
            let place = places[numbers.below(places.len() as u64) as usize];
            source.insert_str(place, " more");
        }
    }
}
