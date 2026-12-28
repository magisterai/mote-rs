#[path = "support/language_capture.rs"]
mod language_capture;

#[test]
fn accepted_fallbacks_preserve_complete_packages_and_native_pages() {
    language_capture::compare(
        "output-fallbacks",
        &[
            "whitespace",
            "whitespace-values",
            "objects",
            "constructed-line",
        ],
    );
}
