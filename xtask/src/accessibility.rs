//! Reads the structure of Mote's PDFs as a screen reader does, through an independent parser.
use crate::office;
use hayro::hayro_syntax::{
    Pdf,
    content::{TypedIter, ops::TypedInstruction},
    object::{Array, Dict, Name, Object, Stream, String as Text},
};
use mote::{render::PdfOptions, source::FileAssetResolver};
use std::collections::{BTreeMap, BTreeSet};

/// What the marks of a stream say, by their numbers, and what is wrong with the stream.
#[derive(Default)]
struct Marks {
    texts: BTreeMap<i32, String>,
    faults: Vec<String>,
}

/// A PDF as it is read aloud.
struct Reading {
    /// The elements, such as `P[text]`, in their order.
    outline: String,
    faults: Vec<String>,
    language: Option<String>,
    title: Option<String>,
    claims_accessibility: bool,
}

/// A string of a PDF is Latin text, or UTF-16 after its mark.
fn decoded(text: &Text) -> String {
    let bytes = text.as_bytes();
    let Some(units) = bytes.strip_prefix(&[0xFE, 0xFF]) else {
        return bytes.iter().map(|byte| *byte as char).collect();
    };
    let units: Vec<_> = units
        .chunks(2)
        .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
        .collect();
    String::from_utf16(&units).unwrap()
}

fn marks(content: &[u8]) -> Marks {
    let mut marks = Marks::default();
    // Each mark about what is painted: the number of an element, or that of nothing.
    let mut about: Vec<Option<i32>> = Vec::new();
    let mut saved = Vec::new();
    let mut operations = TypedIter::new(content);
    while let Some(operation) = operations.next() {
        match operation {
            TypedInstruction::BeginMarkedContent(_) => about.push(None),
            TypedInstruction::BeginMarkedContentWithProperties(begun) => {
                let Object::Dict(properties) = begun.1 else {
                    marks.faults.push("a mark without properties".into());
                    continue;
                };
                let number: Option<i32> = properties.get(b"MCID");
                if let Some(number) = number {
                    if about.iter().any(Option::is_some) {
                        marks
                            .faults
                            .push(format!("mark {number} stands within another"));
                    }
                    if marks.texts.insert(number, String::new()).is_some() {
                        marks.faults.push(format!("mark {number} is stated twice"));
                    }
                }
                if let Some(text) = properties.get::<Text>(b"ActualText")
                    && let Some(number) = about.iter().flatten().last()
                {
                    marks
                        .texts
                        .get_mut(number)
                        .unwrap()
                        .push_str(&decoded(&text));
                }
                about.push(number);
            }
            TypedInstruction::EndMarkedContent(_) => {
                if about.pop().is_none() {
                    marks
                        .faults
                        .push("a mark is ended that was not begun".into());
                }
            }
            TypedInstruction::ShowText(shown) if !about.is_empty() => {
                // A font that the file only names has Latin codes, and no text beside them.
                if let Some(number) = about.iter().flatten().last() {
                    let shown = decoded(shown.0).replace('\u{95}', "•");
                    marks.texts.get_mut(number).unwrap().push_str(&shown);
                }
            }
            TypedInstruction::SaveState(_) => saved.push(about.len()),
            TypedInstruction::RestoreState(_) => {
                if saved.pop() != Some(about.len()) {
                    marks
                        .faults
                        .push("a mark crosses a state of the page".into());
                }
            }
            TypedInstruction::ShowText(_)
            | TypedInstruction::ShowTexts(_)
            | TypedInstruction::FillPathNonZero(_)
            | TypedInstruction::FillPathEvenOdd(_)
            | TypedInstruction::StrokePath(_)
            | TypedInstruction::XObject(_)
                if about.is_empty() =>
            {
                marks
                    .faults
                    .push("something is painted without a mark".into());
            }
            _ => {}
        }
    }
    if !about.is_empty() {
        marks.faults.push("a mark is not ended".into());
    }
    marks
}

struct Reader<'pdf> {
    pages: BTreeMap<u32, Marks>,
    streams: BTreeMap<u32, Marks>,
    heard: BTreeSet<(u32, i32)>,
    faults: Vec<String>,
    parents: Vec<(i32, Object<'pdf>)>,
}

impl<'pdf> Reader<'pdf> {
    fn element(&mut self, element: &Dict<'pdf>) -> String {
        let role: Name = element.get(b"S").unwrap();
        let mut output = role.as_str().to_owned();
        if let Some(words) = element.get::<Text>(b"Alt") {
            output.push_str(&format!("({})", decoded(&words)));
        }
        for attributes in element
            .get::<Array>(b"A")
            .iter()
            .flat_map(|list| list.iter::<Dict>())
        {
            for name in ["ColSpan", "RowSpan"] {
                if let Some(count) = attributes.get::<i32>(name) {
                    output.push_str(&format!(" {name}={count}"));
                }
            }
            if let Some(numbering) = attributes.get::<Name>(b"ListNumbering") {
                output.push_str(&format!(" {}", numbering.as_str()));
            }
        }
        output.push('[');
        let children = element.get::<Array>(b"K");
        let children = children.iter().flat_map(|children| children.iter::<Dict>());
        for (index, child) in children.enumerate() {
            let kind = child.get::<Name>(b"Type").unwrap();
            let text = match kind.as_str() {
                "MCR" => self.content(&child),
                "OBJR" => {
                    let annotation: Dict = child.get(b"Obj").unwrap();
                    if annotation.get::<i32>(b"StructParent").is_none() {
                        self.faults
                            .push("an annotation does not state its element".into());
                    }
                    "@".into()
                }
                _ => {
                    if index > 0 && !output.ends_with(' ') {
                        output.push(' ');
                    }
                    self.element(&child)
                }
            };
            output.push_str(&text);
        }
        output.push(']');
        output
    }
    fn content(&mut self, reference: &Dict<'pdf>) -> String {
        let number: i32 = reference.get(b"MCID").unwrap();
        let (within, place) = match reference.get_ref(b"Stm") {
            Some(stream) => (&self.streams, stream.obj_number),
            None => (&self.pages, reference.get_ref(b"Pg").unwrap().obj_number),
        };
        let text = within
            .get(&place)
            .and_then(|marks| marks.texts.get(&number));
        let text = text.cloned();
        if !self.heard.insert((place, number)) {
            self.faults.push(format!("mark {number} is read twice"));
        }
        text.unwrap_or_else(|| {
            self.faults.push(format!("mark {number} does not exist"));
            String::new()
        })
    }
}

fn read(bytes: Vec<u8>) -> Reading {
    let pdf = Pdf::new(std::sync::Arc::new(bytes)).expect("a PDF that can be read");
    let catalog: Dict = pdf.xref().get(pdf.xref().root_id()).unwrap();
    let mut reader = Reader {
        pages: BTreeMap::new(),
        streams: BTreeMap::new(),
        heard: BTreeSet::new(),
        faults: Vec::new(),
        parents: Vec::new(),
    };
    for page in pdf.pages().iter() {
        let number = page.raw().obj_id().unwrap();
        let found = marks(page.page_stream().unwrap_or_default());
        reader.pages.insert(number.obj_number, found);
        let forms = page.raw().get::<Dict>(b"Resources");
        let forms = forms.and_then(|resources| resources.get::<Dict>(b"XObject"));
        for name in forms.iter().flat_map(|forms| forms.keys()) {
            let form: Stream = forms.as_ref().unwrap().get(name.clone()).unwrap();
            if form.dict().get::<Name>(b"Subtype").unwrap().as_str() == "Form" {
                let reference = forms.as_ref().unwrap().get_ref(name).unwrap();
                reader
                    .streams
                    .insert(reference.obj_number, marks(&form.decoded().unwrap()));
            }
        }
    }
    let root: Option<Dict> = catalog.get(b"StructTreeRoot");
    let outline = root.as_ref().map_or_else(String::new, |root| {
        let whole: Dict = root.get(b"K").unwrap();
        reader.element(&whole)
    });
    if let Some(root) = &root {
        let numbers: Array = root
            .get::<Dict>(b"ParentTree")
            .unwrap()
            .get(b"Nums")
            .unwrap();
        let mut numbers = numbers.flex_iter();
        while let Some(key) = numbers.next::<i32>() {
            reader
                .parents
                .push((key, numbers.next::<Object>().unwrap()));
        }
        let keys: Vec<_> = reader.parents.iter().map(|(key, _)| *key).collect();
        if keys != (0..keys.len() as i32).collect::<Vec<_>>() {
            reader
                .faults
                .push("the parents are not numbered in order".into());
        }
    }
    let mut faults = reader.faults;
    for (place, marks) in reader.pages.iter().chain(&reader.streams) {
        faults.extend(marks.faults.clone());
        for number in marks.texts.keys() {
            if !reader.heard.contains(&(*place, *number)) {
                faults.push(format!("mark {number} is never read"));
            }
        }
    }
    let metadata: Stream = catalog.get(b"Metadata").unwrap();
    let packet = metadata.decoded().unwrap();
    let information = pdf.metadata();
    Reading {
        outline,
        faults,
        language: catalog.get::<Text>(b"Lang").map(|text| decoded(&text)),
        title: information
            .title
            .as_ref()
            .map(|title| String::from_utf8_lossy(title).into_owned()),
        claims_accessibility: String::from_utf8_lossy(&packet).contains("<pdfuaid:part>1<"),
    }
}

fn exported(source: &str, embed_core_fonts: bool) -> Reading {
    let document = mote::compile(source).unwrap_or_else(|error| panic!("{error}"));
    let images = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../tests/fixtures/images/assets"
    );
    let resolver = FileAssetResolver::new(images).unwrap();
    let plan = mote::render::plan(&document, &resolver, None)
        .unwrap()
        .output;
    let options = PdfOptions { embed_core_fonts };
    let written = mote::render::paint_pdf_with_options(&plan, &options).unwrap();
    let reading = read(written.output);
    assert_eq!(reading.faults, Vec::<String>::new(), "{source}");
    reading
}

fn check(source: &str, expected: &str) {
    // A file of decoration alone has no structure.
    let expected = match expected {
        "" => String::new(),
        _ => format!("Document[{expected}]"),
    };
    assert_eq!(exported(source, false).outline, expected, "{source}");
}

#[test]
fn text_is_read_by_what_it_is() {
    check(
        "# One\n\nA *good* text.\n\n### Three\n\n> Said.\n\n```\nlet x\n```\n",
        "H1[One] P[A good text.] H3[Three] BlockQuote[Said.] Code[let x]",
    );
    check(
        "#header[Above]\n#footer[Page #page_number()]\n\nText\n\n---\n",
        "P[Text]",
    );
}

#[test]
fn a_list_holds_its_items_and_those_within_them() {
    let item = |label: &str, body: &str| format!("LI[Lbl[{label}] LBody[{body}]]");
    let inner = ["P[Two]", "P[Three]"]
        .map(|text| item("o ", text))
        .join(" ");
    let first = item("• ", &format!("P[One] L Disc[{inner}]"));
    check(
        "- One\n  - Two\n  - Three\n- Four\n",
        &format!("L Disc[{first} {}]", item("• ", "P[Four]")),
    );
    let numbers = [item("1.", "P[One]"), item("2.", "P[Two]")].join(" ");
    check("1. One\n2. Two\n", &format!("L Decimal[{numbers}]"));
    let boxes = [item("☒", "P[Done]"), item("☐", "P[Open]")].join(" ");
    check("- [x] Done\n- [ ] Open\n", &format!("L Disc[{boxes}]"));
}

#[test]
fn a_table_is_read_by_rows_and_its_first_row_heads_it() {
    check(
        "| A | B |\n| --- | --- |\n| c | d |\n",
        "Table[TR[TH[P[A]] TH[P[B]]] TR[TD[P[c]] TD[P[d]]]]",
    );
    // The cell that two rows share is painted last, and is read first.
    check(
        "#table[\n#row[#cell(rowspan = 2)[Tall] #cell[a]]\n#row[#cell[b]]\n#row[#cell(colspan = 2)[Wide]]\n]\n",
        "Table[TR[TD RowSpan=2[P[Tall]] TD[P[a]]] TR[TD[P[b]]] TR[TD ColSpan=2[P[Wide]]]]",
    );
}

#[test]
fn a_table_that_pages_divide_is_one_and_its_repeated_head_is_read_once() {
    let rows: String = (0..80).map(|row| format!("| {row} | x |\n")).collect();
    let reading = exported(&format!("| Number | B |\n| --- | --- |\n{rows}"), false);
    assert_eq!(reading.outline.matches("Table[").count(), 1);
    assert_eq!(reading.outline.matches("TR[").count(), 81);
    assert_eq!(reading.outline.matches("Number").count(), 1);
}

#[test]
fn a_paragraph_that_pages_divide_is_one() {
    let reading = exported(
        &"The quick brown fox jumps over the lazy dog. ".repeat(160),
        false,
    );
    assert_eq!(reading.outline.matches("P[").count(), 1);
}

#[test]
fn links_formulas_and_notes_stand_within_their_text() {
    check(
        "See [the site](https://example.com) now.\n",
        "P[See Link[the site@@] now.]",
    );
    let reading = exported("It is $x$ here#footnote[So it is.].\n", false);
    assert!(
        reading.outline.contains("Formula(𝑥)[𝑥"),
        "{}",
        reading.outline
    );
    assert!(
        reading.outline.ends_with("Note[P[1 So it is.]]]"),
        "{}",
        reading.outline
    );
}

#[test]
fn a_figure_says_what_it_shows_and_decoration_is_silent() {
    check(
        "#image(\"pattern.png\", alt = \"Stripes\")\n",
        "Figure(Stripes)[]",
    );
    check(
        "#shape(position = { width = pt(40), height = pt(40) }, kind = \"heart\")\n",
        "",
    );
    check(
        "#shape(position = { width = pt(40), height = pt(40) }, kind = \"heart\", name = \"Love\")\n",
        "Figure(Love)[]",
    );
    check(
        "#shape(position = { width = pt(90), height = pt(40) }, fill = \"#dbeafe\")[In it]\n",
        "P[In it]",
    );
    let reading = exported(
        "#chart(kind = \"column\", title = \"Sales\", data = { categories = { \"Q1\", \"Q2\" }, \
         series = { { name = \"North\", values = { 4, 7 } } } })\n",
        false,
    );
    let words = "Figure(column chart: Sales. North: Q1 4, Q2 7)[";
    assert!(reading.outline.contains(words), "{}", reading.outline);
}

#[test]
fn a_slide_is_read_as_its_objects_follow_each_other() {
    check(
        "#document(body = false)\n\n#box(position = { x = pt(40), y = pt(200), width = pt(300), height = pt(90) })[\n\
         ## Plan\n\n- One\n- Two\n]\n#box(position = { x = pt(40), y = pt(20), width = pt(300), height = pt(90) })[Above]\n",
        "H2[Plan] L Disc[LI[LBody[P[• One]]] LI[LBody[P[• Two]]]] P[Above]",
    );
}

#[test]
fn a_document_claims_to_be_accessible_only_if_it_is() {
    let whole = "#document(language = \"en-GB\")\n\n# Report\n\nText\n";
    let reading = exported(whole, true);
    assert_eq!(reading.language.as_deref(), Some("en-GB"));
    assert_eq!(reading.title.as_deref(), Some("Report"));
    assert!(reading.claims_accessibility);
    let titled = exported("#metadata(title = \"Annual\")\n\n# Report\n", true);
    assert_eq!(titled.title.as_deref(), Some("Annual"));
    // Neither a font, a language nor the words for a picture may be lacking, nor a title.
    assert!(!exported(whole, false).claims_accessibility);
    for source in [
        "# Report\n\nText\n".to_owned(),
        format!("{whole}\n#image(\"pattern.png\")\n"),
        "#document(language = \"en\")\n\nText\n".to_owned(),
    ] {
        assert!(!exported(&source, true).claims_accessibility, "{source}");
    }
}

/// All that the repository has of documents and slides is marked as the standard asks, and read
/// once.
#[test]
fn every_case_and_probe_has_a_sound_structure() {
    let subjects = office::subjects().unwrap();
    let subjects: Vec<_> = subjects.iter().map(|(_, subject)| subject).collect();
    let faults = office::in_parallel(&subjects, |subject| {
        let native = office::native(subject).unwrap();
        read(mote::render::paint_pdf(&native.plan).unwrap()).faults
    });
    for (subject, faults) in subjects.iter().zip(faults) {
        assert_eq!(faults, Vec::<String>::new(), "{}", subject.key);
    }
}
