# Notes checklist

[Checklist index](README.md)

## Language

- [x] One block body, no positional or named arguments.
- [x] The notes of the page without a body on which they stand; several follow each
  other. Those of a section through which text flows, or else of the document.
- [x] A paragraph for each block of the body, without its formatting.

## Outputs

- [x] PPTX: the notes page of the slide.
- [x] JSON: `notes` of a section and of the document.
- [x] DOCX, PDF and PNG print none, and give no warning.
- [ ] Formatting, links and images within notes.

Evidence: [language definition](../specification/pages.md#notes) and
[page tests](../../tests/bodies.rs).
