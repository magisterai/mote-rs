# Slide decks

> Decks from Markdown or from positioned boxes and shapes, with themes, speaker notes and layouts.

The `#presentation` declaration makes a source a **deck**. The same language
writes its slides, and the output is an editable PowerPoint file or PDF and PNG
slides drawn by Mote.

![A title slide with a star and its transiting planet.](../assets/images/deck-1.png)
![A slide with three cards of figures.](../assets/images/deck-2.png)

## A deck from Markdown

A `#slide` whose body holds loose content is laid out automatically, and a
leading heading becomes its title.

```mote
#presentation(size = "wide")

#slide(notes = "Open with the headline number.")[
  # Quarterly review

  - Revenue rose by 12%.
  - Two new markets.
]

#slide[
  # Next quarter

  - Hire two engineers.
  - Open the southern office.
]
```

In a source that declares `#presentation`, each level-one heading also begins a
slide, and a line of `---` between blank lines separates slides.

## The deck

```mote
#presentation(
  size = "wide",
  background = "#ffffff",
  theme = { colors = { accent1 = "#2563eb", text = "#1f2633" }, fonts = { heading = "Helvetica", body = "Helvetica" } },
  footer = "Meridian Transit Survey",
  slide_number = true
)

#slide[
  # Results

  - Revenue rose by 12%.
]
```

- `size` is `wide` (16:9), `standard` (4:3), or an object of `width` and `height`.
- `theme` gives the `colors` and `fonts` that text and charts inherit. A dark
  `background` requires a light `text` color.
- `footer`, `date` and `slide_number` add those fields to every slide.
- The `notes` of a slide are its speaker notes.

## Positioned slides

A slide can instead place each object. A **box** holds text, images, tables or
charts at a `position` measured from the top-left corner; a wide slide is 13.333
by 7.5 inches.

```mote
#presentation(size = "wide")
#slide[
  #box(position = { x = inch(0.6), y = inch(0.4), width = inch(12), height = inch(1) })[
    #heading(level = 1)[Results]
  ]
  #box(position = { x = inch(0.6), y = inch(1.6), width = inch(5.8), height = inch(4.5) },
       fill = "#f8fafc", text = { size = pt(20), fit = "shrink" })[
    - Revenue rose by 12%.
    - Retention improved.
  ]
  #box(position = { x = inch(6.8), y = inch(1.6), width = inch(5.8), height = inch(4.5) })[
    #chart(kind = "column", data = { categories = { "Q1", "Q2" }, series = { { name = "Revenue", values = { 10, 12 } } } })
  ]
]
```

A slide holds either loose content or positioned objects, never both. Shapes and lines can be placed alongside boxes, as described in [Shapes and diagrams](shapes.md).

> [!TIP]
> Text that does not fit its box is cut off, with a warning. The argument
> `text = { fit = "shrink" }` reduces the text of a box until it fits.

## Layouts

A **layout** is a named arrangement of **slots**. A slide names its layout and
fills each slot with `#box(slot = "name")`.

```mote
#presentation(size = "wide")

#slide(layout = "two_column")[
  #box(slot = "title")[#heading(level = 1)[Two markets]]
  #box(slot = "left")[North grew by 12%.]
  #box(slot = "right")[South grew by 4%.]
]
```

The built-in layouts are `title_slide`, `title_and_content`, `section_header`,
`two_column`, `comparison`, `image_and_caption`, `chart_and_caption` and
`blank`. A `#layout` declaration defines a custom layout, which can be
`based_on` another.

## A dark, themed slide

The theme carries the colors and fonts of a deck, and a `#set shape(...)`
default formats every shape. Cards are shapes with text.

```mote
#presentation(size = "wide", background = "#0b1226",
  theme = { colors = { text = "#e8ecf6", accent1 = "#f08a3c" } })
#set shape(text = { alignment = "center", vertical_alignment = "center" })

#slide(notes = "Three numbers.")[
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
#presentation(size = "wide")
#slide[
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
#presentation(size = "wide")
#layout(name = "report", based_on = "title_and_content")[
  #box(slot = "title", fill = "#14213d", text = { color = "#ffffff" })
]

#slide(layout = "report")[
  #box(slot = "title")[#heading(level = 1)[Summary]]
  #box(slot = "content")[Both markets grew, and the southern office opened.]
]
```

## Reference

- [Slides](../agents/references/slides.md) in the agent skill.
- [Presentations](../language/presentations.md) and
  [presentation layouts](../language/presentation-layouts.md) in the
  language reference.

---

Previous: [Charts](charts.md) · Next: [Data, loops and conditions](data.md) · Index of every page: [llms.txt](../llms.txt)
