# Footnotes and endnotes

> Inline note references, block note bodies, identifiers and Markdown definitions.

A **note** has an inline reference in the surrounding text and its own block
content. A footnote belongs at the bottom of the reference page; an endnote
belongs at the end of the document, after the content of the last section. Each
kind has an independent numbering sequence, which runs through the whole
document and does not restart at a section. Authored `id` metadata does not
select, reuse, or restart that sequence.

## Directives

`#footnote[content]` and `#endnote[content]` require exactly one body, which may be
empty. Their bodies accept the block content already defined in earlier chapters.
Only named arguments are accepted. The optional `id` is a string or number.
`properties` applies the established attribute override rules; extra fields remain
metadata and do not establish note formatting or output controls.

```mote
#paragraph[
  The result is provisional#footnote(id = "method")[The sample is small.].
  See the archive#endnote[Archive catalogue, volume 2.].
]
```

The paragraph contains two inline note elements, each with a paragraph body.
The first is a footnote with `id = "method"`; the second is an endnote.
Notes in notes or running stories retain their model structure, but outputs may
need visible fallbacks because those placements do not have ordinary note semantics.

A paragraph of a note keeps its style, its alignment, its indents and its spacing. One
that names no style takes the style `Footnote` or `Endnote` if the document declares it,
and `Normal` otherwise. Word knows these styles as its own `footnote text` and
`endnote text`.

```mote
#style "Footnote" extends "Normal" (
  run = { size = pt(8) },
  paragraph = { spacing = { after = pt(2) }, indent = { left = pt(14), hanging = pt(14) } }
)
```

## Markdown footnotes

`[^name]` inserts a footnote. A definition at the beginning of a line has the form
`[^name]: content`; its body extends to the end of that line. Definitions may follow
references. They do not produce body text and are evaluated only when first used.
The last definition of a name wins. A later reference reuses the evaluated body,
while producing another inline note element. A missing definition produces the
name as visible note content. Direct or indirect recursive definitions are errors.

```mote
A measured result[^method].

[^method]: Three independent samples.
```

This produces one paragraph containing a footnote with `id = "method"`, whose body
is the paragraph “Three independent samples.” The definition itself is absent
from the document body.

Output support and limits are recorded in the [footnote](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/footnote.md)
and [endnote](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/endnote.md) checklists.

---

Previous: [Figures and captions](figures-and-captions.md) · Next: [Bindings and property access](bindings.md) · Index of every page: [llms.txt](../llms.txt)
