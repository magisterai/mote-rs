//! The pages of the documentation site must stay correct: their examples are
//! copied literally, by readers and by models.

#[path = "support/examples.rs"]
mod examples;

use std::{
    fs,
    path::{Path, PathBuf},
};

fn pages(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            pages(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "md") {
            found.push(path);
        }
    }
}

#[test]
fn every_example_of_the_site_compiles_and_renders_without_warnings() {
    let mut found = Vec::new();
    pages(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/site"),
        &mut found,
    );
    found.sort();
    assert!(examples::check_examples(&found) > 0);
}
