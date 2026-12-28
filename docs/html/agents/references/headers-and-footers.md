# Headers and footers

> Running text, page numbers, and sections that change them.

A **header** and a **footer** are running text repeated on every page of a
document, its pages without a body included.

## Declaration

The `#header` and `#footer` directives precede the body. Each takes one body of
block content, which may hold several paragraphs and their formatting.

```mote
#header[#paragraph(alignment = "right")[Quarterly report · Confidential]]
#footer[#paragraph(alignment = "center")[Page #page_number() of #page_number(kind = "total")]]

# Results

The body starts here.
```

The field `#page_number()` displays the current page, and
`#page_number(kind = "total")` the number of pages. A field is evaluated at
layout, so the numbers remain correct when the text reflows.

## Particular pages

The `pages` argument declares a header or a footer for particular pages. The value
`"first"` stands for the first page of the document or, within a section, of that
section; `"even"` stands for the pages with an even number. The first page takes
precedence, and a declaration without the argument covers every other page.

```mote
#header[Quarterly report]
#header(pages = "first")[]
#footer[Page #page_number()]
#footer(pages = "even")[#page_number() · Quarterly report]
```

## Spacing

- The `distance` argument is the distance from the page edge to the header or
  footer, and `height` is the space reserved for it.
- The document margins `margin.header` and `margin.footer` set these distances
  for the whole document and take precedence over `distance`.

The interval between `margin.header` and `margin.top` holds the header, and the
interval between `margin.footer` and `margin.bottom` holds the footer. A header
taller than its interval moves the top of the body down to its foot, and a footer
taller than its interval moves the foot of the body up to its top.

```mote
#document(margin = { top = inch(1.25), header = inch(0.5) })
#header(height = pt(24))[#paragraph(spacing = { after = pt(0) })[Board pack]]

Body text.
```

## Changes within a document

A **section** is a part of the document with its own page setup, written
`#section(...)[content]`. A header or footer declared inside a section replaces
the inherited one, and an empty body clears it. The `page_numbering` argument
restarts the page count.

```mote
#footer[Page #page_number()]

# Report

Main text.

#section(page = { orientation = "landscape" }, page_numbering = { restart = true, start = 1 })[
  #header[Appendix A]
  #footer[]

  Wide tables go here.
]
```

A different header or footer declared at the top level after body content also
begins a new section. An explicit `#section` is preferable, since it shows where
the break falls.

## Limits

- The PDF and PNG output displays page numbers in decimal; a `format` string takes
  effect only in DOCX.
- A table in the header or the footer of a slide becomes text in PPTX.
- Text that exceeds the reserved space is cut, with a warning.

---

Previous: [Page setup and sections](page-setup.md) · Next: [Lists](lists.md) · Index of every page: [llms.txt](../../llms.txt)
