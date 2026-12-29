# Table of contents checklist

[Checklist index](README.md) · [Specification](../specification/anchors-and-references.md#table-of-contents)

- [x] No content body or positional arguments.
- [x] `levels`: positive integer, 3 if omitted: the deepest level of heading listed.
- [x] `keep_together`: boolean, false if omitted: an entry of the first level stays on one
  page with the deeper ones below it. DOCX emits `keepNext` on the entries, which Word
  drops if it builds the table anew. The
  [contents-kept-together](../../tests/office/probes/contents-kept-together.mote) probe
  records it. A slide warns.
- [x] `contents = false` on a [heading](heading.md) leaves it out.
- [x] Entries are paragraphs in the styles `TOC1` to `TOC9`, which a document may declare.
- [x] The number of a numbered heading, its text with its formatting, dots, and the page.
- [x] Allowed on a page, in a section and in a box or a shape; an error in a list, a cell or a quotation.

## Output

- PDF and PNG: each entry leads to its heading.
- DOCX: a TOC field with the entries and page numbers of the layout, which Word can
  update. Word lists the same headings then, as it was tried with the
  [contents](../../tests/office/probes/contents.mote) and
  [contents-numbered](../../tests/office/probes/contents-numbered.mote) probes. A
  heading that is left out has a style of its own based on that of its level.
- PPTX: the headings of the slides. The number of the slide is the link, and no dots
  lead to it. The [powerpoint-contents](../../tests/office/probes/powerpoint-contents.mote)
  probe records it.

Lists of figures and of tables are not defined.
