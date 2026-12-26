# Superscript checklist

[Checklist index](README.md)

## Language and attributes

- [x] Quoted named-style shorthand, preserving the existing attribute and output
  rules; see [style application syntax](style.md#application-syntax).

- [x] One required inline body; no positional arguments.
- [x] style, font, size, color, and properties.
- [x] Nested baseline changes and separate document/presentation sizing rules.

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

Native output draws a script of a document at the size and in the place that its
font states, but keeps its letters within the reach of the full letters, both in
half points as Word does. A script of a slide has two thirds of its size; a
superscript rises by three tenths of the size and a subscript falls by a quarter
of it less a point, in whole points as PowerPoint sets them. A document measures
the line by the full size of the script, a slide by the reduced size. Of nested
scripts the innermost counts. The evidence is in the probes
[script-sizes](../../tests/office/probes/script-sizes.mote),
[script-position](../../tests/office/probes/script-position.mote) and
[powerpoint-scripts](../../tests/office/probes/powerpoint-scripts.mote).
