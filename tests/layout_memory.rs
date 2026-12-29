//! A layout that takes from the memory what is as it was equals one that begins anew.
use mote::{layout::LayoutMemory, render, source::FileAssetResolver};
use std::{fs, path::Path};

/// The numbers of xorshift, so that a failure can be repeated.
struct Chance(u64);

impl Chance {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 as usize % limit.max(1)
    }
}

/// Alters one place of a source: a letter within a word, or a whole block.
fn edit(source: &str, chance: &mut Chance) -> String {
    let blocks: Vec<_> = source.split("\n\n").collect();
    let index = chance.below(blocks.len());
    let block = blocks[index];
    let altered = match chance.below(4) {
        0 => format!("{block}\n\n{}", blocks[chance.below(blocks.len())]),
        1 => "A paragraph in its place.".to_owned(),
        _ => {
            let words: Vec<_> = block.match_indices(" the ").collect();
            match words.get(chance.below(words.len())) {
                Some((place, _)) => format!("{}x{}", &block[..place + 4], &block[place + 4..]),
                None => format!("{block} and"),
            }
        }
    };
    let before = blocks[..index].iter().map(|block| (*block).to_owned());
    let after = blocks[index + 1..].iter().map(|block| (*block).to_owned());
    let edited: Vec<_> = before.chain([altered]).chain(after).collect();
    edited.join("\n\n")
}

#[test]
fn a_layout_with_a_memory_equals_one_without() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut edits = 0;
    for name in [
        "tests/cases/word-05-full-page-markdown-report.mote",
        "tests/cases/word-08-lists.mote",
        "tests/cases/word-30-media-references-notes.mote",
        "tests/cases/word-46-longform-tables.mote",
        "tests/cases/word-64-drawings-charts-flow.mote",
        "tests/office/probes/contents-numbered.mote",
        "tests/office/probes/lists-in-tables.mote",
        "tests/office/probes/headers-and-footers.mote",
        "tests/office/probes/pages-without-a-body.mote",
        "tests/office/probes/section-footnotes.mote",
        "tests/office/probes/table-nested-lists.mote",
    ] {
        let path = root.join(name);
        let assets = FileAssetResolver::new(path.parent().unwrap()).unwrap();
        let mut source = fs::read_to_string(&path).unwrap();
        let mut memory = LayoutMemory::default();
        let mut chance = Chance(0x9E37_79B9_7F4A_7C15);
        for _ in 0..12 {
            let edited = edit(&source, &mut chance);
            let Ok(document) = mote::compile_with_assets(&edited, &assets, None) else {
                continue;
            };
            source = edited;
            let fresh = render::plan_with_fonts(&document, &assets, None, None);
            let kept = render::plan_with_memory(&document, &assets, None, None, &mut memory);
            match (fresh, kept) {
                (Ok(fresh), Ok(kept)) => {
                    assert!(fresh.output == kept.output, "{name}: {source}");
                    assert_eq!(fresh.warnings, kept.warnings, "{name}");
                    edits += 1;
                }
                (Err(fresh), Err(kept)) => assert_eq!(fresh.to_string(), kept.to_string()),
                _ => panic!("{name}: one layout alone fails"),
            }
        }
    }
    assert!(edits > 80, "{edits}");
}
