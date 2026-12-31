# Shapes

> Rectangles, ellipses and other geometry with fills, borders and text, lines and arrows, and groups.

A **shape** is positioned geometry with optional text, available on every page, and
written `#shape(...)[text]`. A **line**, written `#line(...)`, is a
connector with optional arrowheads. A **group**, written `#group[...]`, gathers shapes, lines and groups into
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
  [kinds](#kinds) below. A form that no kind gives is stated as an
  [outline](#outlines) instead.
- The `corner_radius` argument is a length, such as `pt(6)`, giving the corner
  of a `round_rect`. If the argument is omitted, the corner is a sixth of the
  shorter side, so a small tag and a large card receive different corners; a
  stated radius gives them the same corner.
- The `fill` argument is a color or a gradient:
  `fill = { gradient = { "#1e3a8a", "#38bdf8" }, angle = 0 }`. The `angle` is 90 if
  omitted, from top to bottom; `kind = "radial"` begins in the middle. A color may
  state its place: `{ color = "#f97316", position = 30 }`.
- The `border` argument gives `width`, `color`,
  `style` (`solid`, `dashed`, `dotted` or `none`) and `opacity`.
- The remaining appearance arguments are `opacity`, a percentage such as `35`;
  `rotation`, in degrees; `flip_horizontal` and `flip_vertical`; and
  `shadow = { color, blur, distance, angle, opacity }`.
- The optional body holds the shape's text: paragraphs, inline formatting and
  lists.

## Kinds

- Basic: `rectangle`, `round_rect`, `ellipse`, `triangle`, `right_triangle`,
  `diamond`, `parallelogram`, `trapezoid`, `pentagon`, `hexagon`, `heptagon`,
  `octagon`, `decagon`, `dodecagon`, `plus`, `cloud`, `l_shape`, `half_frame`,
  `diagonal_stripe`, `plaque` and `bevel`.
- Flowchart: `terminator` (start or end), `document`, `predefined_process`,
  `manual_input`, `preparation`, `delay`, `off_page_connector` and
  `stored_data`. A process is a `rectangle`, a decision a `diamond`, data a
  `parallelogram`, and a database a `cylinder`.
  Others are `multidocument`, `internal_storage`, `manual_operation`, `display`,
  `punched_card`, `punched_tape`, `summing_junction`, `or`, `collate`, `sort`, `merge`,
  `offline_storage`, `magnetic_disk`, `magnetic_drum` and `magnetic_tape`.
- Solids: `cylinder` and `cube`.
- Arrows: `right_arrow`, `left_arrow`, `up_arrow`, `down_arrow`,
  `left_right_arrow`, `notched_right_arrow`, `chevron`, `home_plate` (a step
  with a point), `circular_arrow`, `up_down_arrow`, `quad_arrow`, `left_up_arrow`,
  `left_right_up_arrow`, `bent_arrow`, `bent_up_arrow`, `u_turn_arrow`,
  `striped_right_arrow`, and `curved_right_arrow` with its `left`, `up` and `down` forms.
  A box with an arrow is `right_arrow_callout`, and likewise for the other directions.
- Callouts: `rect_callout`, `round_rect_callout`, `ellipse_callout` and `cloud_callout`;
  with a line, `border_callout1`, `accent_callout1` and `callout1`, whose number, 1 to 3,
  is that of the parts of the line.
- Rectangle variants: `snip_rect` (one corner cut), `round_top_rect` (a tab),
  `folded_corner` (a note) and `frame`.
- Arcs and rings: `arc` (a curve with a border), `pie`, `pie_wedge`, `chord`, `donut`,
  `block_arc` and `no_symbol`.
- Braces and brackets: `left_brace`, `right_brace`, `brace_pair`, `left_bracket`,
  `right_bracket` and `bracket_pair`.
- Stars and banners: `star4` to `star8`, `star10`, `star12`, `star16`, `star24`, `star32`,
  `explosion1`, `explosion2`, `ribbon`, `ribbon_up`, `curved_ribbon`, `curved_ribbon_up`,
  `vertical_scroll`, `horizontal_scroll`, `wave` and `double_wave`.
- Symbols: `heart`, `lightning_bolt`, `teardrop`, `sun`, `moon`, `smiley_face`, `gear6`,
  `gear9`, `funnel`, and `math_plus`, `math_minus`, `math_multiply`, `math_divide`,
  `math_equal` and `math_not_equal`.

Five arguments adjust particular kinds, and warn on any other kind.

- The `tail` argument, `{ x, y }`, is the point at which the tail of a callout
  ends, measured as the `x` and `y` of the position are.
- The `angles` argument, `{ start, end }`, is in degrees clockwise from the
  right. A `pie` is the sector from `start` clockwise to `end`, an `arc` its
  curve, a `block_arc` the band so bounded, and a `circular_arrow` runs from `start` to its head at
  `end`. In a source with Lua, write `{ from, to }`, because Lua reserves `end`.
- The `thickness` argument is a length: the width of the ring of a `donut`, of
  the band of a `frame`, or of the arc of a `block_arc` or a `circular_arrow`.
- The `head` argument, `{ width, angle }`, is the head of a `circular_arrow`: its
  width across the arc, and the degrees from the `end` to its point, as in
  `thickness = pt(6), head = { width = pt(14), angle = 6 }`.
- The `point` argument is a percentage from 0 to 200: how far the point of a
  `teardrop` reaches toward the corner of its frame, by default 100.

```mote
#document(body = false, page = { size = "16:9" })

#shape(kind = "rect_callout", tail = { x = inch(4), y = inch(3.2) },
  position = { x = inch(1), y = inch(1), width = inch(2.4), height = inch(1.2) },
  fill = "#fef3c7")[Churn fell here.]
#shape(kind = "pie", angles = { start = 270, end = 180 },
  position = { x = inch(5), y = inch(1), width = inch(1.5), height = inch(1.5) },
  fill = "#2563eb")
#shape(kind = "donut", thickness = pt(10),
  position = { x = inch(7.5), y = inch(1), width = inch(1.5), height = inch(1.5) },
  fill = "#059669")
```

## Outlines

The `outline` argument gives a shape any other form, in the path notation of SVG:
`M x y` begins a contour, `L x y`, `H x` and `V y` draw lines,
`Q x y x y` and `C x y x y x y` draw Bézier curves, and `Z` closes the contour.
Only capital letters are accepted, and an arc is written as curves.

A coordinate is a share of the frame, not a length: `0 0` is its upper left corner
and `1 1` its lower right corner.

```mote
#document(body = false, page = { size = "16:9" })

#shape(position = { x = inch(0), y = inch(0), width = inch(5), height = inch(7.5) },
  fill = "#003a70", outline = "M 0 0 H 1 L 0.75 1 H 0 Z")
#shape(position = { x = inch(6), y = inch(1), width = inch(2), height = inch(2) },
  fill = "#c2410c",
  outline = "M 0 0 H 1 V 1 H 0 Z M 0.25 0.25 H 0.75 V 0.75 H 0.25 Z")
#shape(position = { x = inch(9), y = inch(1), width = inch(3), height = inch(2) },
  border = { width = pt(3), color = "#003a70" },
  outline = "M 0 1 C 0.2 0 0.5 0 0.6 0.5 Q 0.8 1.2 1 0")
```

- The first shape is a slanted panel, the second a square with a square hole, and
  the third an open line.
- A contour within another leaves a hole.
- A shape takes a `kind` or an `outline`, not both. The text of the shape has the
  whole of the frame.

## Placement

In a document, a shape or a group **without** `x` and `y` stands in the text: it
takes the room of its frame between the paragraphs about it, and moves with
them. It never stands within a line of text: one written within a sentence
divides the paragraph. Such a shape begins at the left edge, and a group with
an `alignment`, as below, puts it in the middle or at the right.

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
the object takes no room, and the text does not wrap around it. It covers the text
of its page, wherever the source states it, unless `wrap = "behind"` puts it
behind the text; `"in_front"` is the default.

```mote
#paragraph[This line sits inside a highlighted band.]

#shape(
  position = { x = inch(1), y = inch(1), width = inch(6.5), height = pt(18) },
  fill = "#fde68a",
  wrap = "behind"
)
```

On a [page without a body](page-setup.md#pages-without-a-body), a shape or a group
without `x` and `y` is stacked beneath what stands before it.

A `#box` belongs to a page without a body, and a box in flowing text fails to
compile. A framed passage in a text is a shape with text, and a table, an image or
a chart stands in the text itself.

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
#document(body = false, page = { size = "16:9" })

#line(
  from = { x = inch(1), y = inch(1) },
  to = { x = inch(4), y = inch(2) },
  border = { width = pt(2), color = "#28734f" },
  arrow = "triangle",
  cap = "round"
)
```

The `arrow` argument is the marker at the end, one of `triangle`, `stealth`,
`diamond`, `oval` and `none`, or a table `{ start = "oval", end = "triangle" }`
giving both ends. The `cap` argument is `flat`, `round` or `square`. A line that
stands alone is fixed on its page, and a line of a group moves with the group.

The `route` argument is `straight`, `elbow`, which turns at right angles, or
`curved`. A routed line leaves a shape on the side that its end names, as in
`#line(from = { shape = "a", side = "right" }, to = { shape = "b", side = "top" },
route = "elbow", arrow = "triangle")`. It does not go round other shapes.

An end of a line may name a shape of the same page or group instead of a point.
On a page the shape must state `x` and `y`.
The end then lies on the outline of the shape, at the connection site on the
given `side` (`top`, `bottom`, `left` or `right`), however the shape is slanted,
notched or turned, and PowerPoint keeps the line attached when the shape is
moved. A `site` number selects one of the sites of the shape directly.

```mote
#document(body = false, page = { size = "16:9" })

#shape(name = "receive", kind = "parallelogram",
  position = { x = inch(1), y = inch(2), width = inch(1.8), height = inch(0.8) })[Input]
#shape(name = "validate", kind = "chevron",
  position = { x = inch(4), y = inch(2), width = inch(1.8), height = inch(0.8) })[Ship]
#line(from = { shape = "receive", side = "right" },
  to = { shape = "validate", side = "left" }, arrow = "triangle")
```

---

Previous: [Charts](charts.md) · Next: [Gantt charts](gantt.md) · Index of every page: [llms.txt](../../llms.txt)
