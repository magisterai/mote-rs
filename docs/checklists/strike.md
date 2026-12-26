# Strikethrough checklist

[Checklist index](README.md)

## Language and attributes

- [x] Quoted named-style shorthand, preserving the existing attribute and output
  rules; see [style application syntax](style.md#application-syntax).

- [x] One required inline body; no positional arguments.
- [x] kind: single or double; omission requests single.
- [x] style, font, size, color, and properties.
- [x] Markdown `~~text~~` lowers to a single-strike inline body; escaped and
  unmatched delimiters remain literal text.

## Scope and evidence

These entries inventory the approved language boundary. Output support is separate
from attribute retention; unsupported output properties must report diagnostics.
Office visual review remains pending.

Evidence: [language definition](../specification/semantic-formatting.md),
[implementation tests](../../tests/semantic_formatting.rs), and
[frozen captures](../../tests/fixtures/semantic-formatting/README.md).

The full property inventories include unsupported capabilities:

- [Word run properties](attributes/word-runs.md).
- [DrawingML text properties](attributes/drawing-text.md).
- [Word extensions](attributes/word-extensions.md).

Output notes: Word maps underline attributes, highlight `fill` and strike `kind`.
Other direct wrapper style/font/size/color attributes have no Word mapping and
produce source-located warnings; use surrounding spans. Native output takes the place and the
thickness of an underline and of a strike from the font, and rounds them to steps
of a three-hundredth of an inch in a document and to whole points on a slide, as
Word and PowerPoint do. An underline runs on straight through text of another size
and below a superscript. The figures of the fonts of Office are those of Office,
whatever font takes their place. The style `none` suppresses the underline
([tests](../../tests/stroke_measures.rs), and the
[underlines](../../tests/office/probes/underlines.mote) and
[powerpoint-underlines](../../tests/office/probes/powerpoint-underlines.mote)
probes).

Markdown lowering is covered by [authoring content tests](../../tests/authoring_content.rs).
