# Outputs and review

> The five outputs of one source, the document model between them, and the loop of rendering and checking.

One source has five outputs. Two are editable Office files, two are pages that
Mote lays out itself, and one is the document model that underlies them all.

## From source to output

Compilation has two stages. **Evaluation** reads the source and produces the
**document model**: the paragraphs, tables, charts and slides of the document,
with every style, default and value resolved. The model is independent of any
output. **Output** then writes the model in a chosen format.

| Format | Option | Produced by |
| --- | --- | --- |
| Document model | `--format json`, the default | Evaluation alone |
| Word | `--format docx` | An editable package, with named styles, lists and charts |
| PowerPoint | `--format pptx` | An editable package, with slides, notes and charts |
| PDF | `--format pdf` | Mote's own layout and painter |
| PNG | `--format png` | Mote's own layout and painter, one image per page |

The Word and PowerPoint packages are laid out by Office when they are opened.
The PDF and PNG pages are laid out by Mote, following Word's rules for documents
and PowerPoint's for slides, so that the pages Mote draws are the pages the
recipient sees.

## Documents and slides

Every page of a source is one of two kinds. Text flows through a page **with a
body**, and a page **without a body** holds what is put on it, as a slide does.
A file may hold both, and each output takes what it can show:

| Output | Pages with a body | Pages without a body |
| --- | --- | --- |
| PDF, PNG | Shown | Shown |
| Word | Text that flows | Sections of one page, with each object at its place |
| PowerPoint | Left out, with a warning | Slides |

No output refuses a file for what it holds. What a page cannot show costs a warning: a
footnote, for one, is left out of a slide, which has no text whose foot could hold it.
A file of text alone becomes slides
in PowerPoint, one for each heading of the first level, in automatic frames. For
PDF and PNG, `--layout` asks for the same:

```sh
mote --format png --layout presentation -o slides/ notes.md
```

The guide to [slide decks](../guides/slides.md) shows how the pages of a deck are
written.

## The loop of review

Mote is built for a loop of writing, rendering and checking:

1. Render the pages as PNG: `mote --format png -o pages/report report.mote`.
2. Look at every page, for overflow, overlap, empty areas and wrong breaks.
3. Read every warning, and resolve it.
4. Correct the source, and render again.

The PNG pages are cheap to produce, since no office suite is started, and they
are what the recipient will see. A model with vision can run this loop on its own.

## Errors and warnings

An **error** is a source that cannot be compiled: a missing bracket, an unknown
directive, or a value outside its range. The error is written to standard error
as `file:line:column: message`, the exit status is 1, and no output file is
written.

A **warning** is a source that compiled but did not render as written. The
common warnings are these:

- An attribute that the output does not support, or a misspelt attribute name.
- A font that is not installed, substituted in PDF and PNG.
- Text cut off at the edge of a box or a header.
- An image that could not be read, replaced by its alternative text.

A warning is written as `file:line:column: warning: message`, and the output is
still written. A warning is easy to miss, and it is the only sign of a misspelt attribute, so read the warnings after every change.

## The document model

Without `--format`, Mote prints the model as JSON. The model shows exactly how
the source was understood: which style a paragraph received, which defaults
applied, and what a loop produced.

```sh
mote report.mote | less
```

## Fonts

The Word and PowerPoint files name their fonts and do not embed them; the machine
that opens the file supplies them. The PDF and PNG output must measure and draw
each font, and so needs its file. A `#font` declaration can give the files
explicitly; otherwise Mote looks for an installed font, and substitutes another,
with a warning, if none is found. Declared font files make the PDF and PNG pages
identical on every machine.

## Validating Office packages

Word omits a part whose markup violates its schema without reporting an error.
In the repository, `cargo xtask validate report.docx` checks every XML part of a
package, embedded workbooks included, against the ECMA-376 schemas.

---

Previous: [Styles and defaults](styles.md) · Next: [Text and paragraphs](../guides/text.md) · Index of every page: [llms.txt](../llms.txt)
