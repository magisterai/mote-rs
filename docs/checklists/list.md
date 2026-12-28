# List checklist

[Checklist index](README.md) · [Specification](../specification/lists.md)

## Content and arguments

- [x] Quoted named-style shorthand, preserving the existing attribute and output
  rules; see [style application syntax](style.md#application-syntax).

- [x] One required body containing only items and separating whitespace; empty
  bodies are allowed and positional arguments are rejected.
- [x] Markdown unordered items, continuation, grouping, and nested lists inside
  item bodies.
- [x] Direct Markdown items in an explicit container follow the documented flat
  item restriction.

## Attributes

Checked items cover evaluation, validation, and model storage as defined in
[Formatting attributes](../specification/formatting-attributes.md). Effective
style resolution and output remain separate.

- [x] `start` and `restart`: normalized numbering metadata; neither changes an
  unordered container into an ordered one.
- [x] `format`: validated list-format value; `bullet` requests unordered markers,
  and retaining a numeric format does not change the container kind.
- [x] `level`: positive base nesting level.
- [x] `tight`: request zero after-spacing.
- [x] `indent.left`, `indent.hanging`, and `indent.level`: lengths for the list
  text position, marker area, and additional indent per nesting level.
- [x] `spacing.after`: after-spacing length.
- [x] `spacing.before` and `spacing.line`: shared spacing values retained for
  presentation layout; paged unordered layout uses after-spacing.
- [x] `marker`: custom bullet text in presentation layout only; no arbitrary
  marker override is promised for paged documents.
- [x] `id`: list identity where numbering instances are emitted; it must not
  imply visible numeric bullet progression.
- [x] `style`: named paragraph style applied to presentation list items; this is
  not a paged-document list-style mapping.
- [x] `properties`: the shared attribute-object mechanism in the index.

## Dependencies and limits

A positive `start` and boolean `restart` on `list` are specified and stored as
metadata. Their checkmarks do not claim bullet numbering. Effective numbered
sequences belong to the [ordered-list checklist](ordered-list.md).

Ordered formats on unordered lists and unrestricted marker styling are not
formatting goals here. Presentation container text/list defaults belong to the
[box checklist](box.md), rather than unrestricted direct list objects.

## Output limits

DOCX emits bullet definitions, list/item indentation and after-spacing, levels
one through nine, nested lists and empty items. Equivalent definitions share
numbering instances by identity or unnamed base level. Numeric controls do not
turn an unordered container into numbering. Marker/style overrides, right
indentation and spacing before have no DOCX formatting effect and produce
warnings. Line-spacing overrides remain outside
the list attribute scope. Item paragraphs flatten into one paragraph;
independent child-paragraph formatting is omitted with a warning. In table
cells, paragraph boundaries are retained, and list-item spacing is independent
of inherited cell paragraph before/after spacing. See the
[bullet captures](../../tests/fixtures/docx/bullet-lists/README.md).

## Specification inventory

The full relevant property inventory includes supported, partial, and unsupported
standard capabilities. XML names identify specification properties, not new Mote
arguments. Direct-attribute limits above still apply; shared types do not grant
extra attributes to this directive. See the [inventory guide](attributes/README.md).

- [Word numbering and marker properties](attributes/numbering.md).
- [Word paragraph properties](attributes/word-paragraphs.md).
- [DrawingML paragraphs and bullets](attributes/drawing-text.md#a-ct_textparagraphproperties).

## Evidence

[Property-contract tests](../../tests/property_contracts.rs) cover retention,
signature checks, normalization, and declaration boundaries.

[Attribute implementation](../../src/evaluation/attributes.rs),
[attribute tests](../../tests/attributes.rs), [evaluator](../../src/evaluation.rs), [list tests](../../tests/content.rs), and
[specification examples](../../tests/conformance.rs) cover the checked items.

## Native output evidence

PDF and PNG use the shared block plan, including list and heading numbering,
quote text, and paragraph fills. Native paragraph borders currently use the
resolved `all.color` or `bottom.color` for a 0.35-point bottom rule on each line;
other sides, widths, and border styles are outside that painting behavior.
List item child blocks and quote child blocks flatten to inline text; nested lists
inside list items retain their own markers. See the
[native block captures](../../tests/fixtures/native-blocks/README.md) and
[block tests](../../tests/native_blocks.rs).

After its marker, the first line of an item begins at the next tab stop of its
paragraph, as in Word. The indent of the item is one of these stops, and a marker
that reaches beyond them all leads to the next multiple of 36 points. The marker
of a list without a hanging indent therefore stands at the indent itself. A native task item, like its Word and PowerPoint
outputs, begins its hanging first line with the MS Gothic ballot box glyph, one
em wide at the resolved font size, and a space; the line takes the height Word
gives that glyph. A native bullet is the disc of the ArialMT U+2022 glyph, which
Word draws for a bullet level, at the resolved font size in both painters.
See the [output edge tests](../../tests/output_edges.rs).

A native list item, like any paragraph, keeps Word's widow control, and lies at
the foot of a page whenever its own lines fit there, as the
[quotes-and-lists-across-pages probe](../../tests/office/probes/quotes-and-lists-across-pages.mote)
and the long-document probes record and the
[page foot tests](../../tests/page_foot.rs) verify.

Nested headings contribute inline text in DOCX list-item and quote content; their
heading formatting warns rather than applying independently. Nested dividers are
omitted with a warning. The [authored-content captures](../../tests/fixtures/authoring-content/README.md)
cover this output boundary.
