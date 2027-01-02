# Implementation

> The architecture of the crate, its coverage and its validation.

The Rust crate implements the language core, editable DOCX and PPTX, and native
PDF/PNG output for the documented document and slide subsets. The
[specification](../language/index.md) describes the language; this page records
what this crate currently implements.

The [directive checklists](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/README.md) track attribute-level work.
Checked items have a specification, implementation, and tests. Partial model
support is noted beside unchecked items; output verification is tracked separately.

## Code organization

The language core stays in one crate. Modules divide responsibilities within it;
new capabilities should justify a separate crate through a substantial boundary.

| Module | Responsibility |
| --- | --- |
| [diagnostics](https://github.com/magisterai/mote-rs/blob/master/src/diagnostics.rs) | Shared source ranges and diagnostic locations. |
| [source](https://github.com/magisterai/mote-rs/blob/master/src/source.rs) | Asset resolver interface and UTF-8 source loading, with filesystem lookup and logical-name handling in separate modules. |
| [syntax](https://github.com/magisterai/mote-rs/blob/master/src/syntax.rs) | Syntax tree and parser entry points, with separate markup and expression parsers. |
| [evaluation](https://github.com/magisterai/mote-rs/blob/master/src/evaluation.rs) | Content flow and directive bodies, with separate expression, attribute, declaration, configuration, and value-normalization modules. |
| [model](https://github.com/magisterai/mote-rs/blob/master/src/model.rs) | Evaluated content, values, geometry, and declaration registries. |
| [formatting](https://github.com/magisterai/mote-rs/blob/master/src/formatting.rs) | Style inheritance and font-alias resolution. |
| [references](https://github.com/magisterai/mote-rs/blob/master/src/references.rs) | Document anchor metadata, caption associations and reference text selection. |
| [captions](https://github.com/magisterai/mote-rs/blob/master/src/captions.rs) | Shared caption sequences and child alignment defaults, with counter formatting in `numbering`. |
| [measurement](https://github.com/magisterai/mote-rs/blob/master/src/measurement.rs) | Core and static OpenType font metrics, with separate kerning and font-table modules. |
| [media](https://github.com/magisterai/mote-rs/blob/master/src/media.rs) | Cached raster assets, bounded PNG/JPEG/GIF decoding and shared image transforms. |
| [layout](https://github.com/magisterai/mote-rs/blob/master/src/layout.rs) | Shared native line and block geometry, paragraph flow, numbering, columns, and ordered painting operations. |
| [render](https://github.com/magisterai/mote-rs/blob/master/src/render.rs) | Independent PDF and PNG painters, font embedding, rasterization and native support diagnostics. |
| [docx](https://github.com/magisterai/mote-rs/blob/master/src/docx.rs) | Editable Word output, with separate document flow, list/numbering, properties, styles, fonts, XML and package modules. |
| [drawings](https://github.com/magisterai/mote-rs/blob/master/src/drawings.rs) | Shared drawing text, shape/connector XML and physical unit conversion. |
| [charts](https://github.com/magisterai/mote-rs/blob/master/src/charts.rs) | Resolved chart data and appearance, editable chart XML and embedded workbooks. |
| [presentation](https://github.com/magisterai/mote-rs/blob/master/src/presentation.rs) | Pages without a body: division, stacking, named layout resolution, backgrounds, titles, notes and shared object semantics. |
| [pptx](https://github.com/magisterai/mote-rs/blob/master/src/pptx.rs) | Editable slide packages, masters, positioned objects, chart workbooks, footers, titles and notes. |
| [json](https://github.com/magisterai/mote-rs/blob/master/src/json.rs) | Deterministic model inspection. |
| [main](https://github.com/magisterai/mote-rs/blob/master/src/main.rs) | Command-line arguments, input/output, and diagnostic reporting. |

Parsing does not depend on evaluation. The model shares diagnostic types without
depending on the parser; formatting and JSON inspection operate on the model.
Named-argument evaluation retains each value with its source expression so type
checks and conversion diagnostics keep the correct location.

### Data flow and ownership

```mermaid
flowchart LR
    Source[Source text] --> Syntax[Syntax tree]
    Syntax --> Model[Evaluated document]
    Model --> JSON[JSON inspection]
    Model --> DOCX[Editable DOCX]
    Model --> Slides[Resolved presentation]
    Model --> Flow[Document layout]
    Slides --> PPTX[Editable PPTX]
    Slides --> Placement[Slide layout]
    Flow --> Plan[Page plan]
    Placement --> Plan
    Plan --> PDF[PDF painter]
    Plan --> PNG[PNG painter]
```

The evaluated model retains authoring intent. Output preparation borrows it and
owns any resolved copies; selecting an output must not change the model. Shared
formatting, chart data, image transforms and text measurement supply the output
paths. Editable packages retain their own serialization responsibilities.
Presentation text fitting and automatic chart frames use the same measurements
as native layout, so those decisions do not depend on the selected painter.

The [page module](https://github.com/magisterai/mote-rs/blob/master/src/layout/page.rs) owns painter-neutral plans and content
composition. A prepared fragment has local text-line indices and ordered drawing
operations. Appending it remaps those indices once; placing it also translates
text, anchors, paths, image bounds, clips and rotation centers together. Page
geometry, numbering and flow reservations belong to the receiving page. New
operation variants must participate in the exhaustive translation and painter
matches. PDF and PNG consume the completed plan without repaginating it.

Chart measurement owns font measurement and text fitting; it has no page or
drawing-operation buffer. Chart planning uses
its measured plot, title and legend layout. The chart planner then emits ordered
operations into a page fragment. This keeps fitting decisions independent of
painting while preserving one set of geometry rules.

Recursive property overlays use `properties::merge`: object fields merge,
while scalar values and arrays replace their predecessors. Domain-specific
precedence stays with its owner, including paragraph spacing aliases and a
slide's whole-background override. Table styles and named layouts share the
overlay mechanism without sharing those separate precedence rules.

Keep these responsibilities in cohesive modules within the current crate.
An independent crate should follow a stable interface and a concrete consumer,
rather than a file-count target. Regression checks cover evaluated models,
package parts, page geometry and raster output separately; none substitutes for
review in the authoritative Office application.

## Source loading

The `compile_sources_with_options` entry point evaluates ordered named sources
in one scope. The declarations and document state persist between sources,
repeated sources are evaluated again, and diagnostics retain their source identities.
The Markdown note definitions are collected across all sources before evaluation.
The date binding and import search paths follow the same evaluation options as
a single source.
The rendering time is shared across the sources.
The tests in `tests/multiple_sources.rs` cover these guarantees.

`source::load_source` loads a single named input through an `AssetResolver` and
returns a `SourceFile` containing its logical name and validated UTF-8 text.
Callers pass that text to `mote::compile`; `compile(source)` remains independent
of filesystem access. Loading does not add output defaults. Evaluation retains resource source names
separately from authored properties; JSON lists imports in first-encounter order.

An `AssetRequest` contains the authored reference and an optional referring source
name. A `ResolvedAsset` owns its bytes and its stable logical name. Custom
resolvers can supply memory-backed or generated inputs and implement the trait
directly or use a closure. Their returned names are preserved exactly, and their
errors are returned without filesystem fallback. If the returned name is empty,
`resolve_asset` derives a source-relative logical path or hierarchical URI without
accessing the filesystem. URI resolution preserves encoded path segments, queries,
and fragments; it removes only literal `.` and `..` segments. The `iri-string`
dependency validates URI components and escapes Unicode names; it does not fetch
resources. A relative reference from an opaque URI requires a resolver-supplied name.

`FileAssetResolver` captures an absolute working directory when constructed.
Root relative references use that directory. Nested references use the directory
of their referring source, with a relative source name anchored to the captured
working directory. Absolute references retain their own location. Names are
normalized lexically, including `.` and `..`; the name of an asset is never
canonicalized.
The filesystem resolver rejects URI references and relative references whose
source name is a URI. Such references require a custom resolver.

`FileAssetResolver::new` is confined to its directory, the root. The path to be
read is canonicalized, so that symbolic links are resolved, and is refused
unless the result lies within the canonical root. A path that lies outside the
root as written is refused before the filesystem is consulted, so that the
error does not disclose whether a file outside the root exists. A confined
resolver examines the kind of a file before it opens the file, reads regular
files alone, and refuses a file larger than `DEFAULT_MAXIMUM_SIZE`, 64 MiB,
unless `with_maximum_size` sets another limit. `FileAssetResolver::unconfined`
omits the three checks and is used by the command line, which trusts its
source. `docx::emit` and `pptx::emit` take no resolver and use one confined to
the working directory of the process; a caller with untrusted source uses
`emit_with_assets`. [The resolver tests](https://github.com/magisterai/mote-rs/blob/master/tests/source.rs) cover traversal,
absolute paths, symbolic links, size, named pipes, and the unconfined
constructor.

References and names use native OS strings to avoid losing filesystem filename
bytes; source contents must be UTF-8. Loading failures retain the requested name,
and decoding failures retain the resolved name. The CLI uses this loader for
files and reports resolved names on parser/evaluator errors and warnings.
Standard input remains labelled `<stdin>`.

`CachingAssetResolver` snapshots each source/reference request, including failures,
and rejects conflicting bytes for one logical name. The font measurer owns a
wrapper for its lifetime and retains selected font bytes for future painters.
Images also cache resolved assets and transformed rasters for the duration of planning.
JSON, CSV and imports share source-relative resolution and compilation snapshots.
Imported local bindings, functions and defaults are exported; ordinary content is
discarded. Native resource caches include both source and reference so identical
filenames in different directories remain distinct. Lua element conversion retains
the established source-metadata limitation described in the imports chapter. Tests in
[asset_cache.rs](https://github.com/magisterai/mote-rs/blob/master/tests/asset_cache.rs), [source.rs](https://github.com/magisterai/mote-rs/blob/master/tests/source.rs) and
[cli.rs](https://github.com/magisterai/mote-rs/blob/master/tests/cli.rs) cover custom sources, relative names, failure propagation,
encoding, and CLI diagnostics.

## Document configuration

`document` declarations retain authored arguments and merge normalized page,
margin and column fields. They produce no visible node, including when evaluated inside a
body. JSON preserves both the last authored argument and the merged geometry,
which also appears on the implicit section. DOCX maps named paper sizes, custom
dimensions, orientation, all seven margin distances and equal-width columns to a
resolved section snapshots. Columns support count, gap and separator; an omitted
count emits
no column property. Unequal-width columns are retained in JSON but rejected by
DOCX until individual column geometry is implemented.
Unitless geometry is measured in twips; conversion rounds to the nearest integer.
DOCX rejects unsupported configuration fields; native output reports retained
fields without a rendering effect. Explicit sections and running stories are
described below.
Document font, size and language defaults map to Word default run properties;
explicit styles and direct attributes keep their existing precedence. Script-only
default font aliases receive the physical Latin fallback. Default sizes use the
existing half-point conversion; invalid or zero results fail explicitly.
[Configuration tests](https://github.com/magisterai/mote-rs/blob/master/tests/configuration.rs) and
[output captures](https://github.com/magisterai/mote-rs/blob/master/tests/docx_configuration.rs) cover this boundary.

Top-level `break` elements support page, column and block line breaks. A pending
column break prefixes the next paragraph, heading or quote where possible;
consecutive/trailing breaks and breaks before lists remain separate paragraphs.
Heading implicit before-spacing is suppressed at column starts, preserving
explicit values. Section boundaries have their own geometry and start semantics.
[Break tests](https://github.com/magisterai/mote-rs/blob/master/tests/breaks.rs) compare models and frozen package parts.

## Parser

`mote::syntax::parse` returns a syntax tree with UTF-8 byte ranges or a diagnostic.
It handles text, hash headings, strong and emphasis spans, literal backtick code,
content escapes, paragraph and hard line breaks, Markdown list items with indented
continuations, quote lines, directive calls with nested bodies, and core argument
expressions. Expressions include strings, finite decimal numbers, booleans,
`nil`, nonempty property objects, ordered arrays (including empty arrays), paths,
and helper calls. Mixed named/unnamed collections are rejected. Names currently
use ASCII identifiers. The syntax tree retains source text for exact preserved
whitespace evaluation.

Calls and paths are parsed without checking whether they are defined. Syntax
success alone does not mean that a document can be evaluated or rendered.

Named style headers lower directly to ordinary `style` calls: the quoted name
supplies `name`, and an optional `extends` clause supplies `based_on`. Header
strings retain their source ranges and stay literal in Lua mode; property
arguments use the selected expression parser. Conflicting identity arguments
are rejected before evaluation. Both spellings share the evaluator, style
resolver, and output paths. [Style syntax tests](https://github.com/magisterai/mote-rs/blob/master/tests/style_syntax.rs) compare
their models, inheritance, canonical DOCX/PPTX parts, document and presentation
page plans, and native PDF/PNG output.

The same [style-header parser](https://github.com/magisterai/mote-rs/blob/master/src/syntax/styles.rs) lowers quoted content
style names to ordinary `style` arguments on directives with named-style
references. It commits only after a complete quoted string and call delimiter
on the same line, preserving bare references followed by prose otherwise.
Pattern selectors and metadata-only style hints retain ordinary syntax.
[Application tests](https://github.com/magisterai/mote-rs/blob/master/tests/style_application.rs) cover every eligible directive,
positional arguments, property overrides, nested content, and the reserved
spelling when a variable shares a directive's name.

The parser supports task lists, literal fenced blocks and Markdown dividers.
Additional Markdown forms remain deferred. Lua-enabled argument parsing retains expression source. Unsupported
recognized Markdown forms return diagnostics; this is not a general Markdown
parser. Recursive nesting is limited
to protect the parser from excessive input depth.

## Evaluation

`mote::compile` parses and evaluates a source string into a document model.
Markdown headings, strong spans, and emphasis share semantics with their
directives. Bare inline content becomes paragraphs. Explicit `paragraph`,
`heading`, `span`, `strong`, and `emphasis` bodies accept inline content and reject nested
blocks. Code and raw blocks support literal scalar arguments and evaluated inline bodies;
backtick spans retain literal text. Explicit `line_break` and `tab` calls retain inline
elements, while Markdown hard breaks are line feeds in text.

Lists support explicit `list`, `ordered_list`, and `item` calls, a positive
`start` attribute on list containers, and string item markers. Explicit item
bodies and `blockquote` bodies normalize ordinary text into paragraphs. List
bodies accept only items and separating whitespace. Markdown items retain their
markers and direct content, including indented continuations and nested lists.
Adjacent items are grouped by kind and by the sign after their number during block-content normalization. Source
indentation determines Markdown parentage and is not a physical length.
Direct Markdown items in an explicit list body are limited to flat items; nested
content uses an explicit item body or a nested list container.
Each Markdown quote line creates a separate quote block.

The evaluator implements the attribute contracts in
[Formatting attributes](../language/formatting-attributes.md) and
[Spans](../language/spans.md): paragraph/heading geometry and pagination requests, borders,
tab stops, heading numbering, inline font/style references, list layout and
numbering metadata, item checkbox metadata, and quote formatting. Extra attributes
and nested fields are retained without implying formatting support. Declared
outer argument types are checked before merging `properties`; its entries take
precedence, then designated fields normalize. Border/tab contents, strong/emphasis
attributes, and most quote geometry remain unvalidated authored metadata.

`code(preserve_space = true)` preserves whitespace through nested inline bodies
after removing syntactic indentation before directives and block markers, and
normalizes CRLF/CR to LF. Tabs remain literal in the model. Language labels
are metadata; syntax highlighting is not implemented. Style/font references are
stored separately from declarations and resolved formatting. Pagination,
numbering, indentation, and checkbox values record intent without rendering it.

Length helpers are `pt`, `in`, `inch`, `cm`, `mm`, and `twip`; `color` constructs
normalized typed hexadecimal colors. The [value helpers](../language/value-helpers.md)
add Unicode simple casing, currency formatting, general lengths and typed ISO
dates. Static and Lua calls share validation and conversion. Values retain their
documented types and physical units.

Alignment values must match their defined spelling exactly. A heading rejects a
level supplied both directly positionally and by name. Omitted attributes remain
absent from the model, and an explicit empty body still creates its element.

`font` and `style` register document-wide declarations without creating content
nodes. Later declarations replace earlier entries with the same exact name.
Fonts record script-specific typefaces and line-height metadata. Styles support
paragraph/character/table types, relationships, flat properties, and paragraph/run/
table property objects. Table styles apply inherited cell and text defaults,
with conditional-region output limits described below. Numeric
font/style names produce source-located warnings in `Document.warnings`.

Bindings preserve typed values and lexical child scopes for explicit directive
bodies. Static expressions support dotted object paths and zero-based array
segments. Markdown formatting shares its surrounding scope. Six frozen binding
cases compare complete models and DOCX packages; see
[the captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/bindings/README.md).

`compile_with_assets` evaluates source with a selected `AssetResolver` and an
optional logical source name. The `json` helper uses that resolver and snapshots
requests for the compilation. Plain `compile` remains independent of external
resources and reports an explicit resolver requirement for JSON. The CLI selects
a filesystem resolver and shares its snapshot through source loading, evaluation,
and output generation. [JSON tests](https://github.com/magisterai/mote-rs/blob/master/tests/json_data.rs) cover custom resolver
errors, logical identities, repeated requests, source-relative files, stdin,
and complete model/package captures. No dependency is added for data loading.

Conditions and iteration select or repeat ordinary content in lexical child
scopes. Branches preserve surrounding flow; block loops normalize each iteration.
Arrays preserve order and object iteration sorts keys. Seven frozen cases compare
models, complete DOCX packages, native geometry and PNGs. Ten native PDF pages
match the captured raster at 144 DPI; this is not Office visual review. The
[control-flow chapter](../language/control-flow.md) records the generated-section
content duplication limit.

Opt-in Lua expressions use bundled Lua 5.1 through `mlua`, with default features
disabled and only `lua51`/`vendored` enabled. Explicit conversions retain Mote's
value types; no generic serialization layer is added. The runtime opens the base
library with the documented restricted globals, shares one deadline, and routes
JSON through the selected resolver. The normal and build dependency graph was
reviewed; asynchronous runtimes, macros and alternate VM features are disabled.
Lexical functions capture definition-time values, validate named/positional calls,
and convert typed results back to content. The `document` namespace constructs
registered directives through the same validation as authored calls. The
[function](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/functions/README.md) and
[constructor captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/constructors/README.md) cover models,
packages and native output.
Model support does not demonstrate rendered behaviour or Office conformance.

The [plain-paragraph reference fixture](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/docx/plain-paragraph/README.md)
contains source, expected JSON, and a captured DOCX package with comparison notes.
Its source/model agreement and generated package parts are tested. The fixture
remains unreviewed in Microsoft Word.

## Formatting resolution

`formatting::StyleResolver` provides explicit named-style, paragraph, inline, and
font-alias resolution. It reads the completed declaration registry, allowing
forward references, and follows `based_on` from base to derived. Paragraph
properties merge recursively with spacing-alias precedence; explicit false and
zero remain meaningful. Missing styles and cycles report resolution issues while
retaining discovered properties. Direct formatting follows named-style values.

Resolution returns new maps without modifying authored attributes. Callers pass
a parent's resolved run properties into each inline child; siblings remain
independent. Font resolution returns declared script mappings or a direct
typeface name without looking up installed fonts. See
[Styles and fonts](../language/styles-and-fonts.md) for the exact contracts.

The DOCX writer supplies supported implicit output styles separately. Native
layout applies list and container defaults; measurement resolves font files, glyph
coverage and line heights. Document font calibration stays separate from slide
line spacing. The formatting resolver itself does not lay out or render documents.

The [rendering coverage map](coverage.md) connects directive attributes
to editable and native output evidence, including current limits. Combined
[rendering fixtures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/rendering-audit/README.md) exercise page
flow, formatted notes, table edges, transformed media and slide fitting.

## JSON inspection

Run the command-line tool with a source file, or omit the file to read standard
input:

```sh
cargo run -- --format json report.mote
printf '%s\n' '#heading(1)[Report]' | cargo run -- --format json -
```

The tool writes the complete evaluated model to standard output. Errors go to
standard error with a source name, line, and column, and return a nonzero exit
status. It accepts one source file. `--help` describes the available options.

JSON contains a root `content` array, configured `page` and `margin` objects, and
a `columns` object. Ordinary nonempty content also appears in one implicit
`sections` entry. Explicit section snapshots retain local geometry, numbering,
header/footer properties and content; root content mirrors the section bodies.
Empty documents omit `sections`, while explicit empty sections remain represented.
Elements have `kind` and `category`; empty `children` and `attributes` are omitted.
Text nodes have `kind = "text"` and omit `text` only when empty. Adjacent fragments
remain distinct, including helper results, escaped characters, and line breaks.
Markdown headings retain `marker = "#"` or `marker = "setext"` alongside their numeric level. Objects retain named fields; lengths carry `value`, `unit`, and a readable
`text` representation. Arrays retain order; typed colors serialize as normalized
hexadecimal strings. Documents with declarations also contain `fonts` and
`styles` arrays sorted by name. Nonempty authored properties and structural
fields are exposed as defined in [Styles and fonts](../language/styles-and-fonts.md).
Empty registries are omitted. Conversion warnings go to standard error and stay
out of JSON. This deterministic inspection format contains no computed layout
geometry and is not yet a stable interchange schema. Nonempty presentation
configuration and explicit slide/box content are retained in the same model.
Custom layout declarations remain in the library model but are currently omitted
from JSON inspection.

## Development

Use a Rust toolchain supporting edition 2024, and verify a change before it is
pushed:

```sh
cargo verify
```

The command is the alias of
[`cargo xtask verify`](repository-tools.md#verification). It runs
`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`
and `cargo test --workspace --no-fail-fast`, and fails unless all three pass.
The command `cargo test` alone omits the tests of the repository tasks, which
hold the stored captures to their digests and the native layout to its Office
and painter parity allowances.

The conformance test reads the fenced Mote examples directly from the
specification and checks their declared outcomes in
[tests/fixtures/specification.json](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/specification.json).
Every successful example has an expected document model. Intentional invalid
examples must fail for the documented rule; unsupported implementation is not an
accepted substitute for a defined example. See the
[fixture guide](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/README.md) when adding or changing examples.

## DOCX output

`docx::emit(&document)` returns a complete Word package without modifying the
model. `mote --format docx -o report.docx input.mote` writes it to a file. The
writer supports paragraphs and headings with captured defaults, Unicode text,
XML escaping, tabs, empty paragraphs, and hard line breaks. Ordinary whitespace
at paragraph and explicit line edges is trimmed, including ordinary tab elements;
interior whitespace is retained. Explicit tabs use Word tab elements and paragraph
tab stops; preserved-code tabs survive edge trimming. Inline control metadata is
validated before trimming so discarded whitespace cannot hide unsupported fields.
Unsupported content, attributes, and declarations return explicit errors before
the CLI opens its output file. JSON remains the default output format.

The package uses ZIP with only DEFLATE enabled, XML generated from the model,
and UTC creation/modification metadata. Paragraph formatting includes alignment,
spacing, indentation, pagination flags, outline levels 0–9, shading, borders and
tab stops. Inline output includes strong/emphasis intent, span formatting, and
code. Nested formatting remains local to each child. Preserved code tabs expand
to four spaces. Direct strong/emphasis attributes and direct code font, size and
color have no DOCX mapping and fail explicitly.

Paragraph and character styles preserve declarations, inheritance, next/link
references, exact/normalized lookup and unique Word identifiers. A declared
Normal style supplies implicit paragraph formatting; Code has a fallback unless
declared. Named character styles clear only the inherited direct fields their declaration
chain supplies, preserving other enclosing formatting. Implicit built-in parent
formatting does not count as a declared property. A direct Code reference retains
its documented fallback font and size. Font aliases map the three script
groups without inventing missing mappings. The font table names physical
script-specific typefaces. `word_line_height` remains metadata for later layout.

Unknown nested properties, missing style references and a style that is based on
itself give warnings; an output value beyond the range of Word fails. Declared style sizes must round to a positive
half-point value. Table styles are emitted with conditional regions; font
embedding is an option. These are output limits; their language/model support is
unchanged. Authored exact line heights are preserved without estimating clipping.

Headings use built-in styles for levels one through six, with declared overrides
and direct paragraph properties. Higher levels need a declared style; levels
above nine map to nine. At the start of the document only implicit before-spacing
is suppressed. Explicit empty style references differ from omitted references.
Heading numbering emits hierarchical Word labels, formats, separators, sequence
identity and restart/continuation. Disabled numbering emits no definition.
Label/prefix metadata does not create text. Heading restart at one creates a new
instance without a start override; list restart at one emits that override.

Bullet and ordered lists emit reusable nine-level numbering definitions. Geometry and
sequence identity determine reuse. List/item indentation, tight spacing, explicit
after-spacing, nested lists and empty items are supported. Item left indentation
is absolute. Item paragraphs flatten into one paragraph and nested lists follow
its text; independent paragraph formatting remains deferred.
Ordered lists preserve all five numeric formats, the signs about a number, explicit starts and starts from
source markers. Named instances continue by default; unnamed instances restart
by default. Explicit restart replaces subsequent continuation, while a later start
on a continued sequence is ignored. No new dependency is needed for list output.

Task items use editable Word 2010 checkbox controls or legacy form fields.
Authored item checked state wins over nested state; metadata alone leaves ordinary
list numbering. Tasks do not consume numbered-list positions. Their geometry is
written directly, and control identifiers remain unique across nested lists and
both control kinds. Markdown task syntax supplies the same checked state.
Standalone checkboxes share control allocation with task items.

Block quotes emit one paragraph with the fallback BlockQuote style or a declared
style, plus direct borders, shading and geometry. Nested blocks supply inline text
without separate paragraphs or numbered markers. Before any output is written,
[containment](https://github.com/magisterai/mote-rs/blob/master/src/containment.rs) puts the text or the description of an object in
the place of one that its holder cannot hold. Following paragraphs retain their own formatting.

Font measurement is not required for DOCX emission; Word performs layout and
pagination. Production dependencies add ZIP/DEFLATE and UTC metadata support;
XML parsing validates raw Office Math and supports package comparisons. Font-table parsing uses
`ttf-parser` with only `std` and `opentype-layout`; it adds no transitive crates.
Shaping remains deferred. The resolved production graph has no duplicate crate
versions.

[DOCX tests](https://github.com/magisterai/mote-rs/blob/master/tests/docx.rs) compare evaluated models and every captured package
part across [focused fixtures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/README.md). JSON numbers are
compared numerically; XML names use namespace URIs. Generation timestamps and
formatting whitespace outside text elements are ignored. Captured advisory
pagination markers are counted separately and omitted; actual break settings
remain compared. Real Word rendering remains **unreviewed**. Structural agreement
does not establish layout conformance.

Package integrity tests also resolve every style relationship, numbering instance,
and internal package target across all captured cases. The writer emits referenced
built-in style declarations even when they are used only as dependencies, and
normalized style names resolve to the actual declared identifier. This prevents
dangling references; reference captures with omitted declarations are not treated
as structurally identical output.

The [output comparison command](repository-tools.md#output-comparison) can rerun
JSON and DOCX comparisons against an explicitly selected reference executable.
It retains source snapshots, both outputs and diagnostics, with input fingerprints
and a machine-readable report. It reports known differences and unsupported cases
separately from matches, and never claims a Word visual review.

## Native layout foundation

The [font measurement fixtures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/measurements/README.md) retain
960 frozen cases with bundled, licensed font files. They record text preparation,
layout and painting advances, font extents, variants and rounding behavior.
The [measurement comparison tool](repository-tools.md#font-measurement-comparison)
checks fixture integrity offline and compares independently generated result JSON
without modifying the expectations. Its metric tolerance is too small to hide a
rounding of the advances.

The measurement module implements core Helvetica, Times and Courier variants. Office
sets the last two in Times New Roman and Courier New, whose line heights they take, and
the PDF states the widths of every core font. The module also borrows static TrueType
and OpenType/CFF faces. It prepares missing glyphs, measures layout and painting advances
separately, and retains natural font extents. Its unrounded advances and
pair positioning match all 960 captured
cases. Supported pair positioning uses the default Latin/default script's `kern`
features, first matching pair adjustment, or the first legacy horizontal format-0
subtable. This is character measurement, not script shaping.

The parser has a maintenance tradeoff: [ttf-parser](https://github.com/harfbuzz/ttf-parser)
prioritizes correctness fixes and directs new projects toward Fontations. It is
used here behind a small internal boundary for the measured static-font subset,
with no parser types exposed in the public interface. Both parser experiments
matched the captured raw advances and extents; the selected feature set keeps
the dependency graph compact. Broader shaping/variable-font work should reassess
that choice rather than extending the current pair policy into a shaping engine.

[Measurement tests](https://github.com/magisterai/mote-rs/blob/master/tests/measurement.rs) exercise the complete capture and
invalid sizes, missing glyphs and malformed fonts. The
[candidate measurement example](https://github.com/magisterai/mote-rs/blob/master/examples/measure_fonts.rs) emits result JSON
for the offline comparison command without reading the expected measurements.
A document that is laid out time and again as it is edited has a `LayoutMemory`,
which `render::plan_with_memory` takes and leaves for the next layout. The key of
a block is made of its content, its width, the declarations of the document, and
what a reference or an image within it shows. A block with ordered numbers, or
one that gives a warning, is laid out anew each time. The memory also holds the
decoded images and the measurements of texts. The test
[layout_memory](https://github.com/magisterai/mote-rs/blob/master/tests/layout_memory.rs) compares such layouts with fresh ones.
`Shared` lets the copies of an element or of a text style have one value until
one of them is altered.

`TextMeasurer` connects declared variant files to the source asset resolver and
caches exact bytes, missing variants, invalid files and fallback decisions.
Fallback families and substitution reasons remain visible in each result.
It checks embedding eligibility before selecting native font data. Optional
installed-face resolution supplies exact bytes through the same validation path;
font embedding in a PDF belongs to its painter. DOCX accepts `files` and references
physical typeface names.
The line planner wraps styled runs at Unicode break opportunities and uses
extended grapheme clusters for emergency breaks. It handles preserved whitespace,
small caps, hard breaks, code, tabs, four alignments, mixed font sizes and three
line-spacing rules. Its [342 line captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/lines/README.md)
compare every break and fragment position, including boundaries across runs.
Four focused Unicode table libraries supply line breaks, grapheme boundaries,
script properties and letter categories; each adds no runtime dependencies.
Their Unicode data versions differ, so coverage remains explicitly fixture-scoped.

`LayoutStyleResolver` connects document defaults, implicit Normal/heading/Code
styles, inheritance and direct attributes to native run and paragraph properties.
Inline resolution merges adjacent equal runs before measuring so a style boundary
that changes no formatting does not disrupt kerning. The
[91 style captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/layout-styles/README.md) cover the source-to-style
mapping. Paragraph-level planning retains pagination requests; the document planner
resolves them and adds paragraph decoration. Authored custom tab stops remain
unsupported. Native unitless font sizes currently resolve as twips, while DOCX uses points; explicit point lengths avoid this recorded
output discrepancy. It remains a compatibility observation awaiting review.

`plan_paragraph_text` joins source style resolution, inline merging, indentation
frames and line measurement. Its [273 source-to-line captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/paragraph-text/README.md)
check the complete path at three widths, including hanging indents, minimum frame
width and zero-size fallback. Lines remain relative to their paragraph; this API
does not claim numbering, tab-stop or border placement.

`PageGeometry` resolves physical pages and equal-width columns against
[23 geometry captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/page-geometry/README.md).
`plan_paragraph_flow` places measured lines through supplied page areas, with
leading spacing, keep-together and widow/orphan decisions verified against
[672 flow captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/paragraph-flow/README.md). The planner returns
explicit transitions and placements and rejects invalid or non-progressing areas.
It does not independently resolve text or paint output.

`plan_document_text` assembles paragraphs, numbered headings, quotes, nested
bullet/ordered/task lists, and explicit breaks. It collapses adjacent spacing,
applies keep-with-next lookahead, and flows through equal-width columns. Ordered
painting operations retain fill bridges, paragraph rules, marker slots, text,
and column separators. Block preparation, numbering state, pagination and
paragraph painting live in separate modules.

The [document text captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/document-text/README.md) cover 47
successful source plans and four expected invalid-height rejections.
[38 block captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/native-blocks/README.md) and
[19 column captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/native-columns/README.md) additionally verify
complete ordered paint plans. Top-level list items reserve a following line of
space when it fits; task items do not consume ordered numbers. Numbered headings
advance to default half-inch tab stops. Quotes and list-item child paragraphs
flatten to inline text, while nested lists retain their markers.

Text lines also carry highlight rectangles and underline/strike strokes.
[90 decoration captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/text-decorations/README.md) verify their
position, extent, color, thickness, merging and operation order. A shared translation
moves fragments and decorations together into paragraph and page coordinates.
No painter remeasurement is needed for these operations.

Script shaping remains outside the current native output scope. Continuous
section flow and section-boundary column balancing are implemented. Numeric
agreement remains
separate from visual review in Word.

### Native text painters

The `render` module consumes positioned document text without recomputing wrapping
or pagination. `emit_pdf` writes searchable PDF with standard core fonts or subsets
of declared static TrueType/CFF faces; Unicode mappings and actual text preserve
text extraction. `emit_png` rasterizes outlines directly and encodes one image per
page, with a 72-DPI default and an explicit per-page pixel limit. Both paint shared
highlight and decoration geometry and report font substitutions and missing glyphs.

PDF serialization uses `pdf-writer` and `subsetter` with variable-font features
disabled. PNG uses `tiny-skia` and `png`; compression reuses `flate2`. No native
runtime or document-conversion subprocess is required. Raster core fonts select
platform outlines where available, then licensed bundled fallbacks. Declared fonts
are the portable choice for image comparisons.

See [native output captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/native-output/README.md) for validation
and raster tolerances. Both painters cover the current shared document plan,
including lists, quotes, numbered headings, fills, borders and columns. Native
border painting uses `all.color` or `bottom.color` for a 0.35-point bottom rule per
line; other border controls and custom tab stops produce support warnings.
Native property warnings distinguish retained metadata from rendered behavior.
These checks do not establish Microsoft Word or PowerPoint visual conformance.

The command line accepts `--format pdf -o report.pdf` and
`--format png -o report.png --dpi 144` (the single-dash forms are also accepted).
PNG canvas dimensions round up to cover fractional page sizes. PNG writes
`report-1.png`, `report-2.png`, and so on; an output directory uses
`page` as the prefix. `--dpi` is valid only for PNG. `--embed-fonts` embeds the installed outlines of the core
fonts in a PDF. In DOCX and PPTX, [office](https://github.com/magisterai/mote-rs/blob/master/src/office.rs) lays the document out to learn
which fonts its text uses, and embeds every face of each: whole, as Word does, so that the
text can be edited. DOCX holds them obfuscated by a key taken from the font, and PPTX in the
Embedded OpenType form. Helvetica, Times and Courier are left to Office, which sets them in
fonts of its own. Word for Mac draws the bold and italic of an embedded font from its regular
face, also in the files that it writes itself. Font paths resolve relative
to the source file. Generation errors leave existing output untouched, and source
paths cannot be used as output destinations, including generated PNG page names.

### Time and animation

A document carries the time at which it is rendered. The evaluator binds `time`
to it before any source is read. Each frame of `--frames` is a complete evaluation and
layout at its own time, so that a value computed from `time` changes with the
effects.

The appearance of an object at a time is an opacity, a displacement, a factor
of enlargement and a turn, computed from its effects by one function for PDF
and PNG. Slide layout applies a displacement to the
page operations themselves. It encloses a faint, enlarged or turned object in
a layer: PNG paints the layer on a surface of its own and composes it, and PDF
writes a transparency group for a faint layer and a transformation otherwise.
PPTX does not consult the time for its timing tree: it writes every effect,
each starting with the slide after a delay equal to its start.

### Installed-face discovery

`FontResolver` supplies exact named font variants independently of source asset
lookup. `SystemFontResolver` implements the narrow macOS catalogue for Aptos,
Aptos Display, Arial and Courier New, checking Word resources before PowerPoint
resources and system copies. Aptos Display uses the sorted Office cloud font
cache. Font family and variant metadata must match; restricted embedding,
collections and unsupported outlines are rejected before use. Proprietary fonts
are read from the host and are not distributed with the crate.

`TextMeasurer::new` remains independent of installed fonts. Its optional resolver
is enabled with `with_font_resolver`. `render::plan` enables system discovery;
`render::plan_with_fonts` accepts a custom resolver or `None` for portable fixture
measurement. Explicit font declarations take precedence. Each session retains
immutable font bytes and rejects conflicting bytes under one logical name, so
measurement and painters cannot accidentally use different faces. The
[installed-font tests](https://github.com/magisterai/mote-rs/blob/master/tests/installed_fonts.rs) exercise this through both PDF
and PNG without requiring proprietary fonts on the test machine.

## External links

Inline `link` content and Markdown links share evaluation and retain their external
URL, title, tooltip and target metadata. DOCX uses content-order relationships and
the Hyperlink character style; PDF annotations use each positioned fragment's
advance and full line height. PNG paints the same text and decorations. Metadata
without an output effect remains documented separately. Fragment-only Markdown
links lower to internal references, described below.

[Link tests](https://github.com/magisterai/mote-rs/blob/master/tests/links.rs) compare three independently captured models and
complete DOCX packages, validate argument/body rules, and check wrapped PDF link
areas. Native PDF pixels and extracted destinations are checked independently;
real Word rendering remains unreviewed.

## Images

`docx::emit_with_assets` accepts an asset resolver and referring source name,
returning package bytes and warnings. `docx::emit` uses the current directory.
Native planning freezes decoded/transformed pixels before either painter runs.
PNG decoding reuses the existing library; JPEG and first-frame GIF decoding use
narrow dependencies without unrelated format support. Input and transformed
images have a 64-million-pixel allocation limit. Untransformed JPEG PDF resources
preserve compressed source data and their grayscale, RGB or CMYK color space.

[Image captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/images/README.md) cover model/package equality,
image geometry, transforms, links, fallbacks and separate native raster output.

## Tables

The table, row and cell model supports Markdown pipe tables and explicit
structure. A shared logical grid records row/column spans; DOCX modules separately
handle property emission, width hints, nested content and conditional styles.
Physical borders and cell defaults retain their authored precedence.

Native table modules separately resolve column widths, cell content, shared
physical edges, safe row fragments and placement. They use the existing text
measurement and line layout, and return the same ordered page operations to PDF
and PNG. Repeated headers, row/column spans, nested tables, images, lists and links
participate in that layout. Speculative width measurement clones numbering state
so it cannot consume a real list or heading number. Cell clipping applies to both
painters; the PNG painter reuses one mask through nested clips.

Conditional row styles supply missing cell defaults. First/last-column regions,
column banding, table indent/cell spacing/layout selection, row height/rules and
cell text direction/no-wrap are retained for editable DOCX but have no native
effect and produce warnings. Cell shading covers the physical cell; paragraph
bands and paragraph borders inside a cell are omitted, while run highlights paint.
Oversized unsplittable rows warn about clipping; oversized merged groups without
a safe continuation warn and fall back to individual rows.

See [table captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/tables/README.md) for frozen model/package,
geometry and native raster evidence, including the blocked repeated-header case.
Microsoft Word visual review remains unreviewed.

## Sections and running stories

Explicit sections inherit document geometry and retain local page, margin, column,
start, numbering and vertical-alignment properties. Header/footer declarations
provide defaults or local overrides, including empty resets. Inherited stories
retain declaration identity so anchor metadata counts each declaration once.
DOCX writes section properties and independently related header/footer parts.

Native layout owns geometry and story selection per physical page. Continuous
sections share a page where their page size permits it. As in Word, the paragraph
that carries a continuous section break occupies no height, every column of the
next section begins below that paragraph's spacing after, and a multi-column
section balances its final area only where a continuous section break ends it.
Document text in an exact line sits on a baseline at four fifths of the line
height, as in Word; slide and drawing text keep their present placement. Current/total page fields and page references
use bounded pagination passes; authored models remain unchanged. Running text uses
full-width header/footer bands, and overflow removes complete trailing lines with
a warning. Native fields currently use decimal text, section vertical alignment
is ignored, and parity/next-column section starts advance to a page. Story media
and tables use explicit text fallbacks.

[Section captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/sections-stories/README.md) cover 14 cases and
41 pages, including mixed page sizes, section numbering restarts, column balancing,
story inheritance, resets and overflow.

## Anchors, references and captions

Labels are unique across retained body and story declarations. References require
a declared label and support forward targets, title/number/page/text selection,
explicit fallback text and styled Markdown children. Replaced stories that were
never used contribute no labels or references. Authored bookmarks occupy a separate
Word namespace. Stable label names use SHA-256 suffixes; the focused `sha2`
dependency supplies this hashing without default features.

DOCX emits bookmark ranges, internal hyperlinks, editable REF/PAGEREF fields and
caption SEQ fields. Native PDF emits internal GoTo actions at the placed body
destination; PNG shares its text, styling and geometry. Page references use the
displayed section page number. Unplaced targets retain visible text and warn
without creating fabricated PDF links.

Figures group existing blocks with one optional caption. Caption numbering shares
counter formatting with headings and lists, supports independent sequences and
restarts, and supplies inferred label title/number metadata. Native layout orders
captions by position; DOCX retains authored order. Direct figure alignment applies
to compatible children; `placement.align` is a DOCX-only fallback. Figure style
and floating placement remain metadata. Native cells and running stories omit
caption numbering even though those captions contribute to reference metadata;
the resulting number mismatch is a documented, warned limitation.

[Reference captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/references/README.md) cover seven cases and
13 pages. [Caption captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/captions/README.md) cover ten cases
and 12 pages. Tests compare complete models/packages, native geometry and native
PNGs. PDF rasters matched at 144 DPI with zero changed pixels, and link rectangles,
destination heights and target pages were independently compared. All captured
native PDF pages were visually inspected. Microsoft Word review remains unreviewed.


## Notes

Footnotes and endnotes retain block bodies behind inline references. Markdown note
definitions are collected before evaluation, evaluated lazily, cached, and checked
for recursive use. DOCX writes independent note stories, automatic superscript
reference markers, separator definitions, and per-story relationships. Nested notes
and annotations in running stories retain visible text with warnings.

Native note selection and measurement live in `layout::notes`, with separate flow
and painting modules. Stable single-paragraph notes in one single-column section
participate in body pagination. Footnote reservations reduce the available space
for following text, images, and tables. Endnotes enter document flow and use distinct
continuation separators. Note selection is recreated for each pagination pass;
authored models remain unchanged. Unsupported contexts use visible, warned fallbacks.
Oversized notes remain a warned limit. Endnote continuation may overlap footer text
unless an explicit footer height is reserved.

[Note captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/notes/README.md) cover eleven cases and 19 pages,
with full model/package comparisons, geometry, PNGs, and a recorded PDF raster
exception for negative off-page coordinates. Word review remains unreviewed.

## Drawings and charts

Positioned shapes emit editable Word DrawingML with text, preset geometry,
transforms, fills, borders and shadows. Native shape paths and fitted text use
shared measurement and the page painters. Line declarations retain connector
geometry and markers in the model; document output does not paint them.
See [shape captures](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/shape-text/README.md) for output limits.

Charts resolve data, defaults and appearance once. DOCX writes editable chart
parts with embedded workbooks for twelve kinds. Native document charts cover
column/bar, stacked and percentage variants, line, area, stacked/percentage area,
pie and doughnut. The shared geometry includes titles, legends, axes, grids and
supported labels. Chart labels, signed percentage stacks and mismatched data
lengths retain the limits recorded in the [chart checklist](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/chart.md).
Native table-cell charts use a visible `[chart]` or `[chart: title]` fallback
with a diagnostic. Positioned presentation charts use
the same geometry with the font and the text color of the styles.

### Text about objects

The flow places blocks one after another, and an object about which the text runs leaves an
obstacle on its page. A paragraph that meets one is set anew: each of its rows takes the pieces
of the column that the obstacles leave at its height, and the pieces of a row are joined to one
line, so that pagination, widow control and notes know nothing of them. Since the height of a
row follows from those above it, a paragraph is set until its rows stand where they were set for.
An object with a place parts the text before it as well, which the next pass over the document
knows of. So does one that stands above its own paragraph, which is held at the height at which the
pass before has met it. The module `layout::around` holds these rules, and `drawings::wrap` the outlines, which
DOCX states as the polygon of its anchor.

## Presentations

`pptx::emit_with_assets` generates editable slides with positioned text, pictures,
tables, shapes, connectors and charts. Deck defaults and slide overrides resolve
once in `presentation`; editable serializers and native layout consume that state.
`presentation::pages` divides a source into its parts, text with a body and pages
without one, and every output starts from them. A source that is text alone is divided
for PPTX. The fonts and the text color of such pages are those of
the document's styles. `presentation::stacks` gives what has
no place on a page its place, `layout::sections` puts the planned pages among those
of the text, and `docx::pages` anchors their objects in Word.
Shape XML, chart workbooks, image resources, font measurement and native painters
reuse the document components. Text fitting computes shrink ratios and resized
heights before serializing editable boxes. Source-relative font assets and image
resources use the existing resolver and cache.

Background images support contain, cover and stretch beneath foreground objects; the
background of a section replaces that of its layout, and that of the layout the one of
the document. The header and the footer of a page stand on the baselines that the
document layout gives them. PPTX writes the footer and the title as placeholders, and
plain notes with their own parts, relationships and master.

The CLI accepts `--format pptx`. A page may take the slots of a built-in or custom
named layout. Slots
materialize in layout order, followed by ordinary positioned objects. Layout
inheritance resolves iteratively, with recursive property overrides, typed and
required slots, removals and layout-level metadata. The authored model remains
unchanged. Text-box shadows use the shared
DrawingML effect writer in PPTX. Native PDF/PNG preserves box geometry and text
fitting while omitting the shadow with a diagnostic. Retained properties without
an effect warn after inherited properties resolve.

All eight built-ins adapt to slide dimensions. Custom declarations preserve their
order, allow forward inheritance and replace repeated names in place. JSON values
can declare slots; Lua can declare derived layouts and provide content. Empty Lua
box round-trips currently prevent Lua slot declarations; the language chapter
records this boundary. Source-relative images and fonts use the same resolver for
inherited layouts and ordinary slides.

Fixed captures compare complete models and canonical packages, including embedded
chart workbooks, plus ordered native geometry and independent PNG output. The
[text](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/presentation-text/README.md),
[picture](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/presentation-images/README.md),
[table](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/presentation-tables/README.md),
[drawing](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/presentation-shapes/README.md),
[chart](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/presentation-charts/README.md),
[background](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/presentation-backgrounds/README.md) and
[field/notes](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/presentation-fields/README.md),
[stacked content](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/presentation-automatic/README.md),
[Markdown decks](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/presentation-markdown/README.md),
[built-in layouts](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/presentation-layouts/README.md) and
[custom layouts](https://github.com/magisterai/mote-rs/blob/master/tests/fixtures/presentation-custom/README.md) capture guides record
coverage, raster bounds and remaining output differences. The field cases also
combine all supported positioned object kinds in one slide. These checks do not
establish PowerPoint conformance; the new cases remain unreviewed in Office.


## Scoped authoring and additional text forms

Semantic inline directives retain underline patterns, strike kinds, highlight fills,
small capitals and script intent. Editable outputs and native text use their own
supported sizing and baseline mappings. Literal blocks, definition lists and document
rules share existing paragraph flow; presentation dividers retain their existing
slide-boundary or text-rule role.

Element defaults are stored with lexical bindings, recursively merged before final
normalization and captured by functions. Imports retain logical source identities
for deferred data, fonts, backgrounds and diagnostics. CSV parsing uses a small
strict parser within the data module and adds no dependency; header collisions,
uneven records and string preservation are covered explicitly.

[Semantic text](https://github.com/magisterai/mote-rs/blob/master/tests/semantic_formatting.rs), [block content](https://github.com/magisterai/mote-rs/blob/master/tests/block_content.rs),
[defaults](https://github.com/magisterai/mote-rs/blob/master/tests/scoped_defaults.rs), [imports](https://github.com/magisterai/mote-rs/blob/master/tests/imports.rs) and
[CSV](https://github.com/magisterai/mote-rs/blob/master/tests/csv.rs) have frozen models, complete package parts and independent
native rasters. These captures do not replace real Word or PowerPoint review.
## Equations and annotations

The source parser lowers mathematical delimiters to the same `math` element as
explicit calls and Lua constructors. Its normalized display property determines
inline versus block content. `math` owns a bounded source parser, typed expression
nodes and shared Office Math serialization; document and presentation writers
supply their formatting context. Raw OMML is parsed and its root validated with
`roxmltree`, reused from the existing dependency graph. Invalid XML stays visible
with a diagnostic instead of entering an Office part. Native layout typesets the
same expression nodes in `math::typesetting`, following the OpenType MATH table
and TeX's atom spacing, into positioned glyphs and rules. A line treats the
result as one unbreakable object, PDF output addresses the glyphs by number with
a ToUnicode entry for each, and PNG output draws their outlines. Without a math
font, native layout uses italic source text and warns.

Standalone checkboxes reuse DOCX control allocation with task lists. General
fields retain their instruction and cached name. Comments use an independent
related story and package identities; running and annotation stories retain
flattened comment text. Native document checkboxes use textual markers, general
fields are omitted, and comments retain their body. Typed dates survive Lua and
JSON projection. Metadata declarations merge document-wide values and map only
the documented title/author fields.

[Equation](https://github.com/magisterai/mote-rs/blob/master/tests/mathematics.rs), [helper](https://github.com/magisterai/mote-rs/blob/master/tests/value_helpers.rs),
[annotation](https://github.com/magisterai/mote-rs/blob/master/tests/annotations.rs) and [fallback](https://github.com/magisterai/mote-rs/blob/master/tests/output_fallbacks.rs)
regressions compare complete models and packages, immutable source hashes, font
identities, every measured text fragment and native PNGs. Geometry uses a separate
1e-8-point check. Chart cells and standalone document lines use documented visible
fallbacks; supported output is generated with diagnostics instead of failing on
those objects. Unicode closing-bracket/numeric-suffix context determines fragment
boundaries before wrapping and pixel-origin rounding.

### Authored content and output diagnostics

Matched Markdown strikethrough lowers through the ordinary strike constructor;
underlined headings retain their source marker while sharing the editable heading
mapping. Numeric URL/path segments can break after a separator without splitting
numeric sequences such as dates. Table-cell projections preserve quote and
definition paragraph boundaries, and list-item before/after spacing remains
independent of inherited cell defaults.

Elements retain immutable source snapshots and byte spans for output diagnostics,
separately from authored JSON and resource resolution. Tagged Lua elements preserve
that provenance through content round-trips. DOCX collects warnings for known
retained properties with no mapping, identifying the directive/property, source
location and supported alternative. Existing fatal validation still rejects unknown
properties, unresolved styles, invalid structure and unsupported values.

---

Previous: [Rendering coverage](coverage.md) · Next: [Agent guidance](agent-guidance.md) · Index of every page: [llms.txt](../llms.txt)
