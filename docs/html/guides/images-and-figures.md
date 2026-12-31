# Images and figures

> Images and their size, crop and transforms, and figures with numbered captions.

An **image** is a PNG, JPEG or GIF file placed in the text. A **figure** groups an
image, a table or a chart with a **caption**, and can number it.

## Images

The Markdown form is `![Alternative text](photo.png)`. The `#image` directive
adds size, alignment and transforms:

```mote
![The survey site at dawn](photo.png)

#image("photo.png", width = inch(3), alignment = "center", alt = "The survey site at dawn")
```

- A path is relative to the source file. An address on the network is not
  fetched.
- Without `width` or `height`, an image takes its pixel size at 96 pixels to the
  inch. With one of them, the other follows the proportions of the image.
- An image wider than the text column is reduced to fit.
- `alt` is the text read by assistive software, and is kept in every output.
- An image always has a place of its own between paragraphs. It cannot sit within a
  line of text, as it can in Word: an image written in the middle of a sentence
  divides the paragraph in two.

## Crop, rotation and opacity

```mote
#image("photo.png", width = inch(2.5), crop = { left = 10, right = 10 }, rotation = 5, opacity = 0.8,
       border = { width = pt(1), color = "#cbd5e1" })
```

The `crop` object gives percentages from each edge; `rotation` is in degrees,
and `flip_horizontal` and `flip_vertical` mirror the image.

## Placing the picture within its frame

The width and the height of an image make a **frame**. The picture within it is
the **content** of the image, and the `content` object scales, moves and turns
the picture while the frame stays where it is.

```mote
#image("photo.png", width = inch(2.5), height = inch(1.6), content = { scale = 140, x = 5, rotation = 12 },
       border = { width = pt(1), color = "#cbd5e1" })
```

A `scale` above 100 enlarges the picture, which the frame then cuts off; one
below 100 leaves a gap about it. `x` and `y` move it by percentages of the frame.

## Figures and captions

```mote
#figure(numbering = { enabled = true })[
  #image("photo.png", width = inch(3), alignment = "center")
  #caption(position = "below")[The survey site at dawn.]
]
```

With numbering enabled, the caption begins with a label and a number, such as
“Figure 1.”. A figure whose `kind` is `table` is labelled “Table”. A figure and
its caption stay together on one page.

A `#label("name")` inside a figure lets the text refer to its number, as
described in [notes and references](notes-and-references.md).

> [!NOTE]
> An image is placed in the flow of the text. Text does not wrap around it, and
> the `placement` argument for floating images is kept without effect, with a
> warning.

## A figure of a table or a chart

A figure can hold any block. A figure of `kind = "table"` is numbered in its own
sequence and labelled “Table”.

```mote
#figure(kind = "table", numbering = { enabled = true })[
  #caption(position = "above")[Revenue by region, in millions.]
  #table(width = inch(3))[
    #row[#cell[North] #cell(alignment = "right")[4.2]]
    #row[#cell[South] #cell(alignment = "right")[3.1]]
  ]
]

#figure(numbering = { enabled = true })[
  #chart(kind = "bar", width = inch(4), height = inch(1.8),
         data = { categories = { "North", "South" }, values = { 4.2, 3.1 } })
  #caption[The same figures as a chart.]
]
```

The caption is written on the side where it should appear, since the Word
document keeps the order of the source.

## Reference

- [Images and figures](../agents/references/images.md) in the agent
  skill.
- [Images](../language/images.md) and
  [figures and captions](../language/figures-and-captions.md) in the
  language reference.

---

Previous: [Lists and tables](lists-and-tables.md) · Next: [Pages, headers and footers](pages.md) · Index of every page: [llms.txt](../llms.txt)
