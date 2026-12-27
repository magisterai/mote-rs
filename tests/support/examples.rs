//! The Mote examples of a documentation page must compile and render without
//! warnings: a reader, and a model above all, copies them literally.

use mote::{evaluation::EvaluationOptions, render, source::FileAssetResolver};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Compiles every `mote` code block of the pages, against the assets of the
/// skill fixtures, and returns the number of examples. A block whose
/// information string also names `lua` is compiled with Lua enabled; the word
/// `source` there keeps the site from rendering the block, and has no effect
/// here; the word `docx` holds the block to the Word output alone.
pub fn check_examples(pages: &[PathBuf]) -> usize {
    let resolver =
        FileAssetResolver::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/skill"))
            .unwrap();
    let mut count = 0;
    for page in pages {
        let text = fs::read_to_string(page).unwrap();
        let name = page.display().to_string();
        for (index, block) in text.split("```mote").skip(1).enumerate() {
            let (info, rest) = block.split_once('\n').unwrap();
            let (source, _) = rest.split_once("\n```").unwrap();
            let label = format!("{name} example {}", index + 1);
            let document = mote::compile_with_options(
                source,
                EvaluationOptions {
                    enable_lua: info.split_whitespace().any(|word| word == "lua"),
                    asset_resolver: Some(&resolver),
                    ..Default::default()
                },
            )
            .unwrap_or_else(|error| panic!("{label}: {error}"));
            assert!(
                document.warnings.is_empty(),
                "{label}: {:?}",
                document.warnings
            );
            // An example marked `docx` shows a feature of the Word output that the
            // native pages replace with a fallback and a warning.
            if info.split_whitespace().any(|word| word == "docx") {
                let package = mote::docx::emit_with_assets(&document, &resolver, None)
                    .unwrap_or_else(|error| panic!("{label}: {error}"));
                assert!(
                    package.warnings.is_empty(),
                    "{label}: {:?}",
                    package.warnings
                );
                count += 1;
                continue;
            }
            let planned = render::plan(&document, &resolver, None)
                .unwrap_or_else(|error| panic!("{label}: {error}"));
            assert!(
                planned.warnings.is_empty(),
                "{label}: {:?}",
                planned.warnings
            );
            let painted = render::paint_png(&planned.output, &Default::default())
                .unwrap_or_else(|error| panic!("{label}: {error}"));
            assert!(
                painted.warnings.is_empty(),
                "{label}: {:?}",
                painted.warnings
            );
            let mut warnings = if source.contains("#presentation") {
                mote::pptx::emit_with_assets(&document, &resolver, None)
                    .unwrap_or_else(|error| panic!("{label}: {error}"))
                    .warnings
            } else {
                mote::docx::emit_with_assets(&document, &resolver, None)
                    .unwrap_or_else(|error| panic!("{label}: {error}"))
                    .warnings
            };
            // An example of notes is right, though Word has no place for them.
            warnings.retain(|warning| !warning.starts_with("DOCX leaves out speaker notes"));
            assert!(warnings.is_empty(), "{label}: {warnings:?}");
            count += 1;
        }
    }
    count
}
