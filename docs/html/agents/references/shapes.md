# Shapes

> Rectangles, ellipses and other geometry with fills, borders and text, lines and arrows, and groups.

A **shape** is positioned geometry with optional text, available in documents and
on slides, and written `#shape(...)[text]`. A **line**, written `#line(...)`, is a
straight connector with optional arrowheads, available on slides and within a
group. A **group**, written `#group[...]`, gathers shapes, lines and groups into
one drawing.

## A shape

```mote
#shape(
  position = { x = inch(5.5), y = inch(1), width = inch(2.5), height = inch(1.25) },
  kind = "round_rect",
  fill = "#dcfce7",
  border = { color = "#15803d", width = pt(1) },
  text = { size = pt(10), color = "#14532d", alignment = "center", vertical_alignment = "center" }
)[Key finding: retention rose for the third quarter running.]
```

- The `position` argument is required. It gives `width` and `height`, and
  optionally `x` and `y`.
- The `kind` argument is `rectangle`, the default, or one of the
  [kinds](#kinds) below.
- The `corner_radius` argument is a length, such as `pt(6)`, giving the corner
  of a `round_rect`. If the argument is omitted, the corner is a sixth of the
  shorter side, so a small tag and a large card receive different corners; a
  stated radius gives them the same corner.
- The `fill` argument is a color. The `border` argument gives `width`, `color`,
  `style` (`solid`, `dashed`, `dotted` or `none`) and `opacity`.
- The remaining appearance arguments are `opacity`, a percentage such as `35`;
  `rotation`, in degrees; `flip_horizontal` and `flip_vertical`; and
  `shadow = { color, blur, distance, angle, opacity }`.
- The optional body holds the shape's text: paragraphs, inline formatting and
  lists.

## Kinds

- Basic: `rectangle`, `round_rect`, `ellipse`, `triangle`, `right_triangle`,
  `diamond`, `parallelogram`, `trapezoid`, `pentagon`, `hexagon`, `octagon`,
  `plus` and `cloud`.
- Flowchart: `terminator` (start or end), `document`, `predefined_process`,
  `manual_input`, `preparation`, `delay`, `off_page_connector` and
  `stored_data`. A process is a `rectangle`, a decision a `diamond`, data a
  `parallelogram`, and a database a `cylinder`.
- Solids: `cylinder` and `cube`.
- Arrows: `right_arrow`, `left_arrow`, `up_arrow`, `down_arrow`,
  `left_right_arrow`, `notched_right_arrow`, `chevron`, `home_plate` (a step
  with a point) and `circular_arrow`.
- Callouts: `rect_callout`, `round_rect_callout` and `ellipse_callout`.
- Rectangle variants: `snip_rect` (one corner cut), `round_top_rect` (a tab),
  `folded_corner` (a note) and `frame`.
- Arcs and rings: `pie`, `donut` and `block_arc`.
- Braces and symbols: `left_brace`, `right_brace`, `star4`, `star5`, `heart`
  and `lightning_bolt`.

Three arguments adjust particular kinds, and warn on any other kind.

- The `tail` argument, `{ x, y }`, is the point at which the tail of a callout
  ends, measured as the `x` and `y` of the position are.
- The `angles` argument, `{ start, end }`, is in degrees clockwise from the
  right. A `pie` is the sector from `start` clockwise to `end`, a `block_arc`
  the arc so bounded, and a `circular_arrow` runs from `start` to its head at
  `end`.
- The `thickness` argument is a length: the width of the ring of a `donut`, of
  the band of a `frame`, or of the arc of a `block_arc`.

```mote
#presentation(size = "wide")
#slide[
  #shape(kind = "rect_callout", tail = { x = inch(4), y = inch(3.2) },
    position = { x = inch(1), y = inch(1), width = inch(2.4), height = inch(1.2) },
    fill = "#fef3c7")[Churn fell here.]
  #shape(kind = "pie", angles = { start = 270, end = 180 },
    position = { x = inch(5), y = inch(1), width = inch(1.5), height = inch(1.5) },
    fill = "#2563eb")
  #shape(kind = "donut", thickness = pt(10),
    position = { x = inch(7.5), y = inch(1), width = inch(1.5), height = inch(1.5) },
    fill = "#059669")
]
```

## Placement

In a document, a shape or a group **without** `x` and `y` stands in the text: it
takes the room of its frame between the paragraphs about it, and moves with
them.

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

#shape(position = { width = inch(3), height = inch(0.6) }, kind = "round_rect",
  fill = "#dcfce7", text = { size = pt(10), vertical_alignment = "center" })[Both stages are funded.]
```

- The objects of a group are measured from the corner of the group. A group in
  the text is as wide and as tall as its objects reach from that corner;
  `position = { width = inch(5), height = inch(2) }` states the frame instead.
- The `alignment` of a group in the text is `left`, `center` or `right`.
- A shape or a group in the text is not divided between pages or columns, and
  takes its room in a table cell as it does in the body.

In a document, a shape or a group **with** `x` and `y` is fixed: the coordinates
are measured from the top-left corner of the page on which the directive falls,
the object takes no room, and the text does not wrap around it. Such an object
belongs in a margin or behind text with a low `opacity`.

```mote
#paragraph[This line sits inside a highlighted band.]

#shape(
  position = { x = inch(1), y = inch(1), width = inch(6.5), height = pt(18) },
  fill = "#fde68a",
  opacity = 35
)
```

On a slide every object is placed: `x` and `y` are measured from the top-left
corner of the slide, and are zero where omitted.

A `#box` belongs to a slide alone, and a box in a document fails to compile. A
framed passage in a document is a shape with text, and a table, an image or a
chart stands in the text itself.

## Shape text

The `text` table sets defaults for the body: `font`, `size`, `color`, `bold`,
`italic`, `underline`, `alignment` (`left`, `center`, `right` or `justify`),
`vertical_alignment` (`top`, `center` or `bottom`), `margin` (lengths for `left`,
`right`, `top` and `bottom`) and `fit`. The `fit` value determines the treatment
of text that exceeds the shape:

- `clip`, the default, cuts the text at the shape's edge, with a warning;
- `shrink` reduces the text until it fits;
- `resize_shape` extends the text area downwards.

A table, image or page break inside a shape is omitted, with a warning.

## Lines and arrows

```mote
#presentation(size = "wide")
#slide[
  #line(
    from = { x = inch(1), y = inch(1) },
    to = { x = inch(4), y = inch(2) },
    border = { width = pt(2), color = "#28734f" },
    arrow = "triangle",
    cap = "round"
  )
]
```

The `arrow` argument is the marker at the end, one of `triangle`, `stealth`,
`diamond`, `oval` and `none`, or a table `{ start = "oval", end = "triangle" }`
giving both ends. The `cap` argument is `flat`, `round` or `square`. In a document
a line is drawn within a group; a line that stands alone appears as the text
`[line]`, with a warning.

An end of a line may name a shape of the same slide or group instead of a point.
The end then lies on the outline of the shape, at the connection site on the
given `side` (`top`, `bottom`, `left` or `right`), however the shape is slanted,
notched or turned, and PowerPoint keeps the line attached when the shape is
moved. A `site` number selects one of the sites of the shape directly.

```mote
#presentation(size = "wide")
#slide[
  #shape(name = "receive", kind = "parallelogram",
    position = { x = inch(1), y = inch(2), width = inch(1.8), height = inch(0.8) })[Input]
  #shape(name = "validate", kind = "chevron",
    position = { x = inch(4), y = inch(2), width = inch(1.8), height = inch(0.8) })[Ship]
  #line(from = { shape = "receive", side = "right" },
    to = { shape = "validate", side = "left" }, arrow = "triangle")
]
```

---

Previous: [Charts](charts.md) · Next: [Gantt charts](gantt.md) · Index of every page: [llms.txt](../../llms.txt)
