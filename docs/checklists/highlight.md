# Highlighted text checklist

[Checklist index](README.md)

## Language and attributes

- [x] Quoted named-style shorthand, preserving the existing attribute and output
  rules; see [style application syntax](style.md#application-syntax).

- [x] One required inline body; no positional arguments.
- [x] fill: normalized hexadecimal color.
- [x] style, font, size, color, and properties.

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
produce source-located warnings; use surrounding spans. Native wave underlines
use a shared sampled path; none suppresses the underline.

Native output fills one band across a line, whatever the sizes and the scripts of
its text. In a document it reaches from the ascender to the descender of the line
without the space that the spacing adds, and fills an exact line whole, as in Word.
On a slide it is as high as a single line whatever the spacing, as in PowerPoint.
See the [tests](../../tests/stroke_measures.rs) and the probes
[highlights](../../tests/office/probes/highlights.mote) and
[powerpoint-highlights](../../tests/office/probes/powerpoint-highlights.mote).
