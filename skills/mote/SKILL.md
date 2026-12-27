---
name: mote
description: The Mote markup language (.mote files), which compiles one source to editable Word (DOCX) and PowerPoint (PPTX) files and to PDF or PNG pages. The skill applies when a .mote file is to be written, edited or corrected, or when a report, letter or slide deck, still or animated, or the frames of a motion video are to be produced with the mote command; it does not apply to editing an existing .docx or .pptx file directly.
---

# Mote

The Mote language is Markdown extended by directives. A single source compiles to
an editable DOCX or PPTX file, or to PDF and PNG pages laid out as Word and
PowerPoint lay them out.

## Syntax

A **directive** has the form `#name(arguments)[body]`. The arguments are named,
written `name = value` and separated by commas; the body, in square brackets,
holds content.

- A string is quoted, as in `"center"`, and a color is a hex string, as in
  `"#2563eb"`.
- A length is written with a unit helper: `pt(12)`, `inch(1)`, `cm(2)` or `mm(5)`.
- Braces enclose both a property object, `{ before = pt(6), after = pt(6) }`, and
  an array, `{ "Q1", "Q2" }`.
- Markdown is valid wherever content is: `#` headings, paragraphs separated by
  blank lines, `**strong**`, `_emphasis_`, `` `code` ``, `- ` and `1. ` lists,
  `> ` quotations and pipe tables. Directives and Markdown may be mixed freely.
- The escapes `\#`, `\*`, `\]` and `\\` produce the literal characters in text.

## A document

```mote
#document(page = { size = "letter" }, margin = { top = inch(1), bottom = inch(1), left = inch(1), right = inch(1) })
#footer[Page #page_number() of #page_number(kind = "total")]

# Quarterly report

Revenue rose by **12%** in the second quarter.

#paragraph(alignment = "center", spacing = { before = pt(12) })[Prepared for the board.]

- Two new markets.
- Retention improved.
```

## Styles and defaults

A **style** is a named set of formatting, declared with `#style "Name"`. The style
`Normal` is the base paragraph style, and `Heading1` to `Heading6` format the
heading levels; `extends` inherits from another style. A quoted name after a
directive applies a style to that element. The `#set` directive gives defaults
to every following element of one kind, including elements written in Markdown.
A document that declares its typography once in this way is shorter, and easier
to change, than one that repeats attributes on each element.

```mote
#style "Normal" (run = { size = pt(11), color = "#1f2633" })
#style "Heading1" extends "Normal" (run = { size = pt(24), bold = true }, paragraph = { spacing = { after = pt(12) } })
#style "Lead" extends "Normal" (run = { size = pt(14), italic = true })
#set paragraph(spacing = { after = pt(8) })

# Observing run

#paragraph "Lead"[One clear signal.]

Ordinary paragraphs take the defaults.
```

## Pages with and without a body

Text flows through a page **with a body**, which is the default, and makes as many
pages as it needs. A page **without a body** holds what is put on it: a slide, a
diagram or a cover. The argument `body = false` of `#document` or `#section` makes
such pages, and a line of three plus signs, `+++`, begins the next page of either
kind. A deck is a document of pages without a body.

```mote
#document(body = false, page = { size = "16:9" })

# Quarterly review

- Revenue rose by 12%.
- Two new markets.

+++

# Next quarter

#shape(position = { x = inch(8), y = inch(2), width = inch(4), height = inch(1.5) }, fill = "#dbeafe")[Two engineers join in May.]

- Open the southern office.
```

What states no place is stacked within the margins, and an object with `x` and `y`
stands at that place on its page. The page references are
[slides](references/slides.md) for decks and
[page setup](references/page-setup.md) for covers.

## Compiling

```sh
mote report.mote --format docx -o report.docx
mote report.mote --format pdf -o report.pdf
mote report.mote --format png -o report      # report-1.png, report-2.png, ...
mote deck.mote --format pptx -o deck.pptx
mote report.mote                             # the evaluated model as JSON
mote deck.mote --format png --time 2 -o still     # the deck at 2 seconds
mote deck.mote --format png --frames 30 -o frame  # frame-0001.png, frame-0002.png, ...
```

An error stops compilation and names the file, line and column. A warning is
printed to standard error while the output is still written; each warning names
an element or attribute that did not render as written, and should be resolved.
The `--lua` option enables Lua expressions, which are disabled by default.
PNG output writes one file for each page, numbered from 1. Images and
data files are found relative to the source file. A font that is not installed
is substituted with a warning in PDF and PNG; a DOCX or PPTX file names the font
and the machine that opens the file supplies it.

## Common mistakes

- A directive takes named arguments, and a positional value is usually an error.
- A length without a unit is ambiguous: a bare page or margin number means
  twips, and a bare drawing size means EMUs.
- A shape or a group with `x` and `y` is fixed on its page, in front of the text or
  behind it with `wrap = "behind"`, and text does not wrap around it; one without
  them stands in the text. A box belongs to a page without a body.
- A line of `---` is drawn as a line, and a heading begins no page. A new page or
  slide begins at `+++` or `#break()`.
- A page without a body does not run on to another. Text beyond its margin is
  reported by a warning, and belongs on a page of its own after `+++`.
- Arithmetic and comparisons in an argument or a `#let`, and `#function`
  definitions, are Lua, and a source that uses them is compiled with `--lua`.
  The helpers `inch`, `pt`, `color`, `json` and `csv`, `#for` loops, `#if` on
  a single value and property paths such as `entry.x` need no option.
- A number begins with a digit: `0.5`, never `.5`.
- Quotation marks and dashes are kept as typed; a curly quote or an em dash is
  typed as that character.
- An unknown attribute is retained without effect. The only sign is a warning, so
  the warnings deserve attention after any change of attributes.

## Reference

Each page is short and self-contained. A task that touches several features
requires each of the corresponding pages.

- [Text and paragraphs](references/text.md): headings, paragraph spacing,
  indents, borders, inline formatting, line breaks, tabs and page breaks.
- [Styles and fonts](references/styles-and-fonts.md): paragraph and character
  styles, inheritance, font declarations and font files.
- [Page setup and sections](references/page-setup.md): page size, orientation,
  margins, columns, sections, breaks, and pages without a body such as a cover.
- [Headers and footers](references/headers-and-footers.md): running text, page
  numbers, and sections that change them.
- [Lists](references/lists.md): bulleted, numbered, nested and task lists.
- [Tables](references/tables.md): Markdown and directive tables, merged cells,
  borders, fills, repeated headers and table defaults.
- [Images and figures](references/images.md): images, their size and
  transforms, figures with numbered captions.
- [Notes, links and references](references/notes-and-references.md): footnotes,
  endnotes, hyperlinks, labels and cross-references to titles, numbers and pages.
- [Charts](references/charts.md): column, bar, line, area, pie and doughnut charts,
  with their data, colors, legends, labels and axes.
- [Shapes](references/shapes.md): rectangles, ellipses and other geometry with
  fills, borders and text, lines and arrows, and groups, fixed on a page, in front
  of the text or behind it, or standing in the text of a document.
- [Gantt charts](references/gantt.md): dated tasks drawn as bars and
  milestones along a time axis, in a document or on a slide.
- [Slides](references/slides.md): decks, placed boxes, backgrounds and footers,
  common arrangements, themes, speaker notes, built-in and custom layouts.
- [Animation](references/animation.md): effects on slide objects, values
  computed from the time, stills at a time and frames for a video.
- [Data, conditions and loops](references/data.md): bindings, JSON and CSV files,
  imports, conditions, loops, and number, money and date formatting.
- [Lua](references/lua.md): arithmetic, comparisons, string formatting and
  functions, with the `--lua` option.
