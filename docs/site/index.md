---
title: Introduction
description: Mote turns Markdown, extended where needed by short directives, into editable Word and PowerPoint files and into PDF and PNG pages.
---

Mote is a document engine. A source file is Markdown. Where Markdown is not enough, you add a **directive** such as `#chart(...)` or `#shape(...)[...]`. A single executable compiles the source to an editable
Word document or PowerPoint deck, or lays out its pages itself as PDF and PNG.

![A one-page research note produced by Mote, with a light curve, a two-column body, a table and a histogram.](../../readme/images/report-1.png)

## Why Mote exists

A document that reaches another person usually travels as a `.docx`, a `.pptx`
or a PDF. Asked for such a file, a language model usually writes a program that builds it one paragraph at a time, runs the program, and then needs an office suite to see the result. Mote replaces the program with a source of
a few dozen lines, and the office suite with its own layout:

- **The source stays small.** Any Markdown file is already a Mote document.
  Defaults for typography, page size and tables are declared once, separately from the text, and a few dozen lines take the place of a program.
- **The source is text, and a model edits text well.** A revision is a patch to a few lines, made with the same tools that edit code. To change a heading you edit one line; to add a table row you add one line; nothing else is rewritten. An Office file cannot be edited this way: it is a compressed archive of XML that must be unpacked, rewritten and packed again.
- **The result can be seen at once.** Mote lays out and paints PDF and PNG pages
  itself, in a fraction of a second and without starting another application.
  The pages follow the layout rules of Word and PowerPoint, so the rendered page is what the recipient will see. A writer, human or model, can render, look and correct in one loop.
- **The files stay editable.** The Word and PowerPoint output holds named styles,
  numbered lists, slide layouts, speaker notes and charts with embedded
  workbooks, so that the recipient can continue the work in Office.
- **Mistakes are reported, not guessed at.** An invalid source produces no output
  and one error naming its file, line and column.

## A first look

The source below is a complete Mote document. The first four lines are ordinary
Markdown; the chart is a directive.

```mote
# Observing run summary

The southern array recorded **118 clear nights**, with nine transits.

#chart(
  kind = "column",
  data = { categories = { "Mar", "Apr", "May" }, values = { 98, 82, 118 } },
  width = inch(5), height = inch(2.5)
)
```

The command `mote --format docx -o summary.docx summary.mote` writes a Word
document whose chart can be edited in Word; `--format pdf` and `--format png`
draw the same pages. The output shown under the source is drawn by Mote, as is the output under every example in these guides.

## A change is a patch

To give the chart a title and a second series, a writer can modify the relevant lines and leave the rest untouched:

```mote
# Observing run summary

The southern array recorded **118 clear nights**, with nine transits.

#chart(
  kind = "column", title = "Clear nights by month",
  data = { categories = { "Mar", "Apr", "May" }, series = {
    { name = "North", values = { 98, 82, 118 } },
    { name = "South", values = { 88, 101, 110 } } } },
  width = inch(5), height = inch(2.5)
)
```

The change is three lines of a text file. A model makes it with an ordinary edit, renders the page again, and sees immediately whether it is right.

## How this documentation is arranged

The guides are meant to be read in order: fundamentals first, then worked examples of common documents, then further topics that you can read as you need them.

```cards
zap | Quickstart | quickstart.md | Build Mote, write a first source, and render it to Word, PDF and PNG.
hash | Fundamentals | fundamentals/sources.md | Directives, their Markdown shorthand, values and styles: the whole grammar in five short pages.
type | Documents by example | guides/text.md | Text, lists, tables, images, page setup, notes, charts and slides, each shown by example.
database | Going further | guides/data.md | Data files, loops, Lua, shapes, diagrams, animation and mathematics.
bot | Mote for agents | agents/index.md | The agent skill, the Markdown of every page, and the loop of rendering and checking.
book-open | Language reference | ../specification/README.md | The specification of the language, chapter by chapter.
```

> [!TIP]
> Every page of this site is also published as Markdown at the same address
> with `.md` in place of `.html`, and the file `llms.txt` at the root of the site
> lists every page. The **Copy page** button above copies the Markdown of the
> current page.
