# Pages, headers and footers

> Page size and margins, columns, sections, covers and other pages without a body, and the running headers and footers with page numbers.

The `#document` declaration sets up the pages of a document. Headers and footers
repeat on every page, and a **section** changes the setup for part of the
document.

## Size and margins

```mote
#document(
  page = { size = "a4", orientation = "portrait" },
  margin = { top = cm(2.5), bottom = cm(2.5), left = cm(2), right = cm(2), header = cm(1.2), footer = cm(1.2) }
)

The page is A4 with two-centimetre side margins.
```

`page.size` is `letter`, the default, `legal`, `tabloid`, `a3`, `a4` or `a5`;
`page.width` and `page.height` give any other size. The margins `header` and
`footer` are the distances from the page edges to the running text.

## Columns

```mote
#document(columns = { count = 2, gap = pt(18), separator = true })

Text flows down the first column and continues in the second.

#break(type = "column")

The column break moves this paragraph to the second column.
```

## Headers and footers

The `#header` and `#footer` directives precede the body. A page number is a
field, evaluated when the pages are laid out:

```mote
#header[#paragraph(alignment = "right")[Quarterly report · Confidential]]
#footer[#paragraph(alignment = "center")[Page #page_number() of #page_number(kind = "total")]]

# Results

The body starts here.
```

The argument `pages` declares a header or a footer for particular pages: `"first"`
for the first page and `"even"` for those with an even number. An empty body leaves
the page without one, as a title page usually is:

```mote
#header[Quarterly report]
#header(pages = "first")[]
#footer[#paragraph(alignment = "right")[#page_number()]]
#footer(pages = "even")[#paragraph(alignment = "left")[#page_number()]]

# Quarterly report

The body starts here.
```

Within a `#section`, `pages = "first"` means the first page of that section.

A header can hold a whole line of formatted text. The research note on the
[introduction](../index.md) sets its running header with two character styles and
a right-aligned tab stop:

```mote
#style "Running" (type = "character", run = { size = pt(8), color = "#6b7891" })
#style "Brand" extends "Running" (type = "character", run = { bold = true, color = "#14213d" })

#header[#paragraph(tabs = { right = inch(6.5) })[#span "Brand"[MERIDIAN TRANSIT SURVEY]#tab()#span "Running"[Research Note 7]]]

The body of the note.
```

## Sections

A `#section` gives part of the document its own page setup, headers and footers,
and can restart the page numbers.

```mote
#footer[Page #page_number()]

# Report

Portrait text.

#section(page = { orientation = "landscape" }, page_numbering = { restart = true, start = 1 })[
  #header[Appendix A]
  #footer[]

  A landscape page for a wide table.
]

Portrait text resumes on a new page.
```

An empty `#footer[]` removes the inherited footer within the section. A section
begins on a new page unless it states `properties = { start = "continuous" }`.

## Breaks and pagination

A line of three plus signs, `+++`, begins a new page, as `#break()` does. A paragraph or heading with `keep_with_next = true`
stays on the page of the block after it, and `page_break_before = true` begins a
page.

```mote
#document(page = { width = inch(5), height = inch(2) }, margin = { top = inch(0.4), bottom = inch(0.4), left = inch(0.5), right = inch(0.5) })

The first page.

+++

The second page.
```

## A section on the same page

A section whose `properties` state `start = "continuous"` begins without a page
break. This is how to write a single-column title above a two-column body:

```mote
#document(page = { width = inch(6), height = inch(4) }, margin = { top = inch(0.5), bottom = inch(0.5), left = inch(0.5), right = inch(0.5) })

# Field notes

#section(properties = { start = "continuous" }, columns = { count = 2, gap = pt(18) })[
  The first column holds the opening of the note, and runs to the foot of its
  column before the text continues.

  #break(type = "column")

  The second column begins here, after the column break.
]
```

## A cover, and other pages without a body

Text flows through the pages of a document. A section with `body = false` has
pages that hold only what is put on them: loose text is stacked within the
margins, and an object with `x` and `y` stands at its place. A cover is such a
page.

```mote
#document(page = { width = inch(6), height = inch(4) }, margin = { top = inch(0.6), bottom = inch(0.6), left = inch(0.7), right = inch(0.7) })

#section(body = false, background = "#14213d", margin = { top = inch(1.4) })[
  # #span(color = "#ffffff")[Field notes]

  #paragraph[#span(color = "#c8d3ea", size = pt(14))[The southern array, 2026]]

  #shape(position = { x = inch(0), y = inch(3.7), width = inch(6), height = inch(0.3) }, fill = "#f08a3c")[]
]

The text begins on the page after the cover.
```

Each `+++` within the section begins another such page. A whole document of them
is a [slide deck](slides.md) or, with one page, a
[diagram](shapes.md#a-page-for-a-diagram).

## A background

The `background` of the document lies behind every page, and that of a section
replaces it there. It is a color, or an object with the `src` of a picture and its
`fit`.

```mote
#document(background = "#fdf6e3", page = { width = inch(5), height = inch(2) }, margin = { top = inch(0.5), bottom = inch(0.5), left = inch(0.6), right = inch(0.6) })

This text stands on tinted paper.

#section(background = "#1f3a5f")[
  #span(color = "#ffffff")[A dark section begins on a page of its own.]
]
```

## A custom page size

Any page size is given by `page.width` and `page.height`. A small page suits a
card, a label or a figure for another document.

```mote
#document(page = { width = inch(3.5), height = inch(2) }, margin = { top = inch(0.3), bottom = inch(0.3), left = inch(0.3), right = inch(0.3) })

#paragraph(alignment = "center")[#span(size = pt(16), bold = true)[Ada Lovelace]]
#paragraph(alignment = "center")[Analyst · Meridian Transit Survey]
```

## Reference

- [Page setup](../agents/references/page-setup.md) and
  [headers and footers](../agents/references/headers-and-footers.md)
  in the agent skill.
- [Document configuration](../language/document-configuration.md),
  [flow breaks](../language/flow-breaks.md),
  [sections and stories](../language/sections-and-stories.md) and
  [pages with and without a body](https://github.com/magisterai/mote-rs/blob/master/docs/specification/pages.md) in the language
  reference.

---

Previous: [Images and figures](images-and-figures.md) · Next: [Notes and references](notes-and-references.md) · Index of every page: [llms.txt](../llms.txt)
