# Speaker notes checklist

[Checklist index](README.md)

## Language

- [x] One block body, no positional or named arguments.
- [x] The notes of the page without a body on which they stand; several follow each
  other, after the `notes` argument of a [slide](slide.md).
- [x] A paragraph for each block of the body, without its formatting.
- [x] A warning in text with a body, which has no page of its own.

## Outputs

- [x] PPTX: the notes page of the slide.
- [x] DOCX: left out, with a warning. PDF and PNG show none.
- [ ] Formatting, links and images within notes.

Evidence: [language definition](../specification/pages.md#speaker-notes) and
[page tests](../../tests/bodies.rs).
