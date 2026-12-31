# Shapes and diagrams

> Editable shapes with text, lines and arrows that connect them, groups, diagrams and Gantt charts, in documents and on slides.

A **shape** is editable geometry, with optional text, in a document or on a
slide. A **line** connects two points or two shapes, and a **group** gathers
shapes and lines into one drawing that Word and PowerPoint move as a unit.

## A shape

```mote
#shape(
  position = { width = inch(3), height = inch(1.1) },
  kind = "round_rect",
  fill = "#dcfce7",
  border = { color = "#15803d", width = pt(1) },
  text = { size = pt(10), color = "#14532d", alignment = "center", vertical_alignment = "center" }
)[Key finding: retention rose for the third quarter running.]
```

- `position` gives `width` and `height`, and optionally `x` and `y`.
- `kind` is `rectangle`, the default, or one of some 170 kinds: basic
  geometry such as `ellipse` and `hexagon`, flowchart symbols, arrows,
  callouts, braces, stars, banners, rings and signs. They are the shapes that
  Word and PowerPoint offer.
- `fill`, `border`, `opacity`, `rotation` and `shadow` set its appearance.
- The body holds its text, and `text.fit` is `clip`, `shrink` or `resize_shape`.

## In a document

A shape **without** `x` and `y` sits in the text flow between the surrounding paragraphs and moves with them. It
cannot sit within a line of text, as it can in Word: a shape written in the middle
of a sentence divides the paragraph in two. It begins at the left edge; a group with
an `alignment` puts it in the middle or at the right. A shape **with** `x` and `y` is fixed on the page and
takes no room; the text does not wrap around it. It lies in front of all text of
its page, or behind it with `wrap = "behind"`:

```mote
#document(page = { width = inch(6), height = inch(2.4) }, margin = { top = inch(0.5), bottom = inch(0.5), left = inch(0.6), right = inch(0.6) })

#shape(position = { x = inch(0.4), y = inch(0.4), width = inch(5.2), height = inch(0.58) }, fill = "#fde68a", wrap = "behind")[]

This paragraph is read over a tinted area, which lies behind it and moves none
of its lines.

The next paragraph stands below the tint.
```

A line that stands alone is fixed as well, since its ends state its place. In a
group, shapes and lines move with the text:

```mote
The plan has two stages.

#group(alignment = "center")[
  #shape(position = { x = inch(0), y = inch(0), width = inch(2), height = pt(20) },
    fill = "#2563eb", text = { size = pt(9), color = "#ffffff" })[Design]
  #shape(position = { x = inch(1.5), y = inch(0.4), width = inch(3), height = pt(20) },
    fill = "#059669", text = { size = pt(9), color = "#ffffff" })[Build]
  #line(from = { x = inch(0), y = inch(0.9) }, to = { x = inch(4.5), y = inch(0.9) },
    border = { width = pt(1), color = "#6b7280" }, arrow = "triangle")
]

Both stages are funded.
```

The objects of a group are measured from the corner of the group, and move with it. A
group without a place of its own stands in the text, or is stacked on a page without a
body. To group objects that are placed on a page without moving them, give the group the
corner of the page: `position = { x = inch(0), y = inch(0) }`.

## A page for a diagram

A diagram is a page without a body, as large as the drawing. An end of a line can
name a shape and a side instead of a point. The line then meets the outline of
the shape, and PowerPoint keeps it attached when the shape is moved.

```mote
#document(body = false, page = { width = inch(10), height = inch(2.6) })
#set shape(fill = "#dbeafe", border = { color = "#2563eb", width = pt(1) },
           text = { size = pt(14), alignment = "center", vertical_alignment = "center" })
#shape(name = "receive", kind = "parallelogram",
  position = { x = inch(0.8), y = inch(0.8), width = inch(2), height = inch(1) })[Input]
#shape(name = "check", kind = "diamond",
  position = { x = inch(4), y = inch(0.6), width = inch(2), height = inch(1.4) })[Valid?]
#shape(name = "store", kind = "cylinder",
  position = { x = inch(7.4), y = inch(0.7), width = inch(1.6), height = inch(1.2) })[Store]
#line(from = { shape = "receive", side = "right" }, to = { shape = "check", side = "left" },
  border = { color = "#1e3a8a", width = pt(1.5) }, arrow = "triangle")
#line(from = { shape = "check", side = "right" }, to = { shape = "store", side = "left" },
  border = { color = "#1e3a8a", width = pt(1.5) }, arrow = "triangle")
```

The `arrow` is `triangle`, `stealth`, `diamond`, `oval` or `none`, or an object
`{ start = "oval", end = "triangle" }` that gives both ends.

## Gantt charts

The library that Mote carries includes a Gantt component, written in Lua. It
draws dated rows as bars and milestones in a group of shapes, which remains
editable.

```mote lua
#import("components/gantt")
#let(tasks = {
  { task = "Discovery", start = "2026-01-05", ["end"] = "2026-01-23" },
  { task = "Design", start = "2026-01-19", ["end"] = "2026-02-20", color = "#7c3aed" },
  { task = "Design sign-off", start = "2026-02-20" },
  { task = "Build", start = "2026-02-16", ["end"] = "2026-04-24", color = "#059669" }
})

#gantt(tasks, width = inch(6.5), height = inch(2.2), today = "2026-03-10")
```

A row without an end is a milestone, drawn as a diamond on its day.

## A gallery of kinds

```mote
#document(body = false, page = { width = inch(10), height = inch(4.2) })
#set shape(fill = "#dbeafe", border = { color = "#2563eb", width = pt(1) }, text = { size = pt(11), alignment = "center", vertical_alignment = "center" })
#for entry in { { kind = "rectangle", x = 0.4, y = 0.4 }, { kind = "round_rect", x = 2.8, y = 0.4 },
                { kind = "ellipse", x = 5.2, y = 0.4 }, { kind = "diamond", x = 7.6, y = 0.4 },
                { kind = "hexagon", x = 0.4, y = 1.6 }, { kind = "cylinder", x = 2.8, y = 1.6 },
                { kind = "right_arrow", x = 5.2, y = 1.6 }, { kind = "chevron", x = 7.6, y = 1.6 },
                { kind = "terminator", x = 0.4, y = 2.8 }, { kind = "document", x = 2.8, y = 2.8 },
                { kind = "star5", x = 5.2, y = 2.8 }, { kind = "cloud", x = 7.6, y = 2.8 } } {
  #shape(kind = entry.kind, position = { x = inch(entry.x), y = inch(entry.y), width = inch(2), height = inch(1) })[#entry.kind]
}
```

The [shapes reference](../agents/references/shapes.md#kinds) lists
every kind, with the arguments `tail`, `angles` and `thickness` that adjust
callouts, arcs and rings.

## Appearance

```mote
#document(body = false, page = { width = inch(10), height = inch(2.2) })
#shape(position = { x = inch(0.5), y = inch(0.5), width = inch(2.6), height = inch(1.2) }, kind = "round_rect",
       fill = "#fef3c7", border = { color = "#b45309", width = pt(2), style = "dashed" })[Dashed border]
#shape(position = { x = inch(3.7), y = inch(0.5), width = inch(2.6), height = inch(1.2) }, kind = "round_rect",
       fill = "#dcfce7", shadow = { color = "#000000", blur = pt(8), distance = pt(4), angle = 45, opacity = 35 })[Shadow]
#shape(position = { x = inch(6.9), y = inch(0.5), width = inch(2.6), height = inch(1.2) }, kind = "round_rect",
       fill = "#2563eb", opacity = 50, rotation = 6, text = { color = "#ffffff" })[Turned, half opaque]
```

## Gradients

A `fill` with several colors runs from the upper to the lower edge. `angle` turns the
direction, clockwise from 0 for left to right, and `kind = "radial"` begins in the
middle. A color may state its place in percent. The `background` of a document or a
section takes the same.

```mote
#shape(position = { width = pt(260), height = pt(60) }, fill = { gradient = { "#1e3a8a", "#38bdf8" }, angle = 0 })

#shape(position = { width = pt(260), height = pt(60) }, fill = { gradient = { "#fde047", { color = "#f97316", position = 30 }, "#7c2d12" } })
```

## Reference

- [Shapes](../agents/references/shapes.md) and
  [Gantt charts](../agents/references/gantt.md) in the agent skill.
- [Shapes and lines](../language/drawings.md) in the language reference.

---

Previous: [Lua and functions](lua.md) · Next: [Animation and video](animation.md) · Index of every page: [llms.txt](../llms.txt)
