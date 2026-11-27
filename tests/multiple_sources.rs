use mote::{evaluation::EvaluationOptions, source::SourceFile};

fn source(name: &str, text: &str) -> SourceFile {
    SourceFile {
        name: name.into(),
        text: text.into(),
    }
}

#[test]
fn sources_share_bindings_and_preserve_order_and_repetitions() {
    let repeated = source("second.mote", "#paragraph[#greeting]");
    let document = mote::compile_sources_with_options(
        &[
            source(
                "first.mote",
                "#let(greeting = \"Shared greeting\")\n#paragraph[First source]",
            ),
            repeated.clone(),
            source("third.mote", "#paragraph[Third source]"),
            repeated,
        ],
        EvaluationOptions::default(),
    )
    .unwrap();
    let content: Vec<_> = document
        .content
        .iter()
        .map(mote::model::Content::to_text)
        .collect();
    assert_eq!(
        content,
        [
            "First source",
            "Shared greeting",
            "Third source",
            "Shared greeting"
        ]
    );
}

#[test]
fn diagnostics_keep_the_failing_source_and_local_line_number() {
    for text in ["\n#unknown()", "\n#paragraph["] {
        let error = mote::compile_sources_with_options(
            &[
                source("first.mote", "#paragraph[Valid]"),
                source("second.mote", text),
            ],
            EvaluationOptions::default(),
        )
        .unwrap_err();
        assert_eq!(error.source.as_ref().unwrap().name, "second.mote");
        assert_eq!(error.location("").0, 2);
    }
}

#[test]
fn deferred_functions_retain_their_defining_source() {
    let error = mote::compile_sources_with_options(
        &[
            source("declarations.mote", "#function render() return 1 + nil end"),
            source("caller.mote", "#render()"),
        ],
        EvaluationOptions {
            enable_lua: true,
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(error.source.as_ref().unwrap().name, "declarations.mote");
    assert!(error.message.contains("arithmetic"));
}

#[test]
fn sources_share_lua_functions_when_scripting_is_enabled() {
    let document = mote::compile_sources_with_options(
        &[
            source(
                "declarations.mote",
                "#function greeting() return 'Shared Lua function' end",
            ),
            source("caller.mote", "#greeting()"),
        ],
        EvaluationOptions {
            enable_lua: true,
            ..Default::default()
        },
    )
    .unwrap();
    let text: String = document
        .content
        .iter()
        .map(mote::model::Content::to_text)
        .collect();
    assert_eq!(text, "Shared Lua function");
}

#[test]
fn forward_note_definitions_share_the_document_and_retain_their_source() {
    let document = mote::compile_sources_with_options(
        &[
            source("reference.mote", "A result[^method]."),
            source("definition.mote", "[^method]: Three samples."),
        ],
        EvaluationOptions::default(),
    )
    .unwrap();
    assert_eq!(document.content[0].to_text(), "A resultThree samples..");
    let error = mote::compile_sources_with_options(
        &[
            source("reference.mote", "A result[^method]."),
            source("definition.mote", "\n[^method]: #unknown()"),
        ],
        EvaluationOptions::default(),
    )
    .unwrap_err();
    assert_eq!(error.source.as_ref().unwrap().name, "definition.mote");
    assert_eq!(error.location("").0, 2);
}

#[test]
fn sources_share_the_rendering_time_and_honor_later_deck_declarations() {
    for (declaration, time, expected_time, expected_text) in [
        ("", None, None, "0"),
        ("", Some(2.5), Some(2.5), "2.5"),
        ("#presentation(render_at=0)", None, Some(0.0), "0"),
        ("#presentation(render_at=1.5)", None, Some(1.5), "1.5"),
        ("#presentation(render_at=1.5)", Some(2.5), Some(2.5), "2.5"),
    ] {
        let document = mote::compile_sources_with_options(
            &[
                source("first.mote", "#paragraph[First #time]"),
                source("declaration.mote", declaration),
                source("last.mote", "#paragraph[Last #time]"),
            ],
            EvaluationOptions {
                time,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(document.time, expected_time);
        let content: Vec<_> = document
            .content
            .iter()
            .map(mote::model::Content::to_text)
            .collect();
        assert_eq!(
            content,
            [
                format!("First {expected_text}"),
                format!("Last {expected_text}")
            ]
        );
    }
}

#[test]
fn sources_share_the_date_binding_and_validate_the_supplied_date() {
    let sources = [
        source("first.mote", "#paragraph[#today]"),
        source("last.mote", "#paragraph[#days_between(today, today)]"),
    ];
    let document = mote::compile_sources_with_options(
        &sources,
        EvaluationOptions {
            today: Some("2026-12-25"),
            ..Default::default()
        },
    )
    .unwrap();
    let content: Vec<_> = document
        .content
        .iter()
        .map(mote::model::Content::to_text)
        .collect();
    assert_eq!(content, ["2026-12-25", "0"]);
    for today in ["2026-02-30", "tomorrow"] {
        let error = mote::compile_sources_with_options(
            &sources,
            EvaluationOptions {
                today: Some(today),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(error.message.contains("valid ISO calendar date"));
    }
    assert!(mote::compile_sources_with_options(&sources, EvaluationOptions::default()).is_ok());
}

#[test]
fn imports_use_configured_search_paths_and_share_declarations_between_sources() {
    use mote::source::{AssetRequest, ResolvedAsset};

    let resolver = |request: AssetRequest<'_>| {
        if request.reference == "presets/shared.mote" {
            Ok(ResolvedAsset {
                name: request.reference.to_owned(),
                bytes: b"#let(greeting = \"Shared import\")".to_vec(),
            })
        } else {
            Err(std::io::Error::new(std::io::ErrorKind::NotFound, "absent"))
        }
    };
    let document = mote::compile_sources_with_options(
        &[
            source("first.mote", "#import(\"shared\")"),
            source("last.mote", "#paragraph[#greeting]"),
        ],
        EvaluationOptions {
            asset_resolver: Some(&resolver),
            import_paths: &["presets"],
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(document.content[0].to_text(), "Shared import");
}
