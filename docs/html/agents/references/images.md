# Images and figures

> Images, their size and transforms, figures with numbered captions.

An **image** is a block holding a PNG, JPEG or GIF file. A **figure** groups a
block, such as an image, table or chart, with a **caption**, the text that
describes it.

## Images

The Markdown form is `![Alternative text](photo.png "Title")`, and the directive
form `#image("photo.png", ...)`. A path is resolved relative to the source file;
a network address is not fetched.

```mote
#image("photo.png", width = inch(3), alignment = "center", alt = "Survey site at dawn", spacing = { before = pt(6), after = pt(6) })
```

- Without `width` or `height`, an image takes its pixel size at 96 pixels per
  inch. With one of them, the other follows the image's proportions; with both,
  the image is stretched to that frame. An image wider than the text column is
  reduced to fit.
- An image is always a block of its own. It cannot stand within a line of text; one
  written within a sentence divides the paragraph. An icon beside words belongs in a
  table cell next to the cell of the words.
- The `alignment` argument is `left`, `center` or `right`.
- The `alt` argument is the alternative text read by assistive software.
- The `crop` table gives `left`, `top`, `right` and `bottom` percentages, and
  `rotation`, `flip_horizontal` and `flip_vertical` transform the image.
- The `content` table places the picture within its frame, which stays and cuts
  it off: `scale` in percent (above 100 enlarges, below 100 leaves a gap), or
  `width` and `height` to stretch it; `x` and `y`, the shift in percent of the
  frame; and `rotation` in degrees, as in
  `content = { scale = 120, x = 5, rotation = 20 }`. The `rotation` of the image
  turns the frame as well.
- The `outline` argument cuts the image to an area of its frame, in the notation
  that a [shape](shapes.md#outlines) uses, and `kind` cuts it to a kind of shape:
  `outline = "M 0 0 L 1 0 L 0.75 1 L 0 1 Z"` slants the right edge, and
  `kind = "ellipse"` gives an oval. The image is cut and not deformed, and its
  border follows the outline. An image takes one of the two. The `corner_radius`
  argument, a length, belongs to `kind = "round_rect"`.
- The `opacity` argument fades the image: a fraction such as `0.4`, or a
  percentage such as `40` or `"40%"`. The faded image is drawn in DOCX, PPTX,
  PDF and PNG alike.
- The `border` table gives the `width`, `color` and `style` of a line about the
  image, which keeps its size, and `link` makes the image a hyperlink in DOCX
  and PDF.

## Figures and captions

```mote
#figure(numbering = { enabled = true })[
  #image("photo.png", width = inch(3), alignment = "center")
  #caption(position = "below")[The survey site at dawn.]
]
```

- The `#caption` directive holds inline text, and its `position` is `above` or
  `below`. The editable DOCX keeps the order in which the caption is written, so
  the caption belongs on the side where it should appear.
- With `numbering = { enabled = true }`, the caption begins with a bold label and
  number such as "Figure 1. ". The label is "Table" when the figure itself has
  `kind = "table"`, as in `#figure(kind = "table", numbering = { enabled = true })`,
  and "Figure" otherwise; the `numbering` table also accepts `label`, `start`,
  `format` and `separator`.
- A `#label("name")` inside the figure lets the text refer to its number, as
  described in [notes and references](notes-and-references.md).
- The content of a figure and its caption stay on one page: a figure that the
  foot of a page cannot hold moves whole to the next page.

## Limits

- Images are placed in the flow of the text. The `placement` argument, which
  describes floating and wrapped images, is retained without effect, and a
  warning reports that ordinary flow is used.
- An image inside a list item or quotation appears as its alternative text in
  square brackets in PDF and PNG output; the DOCX keeps the image.
- A missing or unreadable file produces a warning and placeholder text.

---

Previous: [Tables](tables.md) · Next: [Notes, links and references](notes-and-references.md) · Index of every page: [llms.txt](../../llms.txt)
