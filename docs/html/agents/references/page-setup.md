# Page setup and sections

> Page size, orientation, margins, columns, sections and breaks.

The `#document` declaration sets the page size, margins and columns of a
document. A **section** is a part of the document with its own page setup.

## Page size and margins

```mote
#document(
  page = { size = "a4", orientation = "portrait" },
  margin = { top = cm(2.5), bottom = cm(2.5), left = cm(2), right = cm(2), header = cm(1.2), footer = cm(1.2) }
)

The page is A4 with two-centimetre side margins.
```

- The `page.size` value is `letter`, `legal`, `tabloid`, `a3`, `a4` or `a5`, and
  `page.orientation` is `portrait` or `landscape`. The fields `page.width` and
  `page.height` give any other size.
- The `margin` table gives `top`, `bottom`, `left` and `right`, the distances
  `header` and `footer` from the page edges to the running text, and `gutter`, a
  binding margin.
- The default page is Letter, portrait.

## Columns

```mote
#document(columns = { count = 2, gap = pt(18), separator = true })

Text flows down the first column and continues in the second.

#break(type = "column")

The column break moves this paragraph to the second column.
```

The `columns` table gives `count`, the `gap` between columns, and `separator`,
which draws a rule between them. The columns are of equal width.

## Sections

```mote
# Report

Portrait text.

#section(page = { orientation = "landscape" }, columns = { count = 1 })[
  ## Appendix

  A landscape page for a wide table.
]

Portrait text resumes on a new page.
```

- A section takes `page`, `margin` and `columns` tables, which override the
  document's setup, and its own headers and footers, as described in
  [headers and footers](headers-and-footers.md).
- The `properties = { start = "continuous" }` argument begins a section on the
  same page rather than a new one; `next_page`, the default, `odd_page` and
  `even_page` are the other values.
- The `page_numbering = { restart = true, start = 1 }` argument restarts the page
  numbers.

## Pages without a body

Text flows through the pages of a section, unless the section states
`body = false`. Its pages then hold what is put on them: loose text is stacked
within the margins, and an object with `x` and `y` stands at that place, measured
from the corner of the page. A cover is such a page.

```mote
#footer[Page #page_number()]

#section(body = false, background = "#14213d", margin = { top = inch(3) })[
  # #span(color = "#ffffff")[Annual report]

  #shape(position = { x = inch(0), y = inch(10), width = inch(8.5), height = inch(0.4) }, fill = "#f08a3c")[]
]

# Introduction

The text begins on the page after the cover.
```

- The `background` is a color, a gradient as that of a shape, or a table with an image `src` and a `fit` of
  `stretch`, `cover` or `contain`. Sections with a body and the document take one as
  well, which lies behind each of their pages.
- A `+++` within the section begins another page of the same kind.
- The header and the footer of the document appear on these pages as well; an empty
  `#footer[]` in the section removes them.
- The argument on `#document` makes every page such a page: a
  [deck](slides.md), or a diagram on a page of its own size.
- PPTX output holds only the pages without a body, and warns that the text is left
  out.

## Breaks

A line of three plus signs, `+++`, begins a new page, as the directive `#break()`
does, and `#break(type = "column")` begins a new column. A paragraph or heading with `page_break_before = true` begins a page, and
`keep_with_next = true` keeps a paragraph or heading on the page of the block
after it, whether a paragraph, a table, a chart or an image. The block that
begins a page after a page break lies at the head of the page without the space
before it. The directive `#break(type = "line")` sets an empty paragraph
between two blocks.

## Limits

- Columns of unequal width are not available.
- In PDF and PNG output, an odd-page or even-page section start and a section's
  `vertical_alignment` produce a warning; the DOCX applies them.

---

Previous: [Styles and fonts](styles-and-fonts.md) · Next: [Headers and footers](headers-and-footers.md) · Index of every page: [llms.txt](../../llms.txt)
