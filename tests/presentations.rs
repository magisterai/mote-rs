use mote::{
    evaluation::EvaluationOptions,
    model::{Content, ElementKind},
    source::FileAssetResolver,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

fn normalize_numbers(value: &mut Value) {
    match value {
        Value::Number(number) => {
            *number = serde_json::Number::from_f64(number.as_f64().unwrap()).unwrap()
        }
        Value::Array(values) => values.iter_mut().for_each(normalize_numbers),
        Value::Object(fields) => fields.values_mut().for_each(normalize_numbers),
        _ => {}
    }
}

#[test]
fn presentation_declarations_slides_and_boxes_match_captured_models() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/presentations");
    let resolver = FileAssetResolver::new(&root).unwrap();
    for case in ["basics", "properties", "merging", "content", "lua"] {
        let path = root.join(format!("{case}.mote"));
        let source = fs::read_to_string(&path).unwrap();
        let folder = root.join("captured").join(case);
        let manifest: Value =
            serde_json::from_slice(&fs::read(folder.join("capture.json")).unwrap()).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(source.as_bytes())),
            manifest["source_sha256"]
        );
        let expected = fs::read(folder.join("model.json")).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(&expected)),
            manifest["model_sha256"]
        );
        let document = mote::compile_with_options(
            &source,
            EvaluationOptions {
                enable_lua: true,
                asset_resolver: Some(&resolver),
                source_name: Some(path.as_os_str()),
                ..Default::default()
            },
        )
        .unwrap();
        let mut actual: Value =
            serde_json::from_str(&mote::json::to_json(&document).unwrap()).unwrap();
        let mut expected: Value = serde_json::from_slice(&expected).unwrap();
        normalize_numbers(&mut actual);
        normalize_numbers(&mut expected);
        assert_eq!(actual, expected, "{case}");
        let slides = mote::docx::emit_with_assets(&document, &resolver, None).unwrap();
        let pages = mote::render::plan_with_layout(
            &document,
            &resolver,
            None,
            mote::render::LayoutMode::Document,
        )
        .unwrap();
        for warnings in [slides.warnings, pages.warnings] {
            assert!(
                warnings.iter().any(|warning| warning.contains("left out")),
                "{case}: a document leaves out the slides: {warnings:?}"
            );
        }
    }
}

#[test]
fn presentation_signatures_and_content_boundaries_are_explicit() {
    for source in [
        "#presentation('wide')",
        "#presentation()[Body]",
        "#presentation(size='a4')",
        "#presentation(size={width=-1})",
        "#presentation(width=-1)",
        "#presentation(theme=true)",
        "#presentation(background={fit='tile'})",
        "#presentation(footer=1)",
        "#presentation(width=true,properties={width=1})",
        "#slide",
        "#slide(notes=3)[Text]",
        "#box(position={width=1,height=1})",
        "#box[Text]",
        "#box(position={width=1})[Text]",
        "#box(position={width=1,height=1},alignment='middle')[Text]",
        "#box(position={width=1,height=1},text={fit='expand'})[Text]",
        "#slide[Text #shape(position={width=1,height=1})]",
        "#slide[Text #line(from={x=1,y=1},to={x=2,y=2})]",
        "#slide(layout='title')[Text]",
        "#box(slot='title')[Text]",
    ] {
        assert!(mote::compile(source).is_err(), "{source}");
    }
    assert!(
        mote::compile("#box(position={width=1,height=1})[Text #image(src='image.png')]").is_ok(),
        "a box holds text and an image together"
    );
    let document = mote::compile("#slide[] #slide[#box(position={width=1,height=1})[]]").unwrap();
    assert_eq!(document.warnings.len(), 2);
    let plain = mote::compile("#presentation()Plain text.").unwrap();
    assert!(plain.presentation.declared && plain.presentation.properties.is_empty());
    assert_eq!(
        plain.content.len(),
        1,
        "the text is no body of the declaration"
    );
}

#[test]
fn a_declaration_without_arguments_declares_a_presentation() {
    let resolver = FileAssetResolver::new(".").unwrap();
    let deck = "# One\n\nText.\n\n# Two\n\n#slide[Three]";
    for declaration in ["#presentation()", "#presentation(size='wide')"] {
        let document = mote::compile(&format!("{declaration}\n{deck}")).unwrap();
        let planned = mote::render::plan(&document, &resolver, None)
            .unwrap()
            .output;
        assert_eq!(planned.pages.len(), 3, "{declaration}");
        assert_eq!(
            (planned.geometry.width, planned.geometry.height),
            (960.0, 540.0),
            "{declaration}"
        );
        let model: Value = serde_json::from_str(&mote::json::to_json(&document).unwrap()).unwrap();
        assert!(model.get("presentation").is_some(), "{declaration}");
    }
}

#[test]
fn a_source_states_or_implies_its_layout() {
    use mote::render::LayoutMode::{self, Document, Presentation};
    for (source, layout) in [
        ("Text", Some(Document)),
        ("Text\n\n#slide[Text]", None),
        ("#presentation()\nText", Some(Presentation)),
        ("#document(layout='presentation')\nText", Some(Presentation)),
        (
            "#document(layout='document')\n#presentation()\n#slide[Text]",
            Some(Document),
        ),
        (
            "#document(layout='document')\n#document(layout='presentation')",
            Some(Presentation),
        ),
    ] {
        let document = mote::compile(source).unwrap();
        assert_eq!(LayoutMode::of(&document), layout, "{source}");
        let resolver = FileAssetResolver::new(".").unwrap();
        let widths = [(Document, 612.0), (Presentation, 960.0)];
        for (mode, width) in widths {
            let planned = mote::render::plan_with_layout(&document, &resolver, None, mode).unwrap();
            assert_eq!(planned.output.geometry.width, width, "{source}: {mode:?}");
        }
        let planned = mote::render::plan(&document, &resolver, None);
        match layout {
            Some(layout) => {
                let width = widths
                    .into_iter()
                    .find(|(mode, _)| *mode == layout)
                    .unwrap()
                    .1;
                let planned = planned.unwrap();
                assert_eq!(planned.output.geometry.width, width, "{source}");
                let is_unknown = |warning: &String| warning.contains("document.layout");
                assert!(!planned.warnings.iter().any(is_unknown), "{source}");
            }
            None => {
                let error = planned.unwrap_err().to_string();
                for remedy in ["--layout", "#document(layout", "#presentation()"] {
                    assert!(error.contains(remedy), "{error}");
                }
            }
        }
    }
    assert!(mote::compile("#document(layout='slides')").is_err());
}

/// The text of a stated document forms no slides beside explicit ones.
#[test]
fn a_presentation_leaves_out_the_text_of_a_stated_document() {
    const SLIDES: &str = "#slide[One]\n\n@\n\n#slide[Two]";
    const OMISSION: &str = "the text of the document is left out of the presentation";
    let resolver = FileAssetResolver::new(".").unwrap();
    let pages = |document| {
        let mode = mote::render::LayoutMode::Presentation;
        let planned = mote::render::plan_with_layout(document, &resolver, None, mode).unwrap();
        let package = mote::pptx::emit_with_warnings(document).unwrap();
        assert_eq!(planned.warnings, package.warnings);
        (planned.output.pages, package.bytes, package.warnings)
    };
    let stated = "#document(layout='document',margin={top=inch(2)})\n";
    let text = "# Report\n\nText.[^1]\n\n[^1]: A note.";
    let mixed = mote::compile(&format!("{stated}{}", SLIDES.replace('@', text))).unwrap();
    let alone = mote::compile(&SLIDES.replace('@', "")).unwrap();
    let (mixed, alone) = (pages(&mixed), pages(&alone));
    assert_eq!((mixed.0, mixed.1), (alone.0, alone.1));
    assert_eq!((mixed.2, alone.2), (vec![OMISSION.to_owned()], vec![]));
    // Without explicit slides the text is all that there is to show.
    let text = mote::compile(&format!("{stated}# One\n\n# Two")).unwrap();
    let (slides, _, warnings) = pages(&text);
    assert_eq!((slides.len(), warnings.len()), (2, 0));
}

/// The document of a source is what remains when its slides are deleted.
#[test]
fn a_document_disregards_the_deck_of_its_source() {
    const SLIDE: &str = "#slide[#box(position={width=inch(4),height=inch(1)})[\
                         #image(src='absent.png')]]";
    let resolver = FileAssetResolver::new(".").unwrap();
    for source in [
        "# Report\n\nText.[^1]\n\n@\n\nMore.\n\n[^1]: A note.",
        "@\n\n# Report\n\n@",
        "#section[\nText.\n\n@\n\nMore.\n]",
        "- One\n\n@\n\n- Two",
        "@",
    ] {
        let mixed = format!("#presentation(size='wide')\n{}", source.replace('@', SLIDE));
        let mixed = mote::compile(&mixed).unwrap();
        let alone = mote::compile(&source.replace('@', "")).unwrap();
        let count = source.matches('@').count();
        let omission = match count {
            1 => "1 slide is left out of the document".to_owned(),
            _ => format!("{count} slides are left out of the document"),
        };
        let emit = |document| mote::docx::emit_with_assets(document, &resolver, None).unwrap();
        assert_eq!(emit(&mixed).bytes, emit(&alone).bytes, "{source}");
        assert_eq!(emit(&mixed).warnings, [omission.as_str()], "{source}");
        let plan = |document| {
            let mode = mote::render::LayoutMode::Document;
            mote::render::plan_with_layout(document, &resolver, None, mode).unwrap()
        };
        assert_eq!(plan(&mixed).output, plan(&alone).output, "{source}");
        assert_eq!(plan(&mixed).warnings, [omission.as_str()], "{source}");
    }
}

#[test]
fn groups_hold_positioned_objects_and_nothing_else() {
    let document = mote::compile(
        "#slide[#group(name=7)[\
         #shape(position={width=pt(40),height=pt(20)})\
         #group[#line(from={x=pt(0),y=pt(0)},to={x=pt(10),y=pt(10)})]\
         #box(position={width=pt(40),height=pt(20)})[Text]]]",
    )
    .unwrap();
    let Content::Element(slide) = &document.content[0] else {
        panic!("a slide is an element");
    };
    let [Content::Element(group)] = slide.children.as_slice() else {
        panic!("the slide holds one group");
    };
    assert_eq!(group.kind, ElementKind::Group);
    assert!(group.is_block());
    assert_eq!(group.attributes["name"].to_text(), "7");
    let kinds: Vec<_> = group
        .children
        .iter()
        .map(|child| match child {
            Content::Element(element) => element.kind,
            Content::Text(_) => panic!("a group holds elements only"),
        })
        .collect();
    assert_eq!(
        kinds,
        [ElementKind::Shape, ElementKind::Group, ElementKind::Box]
    );

    let document = mote::compile(
        "#slide[\n#group[\n#box(position={width=pt(200),height=pt(200)})[\n\
         ## Heading\n\nA paragraph.\n\n- first\n- second\n\n> A quotation.\n]\n]\n]",
    )
    .unwrap();
    let Content::Element(slide) = &document.content[0] else {
        panic!("a slide is an element");
    };
    let [Content::Element(group)] = slide.children.as_slice() else {
        panic!("the slide holds one group");
    };
    let [Content::Element(text_box)] = group.children.as_slice() else {
        panic!("the group holds one box");
    };
    let blocks: Vec<_> = text_box
        .children
        .iter()
        .filter_map(|child| match child {
            Content::Element(element) => Some(element.kind),
            Content::Text(_) => None,
        })
        .collect();
    assert_eq!(
        blocks,
        [
            ElementKind::Heading,
            ElementKind::Paragraph,
            ElementKind::List,
            ElementKind::Blockquote
        ]
    );

    for (source, message) in [
        (
            "#slide[#group[#paragraph[Text]]]",
            "group accepts only boxes, shapes, lines and groups; text belongs in a box or a shape",
        ),
        (
            "#slide[#group[Loose text]]",
            "group accepts only boxes, shapes, lines and groups; text belongs in a box or a shape",
        ),
        (
            "#slide(layout='title')[#group[#box(slot='title')[Title]]]",
            "group cannot contain a box assigned to a layout slot",
        ),
        (
            "#slide[#group('Card')[#shape(position={width=pt(4),height=pt(4)})]]",
            "unexpected positional argument",
        ),
        (
            "#slide[Loose text.#group[#shape(position={width=pt(4),height=pt(4)})]]",
            "slide cannot mix positioned objects and loose content",
        ),
    ] {
        let error = mote::compile(source).unwrap_err().to_string();
        assert!(error.contains(message), "{source}: {error}");
    }
}

#[test]
fn effects_times_and_displacements_are_normalized_and_checked() {
    let source = "#presentation(render_at=1.5)\
         #slide(duration=4)[\
         #shape(position={width=pt(40),height=pt(20)},animate={\
         {effect='fade_in'},\
         {effect='move',by={x=pt(30)},start=1,duration=2,easing='ease_in_out'}})[At #time]\
         #group(position={x=pt(5),y=pt(-5)},rotation='15deg',animate={effect='rotate',by=90})[\
         #line(from={x=pt(0),y=pt(0)},to={x=pt(10),y=pt(10)},animate={effect='disappear',start=2})]]";
    let document = mote::compile(source).unwrap();
    assert_eq!(document.time, Some(1.5));
    let mut model: Value = serde_json::from_str(&mote::json::to_json(&document).unwrap()).unwrap();
    normalize_numbers(&mut model);
    assert_eq!(model["presentation"]["properties"]["render_at"], 1.5);
    let slide = &model["content"][0];
    assert_eq!(slide["attributes"]["duration"], 4.0);
    let shape = &slide["children"][0];
    assert_eq!(
        shape["attributes"]["animate"],
        serde_json::json!([
            {"effect": "fade_in"},
            {
                "effect": "move",
                "by": {"x": {"text": "30pt", "unit": "pt", "value": 30.0}},
                "start": 1.0,
                "duration": 2.0,
                "easing": "ease_in_out"
            }
        ])
    );
    assert_eq!(shape["children"][0]["children"][1]["text"], "1.5");
    let group = &slide["children"][1];
    assert_eq!(group["attributes"]["rotation"], 15.0);
    assert_eq!(group["attributes"]["position"]["y"]["value"], -5.0);
    assert_eq!(
        group["attributes"]["animate"],
        serde_json::json!([{"effect": "rotate", "by": 90.0}])
    );
    assert_eq!(
        group["children"][0]["attributes"]["animate"],
        serde_json::json!([{"effect": "disappear", "start": 2.0}])
    );

    let timed = |source: &str, time| {
        let document = mote::compile_with_options(
            source,
            EvaluationOptions {
                time,
                ..Default::default()
            },
        )
        .unwrap();
        (document.time, mote::json::to_json(&document).unwrap())
    };
    let (time, model) = timed(source, Some(3.0));
    assert_eq!(time, Some(3.0));
    assert!(model.contains(r#""text": "3""#), "{model}");
    let (time, model) = timed("The time is #time.", None);
    assert_eq!(time, None);
    assert!(model.contains(r#""text": "0""#), "{model}");
    assert!(
        !timed("The time is #time.", Some(2.0))
            .1
            .contains("presentation")
    );
    assert_eq!(timed("#presentation(render_at=0)", None).0, Some(0.0));
    assert_eq!(timed("#presentation(render_at=.5)", None).0, Some(0.5));

    let object = |arguments: &str| {
        format!("#slide[#shape(position={{width=pt(4),height=pt(4)}},{arguments})]")
    };
    for (source, message) in [
        (
            object("animate='fade_in'"),
            "animate must have collection type",
        ),
        (object("animate={effect='wipe'}"), "animate effect"),
        (
            object("animate={effect='fade_in',start=-1}"),
            "animate start must be a number of seconds, not negative",
        ),
        (
            object("animate={effect='fade_in',duration='1s'}"),
            "animate duration must be a number of seconds, not negative",
        ),
        (
            object("animate={effect='fade_in',easing='bounce'}"),
            "animate easing",
        ),
        (
            object("animate={effect='move'}"),
            "animate move requires by",
        ),
        (
            object("animate={effect='rotate',by={x=pt(1)}}"),
            "animate rotate by must be a number",
        ),
        (
            object("animate={effect='scale',to=0}"),
            "animate scale to must be a positive number",
        ),
        (
            "#slide(duration=-1)[]".to_owned(),
            "slide duration must be a number of seconds, not negative",
        ),
        (
            "#slide(advance_after='soon')[]".to_owned(),
            "slide advance_after must be a number of seconds, not negative",
        ),
        ("#presentation(render_at='end')".to_owned(), "render_at"),
        (
            "#slide(field_text={size=pt(-1)})[]".to_owned(),
            "field_text.size",
        ),
        (
            "#slide[#group(rotation='quarter')[#shape(position={width=pt(4),height=pt(4)})]]"
                .to_owned(),
            "group rotation must be a number of degrees",
        ),
    ] {
        let error = mote::compile(&source).unwrap_err().to_string();
        assert!(error.contains(message), "{source}: {error}");
    }
}
