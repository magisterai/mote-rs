# Rust library

> Compiling a source from Rust, writing each output, and confining the files that a source can read.

The `mote` crate exposes the compiler as a library. A service uses it to compile
sources in its own process, with control of the files that a source can read.

## Compile a source

`compile_with_options` parses and evaluates a source and returns the document
model, or a diagnostic that locates the error.

```rust
use mote::{evaluation::EvaluationOptions, source::{CachingAssetResolver, FileAssetResolver}};

let files = FileAssetResolver::new("documents")?;       // confined to documents/
let resolver = CachingAssetResolver::new(&files);
let source = std::fs::read_to_string("documents/report.mote")?;

let document = mote::compile_with_options(
    &source,
    EvaluationOptions {
        asset_resolver: Some(&resolver),
        source_name: Some("report.mote".as_ref()),
        ..Default::default()
    },
)
.map_err(|error| {
    let (line, column) = error.location(&source);
    format!("report.mote:{line}:{column}: {}", error.message)
})?;
for warning in &document.warnings {
    eprintln!("warning: {}", warning.message);
}
```

`EvaluationOptions` also holds `enable_lua`, `lua_timeout`, `time`, `today` and
`import_paths`, the counterparts of the command-line options. Lua is disabled
unless `enable_lua` is set.

## Write the outputs

The document model is written by the module of each format. Every result
carries its warnings beside its bytes.

```rust
use mote::render::{self, PngOptions};

let word = mote::docx::emit_with_assets(&document, &resolver, None)?;      // .bytes, .warnings
let pdf = render::emit_pdf(&document, &resolver, None)?;                     // .output, .warnings
let pages = render::emit_png(&document, &resolver, None, &PngOptions { dots_per_inch: 144, ..Default::default() })?;
for page in &pages.output {
    std::fs::write(format!("report-{}.png", page.number), &page.bytes)?;
}
```

`emit_with_options` takes `OfficeOptions` in the place of the installed fonts: the
resolver of the fonts, and `embed_fonts` to embed those of the text.
`render::paint_pdf_with_options` does the same for the core fonts of a PDF.

Slides are written by `mote::pptx::emit_with_assets`, which takes the pages without a
body of any document, and divides one that is text alone. The function
`render::plan` lays out the pages of a document, and `render::plan_slides` those that
its presentation has. In a plan, the field
`without_body` of a page tells which kind it is.

## Confined and unconfined files

A source reads images, data, fonts and imports through an **asset resolver**.

- `FileAssetResolver::new(root)` is **confined**: it refuses a path that leaves
  the root after symbolic links are resolved, reads regular files alone, and
  refuses a file larger than 64 MiB. A service that compiles a source it does
  not trust uses this resolver.
- `FileAssetResolver::unconfined(directory)` reads any path that the process can
  read. The command line uses it, since its user chooses the source.
- Any closure from an `AssetRequest` to bytes is itself a resolver, so that a
  service can supply files from memory or from storage.

`CachingAssetResolver` wraps a resolver so that one compilation reads each file
once and sees the same bytes throughout.

## Several sources

`compile_sources_with_options` compiles several named sources in order, in one
shared scope, as though they were one source; each diagnostic keeps the name of
its own source. A defaults file and a Markdown file can be compiled together in
this way without concatenating them.

---

Previous: [Command line](cli.md) · Next: [Mote for agents](../agents/index.md) · Index of every page: [llms.txt](../llms.txt)
