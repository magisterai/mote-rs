# Slide decks

> Decks as pages on which each thing stands where it is put, from Markdown or from placed boxes and shapes, with backgrounds, styles, speaker notes and layouts.

Text flows from page to page, and a document makes as many pages as its text
needs. A slide is a page **without a body**: it holds what is put on it, and
nothing runs on to the next. A deck is a series of such pages, and the output is
an editable PowerPoint file, or PDF and PNG pages drawn by Mote.

![A title slide with a star and its transiting planet.](../assets/images/deck-1.png)
![A slide with three cards of figures.](../assets/images/deck-2.png)

## A deck from Markdown

The argument `body = false` makes the pages of a document slides, and a line of
three plus signs, `+++`, begins the next one.

```mote
#document(body = false, page = { size = "16:9" })

# Quarterly review

- Revenue rose by 12%.
- Two new markets.

+++

# Next quarter

- Hire two engineers.
- Open the southern office.
```

What states no place is **stacked** within the margins, in its order. A line of
`---` is a line across the slide, and a heading begins no slide: only `+++` does.

The size `16:9` is 13.333 by 7.5 inches, and `4:3` is 10 by 7.5 inches. A
`width` and a `height` give any other.

> [!TIP]
> A slide with more text than it holds is not reduced. The text runs past the
> margin, and a warning says so. Begin another slide, or shorten the text.

## Placed objects

An object that states a `position` stands there, measured from the top-left
corner of the slide. A **box** holds text, images, tables or charts, and shapes
and lines stand beside boxes, as described in [Shapes and diagrams](shapes.md).

```mote
#document(body = false, page = { size = "16:9" })

#box(position = { x = inch(0.6), y = inch(0.4), width = inch(12), height = inch(1) })[
  # Results
]
#box(position = { x = inch(0.6), y = inch(1.6), width = inch(5.8), height = inch(4.5) },
     fill = "#f8fafc", text = { size = pt(20), fit = "shrink" })[
  - Revenue rose by 12%.
  - Retention improved.
]
#box(position = { x = inch(6.8), y = inch(1.6), width = inch(5.8), height = inch(4.5) })[
  #chart(kind = "column", data = { categories = { "Q1", "Q2" }, series = { { name = "Revenue", values = { 10, 12 } } } })
]
```

Text that does not fit its box is cut off, with a warning. The argument
`text = { fit = "shrink" }` reduces the text of a box until it fits.

A slide may mix the two. The stack disregards what has a place, so that a
picture can stand beside a list, and `wrap = "behind"` puts a shape behind the
text:

```mote
#document(body = false, page = { size = "16:9" })

#shape(position = { x = inch(0), y = inch(0), width = inch(13.333), height = inch(2.4) }, fill = "#dbeafe", wrap = "behind")[]

# The survey site

- The array stands at 2,400 metres.
- It records 118 clear nights a year.

#box(position = { x = inch(7.6), y = inch(2.8), width = inch(4.8), height = inch(4) }, fit = "cover")[
  #image("photo.png", alt = "The survey site")
]
```

## Look, background and footer

The styles of the document are those of its slides: the font, the size and the
color of `Normal` reach every text, the lists and the labels of charts too. The
`background` of the document holds for all slides, and a section gives its own
slides another. A footer, and a page number in it, are written as in any
document.

```mote
#document(body = false, page = { size = "16:9" }, background = "#0b1226")
#style "Normal" (run = { font = "Helvetica", size = pt(22), color = "#e8ecf6" })
#style "Heading1" extends "Normal" (run = { size = pt(40), bold = true })
#footer[#span(color = "#ffffff")[Meridian Transit Survey · #page_number()]]

#section(background = "#c2581d", margin = { top = inch(2.8) })[
  # One planet, three numbers
]

# What we measured

- A radius of 2.2 Earths.
- An orbit of 11.8 days.
```

A background is a color, or an object with the `src` of a picture and its `fit`.

## Speaker notes

What `#speaker_notes` holds is said and not shown. The notes belong to the slide on
which they stand, and PowerPoint has them beneath it.

```mote
#document(body = false, page = { size = "16:9" })

# Quarterly review

- Revenue rose by 12%.

#speaker_notes[
  Open with the headline number, and pause.

  The two new markets come on the next slide.
]
```

## Slides in a document

The same argument on a section puts slides among the pages of a text. A report
can begin with a cover, and show a drawing on a page of its own:

```mote
#section(body = false, background = "#1f3a5f", margin = { top = inch(3) })[
  # #span(color = "#ffffff")[Annual report]
]

# Introduction

This text has a body. It flows, and begins on the second page.
```

PDF, PNG and Word show all pages in their order. PowerPoint takes the slides
alone, and warns that it leaves the text out.

## A deck with a theme

The `#presentation` declaration is the older spelling of a deck, and still has
what the pages of a document do not: a `theme` with the accent colors of charts,
and the fields `footer`, `date` and `slide_number` of PowerPoint. In such a deck
each slide is a `#slide`, or begins at a heading of the first level or a line of
`---`.

```mote
#presentation(
  size = "wide",
  background = "#ffffff",
  theme = { colors = { accent1 = "#2563eb", text = "#1f2633" }, fonts = { heading = "Helvetica", body = "Helvetica" } },
  footer = "Meridian Transit Survey",
  slide_number = true
)

#slide(notes = "Open with the headline number.")[
  # Results

  - Revenue rose by 12%.
]
```

- `size` is `wide` (16:9), `standard` (4:3), or an object of `width` and `height`.
- `theme` gives the `colors` and `fonts` that text and charts inherit. A dark
  `background` requires a light `text` color.
- The `notes` of a slide are its speaker notes, as `#speaker_notes` are.

## Layouts

A **layout** is a named arrangement of **slots**. A slide names its layout and
fills each slot with `#box(slot = "name")`.

```mote
#document(body = false, page = { size = "16:9" })

#section(layout = "two_column")[
  #box(slot = "title")[#heading(level = 1)[Two markets]]
  #box(slot = "left")[North grew by 12%.]
  #box(slot = "right")[South grew by 4%.]
]
```

The built-in layouts are `title_slide`, `title_and_content`, `section_header`,
`two_column`, `comparison`, `image_and_caption`, `chart_and_caption` and
`blank`. A `#layout` declaration defines a custom layout, which can be
`based_on` another.

## A dark slide

The style `Normal` carries the color and the font of a deck, and a `#set shape(...)`
default formats every shape. Cards are shapes with text.

```mote
#document(body = false, page = { size = "16:9" }, background = "#0b1226")
#style "Normal" (run = { color = "#e8ecf6" })
#set shape(text = { alignment = "center", vertical_alignment = "center" })

#section[
  #speaker_notes[Three numbers.]
  #box(position = { x = inch(0.9), y = inch(0.7), width = inch(11.5), height = inch(1.1) },
       text = { size = pt(36), bold = true, color = "#ffffff" })[The planet in three numbers]
  #for card in { { x = 0.9, figure = "2.2", label = "Earth radii", fill = "#16204a" },
                 { x = 4.84, figure = "11.8", label = "days in an orbit", fill = "#16204a" },
                 { x = 8.78, figure = "1.3×", label = "the sunlight of Earth", fill = "#f08a3c" } } {
    #shape(kind = "round_rect", fill = card.fill,
           position = { x = inch(card.x), y = inch(2.2), width = inch(3.65), height = inch(4.2) })[
      #paragraph[#span(size = pt(72), bold = true)[#card.figure]]
      #paragraph[#span(size = pt(20))[#card.label]]
    ]
  }
]
```

The loop places three cards from a list, so that a fourth card is one more
entry.

## Pictures and tables on slides

A picture keeps its proportion in its box; `fit = "cover"` fills the box and
crops the excess. The `text` of a box sizes a table within it.

```mote
#document(body = false, page = { size = "16:9" })
#section[
  #box(position = { x = inch(0.7), y = inch(0.5), width = inch(12), height = inch(1) },
       text = { size = pt(40), bold = true })[A picture and a table]
  #box(position = { x = inch(0.7), y = inch(1.7), width = inch(5.6), height = inch(4.8) }, fit = "cover")[
    #image("photo.png", alt = "The survey site")
  ]
  #box(position = { x = inch(6.8), y = inch(1.7), width = inch(5.8), height = inch(3) }, text = { size = pt(22) })[
    | Rocket | Year |
    | :--- | ---: |
    | Saturn V | 1967 |
    | Falcon Heavy | 2018 |
  ]
]
```

## A custom layout

A `#layout` declaration names an arrangement once. It can be `based_on` a
built-in layout and restyle its slots, and every slide that names it follows.

```mote
#document(body = false, page = { size = "16:9" })
#layout(name = "report", based_on = "title_and_content")[
  #box(slot = "title", fill = "#14213d", text = { color = "#ffffff" })
]

#section(layout = "report")[
  #box(slot = "title")[#heading(level = 1)[Summary]]
  #box(slot = "content")[Both markets grew, and the southern office opened.]
]
```

## Reference

- [Slides](../agents/references/slides.md) in the agent skill.
- [Pages with and without a body](https://github.com/magisterai/mote-rs/blob/master/docs/specification/pages.md),
  [presentations](../language/presentations.md) and
  [presentation layouts](../language/presentation-layouts.md) in the
  language reference.

---

Previous: [Charts](charts.md) · Next: [Data, loops and conditions](data.md) · Index of every page: [llms.txt](../llms.txt)
