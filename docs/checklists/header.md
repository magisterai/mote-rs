# Headers

[Directive index](README.md) · [Standard inventory](attributes/sections-and-stories.md)

- [x] One required block body; no positional arguments.
- [x] `height`, `distance`: nonnegative lengths; direct arguments override the corresponding `properties` entries.
- [x] `pages`: `"first"` for the first page of the section or of the document, `"even"` for the pages with an even number; without it, every other page.
- [x] `properties`: retained property object; unknown fields do not imply a rendering effect.
- [x] Top-level declarations apply to subsequent implicit sections; a change after content begins a new section.
- [x] Section-local content replaces the inherited story; an empty body clears it.

Language and model behavior is covered by [section tests](../../tests/sections.rs)
and the [specification](../specification/sections-and-stories.md).
[Output captures](../../tests/fixtures/sections-stories/README.md) cover complete
DOCX packages and native geometry/raster regression tests.

A story for the first page of a section and one for the pages with an even number
stand in DOCX as the `first` and the `even` part, and the
[story-pages](../../tests/office/probes/story-pages.mote) and
[story-page-blocks](../../tests/office/probes/story-page-blocks.mote) probes record
them.

Native support notes: current/total page fields are decimal. Number-format strings,
section vertical alignment, and odd/even or next-column section starts retain
editable DOCX mappings but warn about native limits. A header or footer taller than its
margin pushes the body, as Word does: the body begins at the foot of the header
and ends at the top of the footer, as the
[headers-and-footers probe](../../tests/office/probes/headers-and-footers.mote)
records and the [story tests](../../tests/tall_stories.rs) verify. A story whose
lines on a later page outgrow its height on the first page of its section omits
its trailing lines with a warning. Next-page and continuous sections, equal columns, numbering restarts,
local stories and mixed physical page sizes render natively.
