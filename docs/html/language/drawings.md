# Shapes and lines

> Positioned geometry, appearance, shape text, and connector markers.

Shapes and lines describe positioned drawing objects. Their attributes and
children are retained as typed model values. Output support is tracked separately
in the [shape](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/shape.md) and [line](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/line.md) checklists.

## Shapes

`shape` takes named arguments and an optional block body. Its required `position`
object contains `width` and `height`, and may contain `x` and `y`. These four
fields use the existing nonnegative length rules. Plain text in a source body
becomes a paragraph.

The **place** of an object is the pair `x` and `y` of its position. A position
that states one of them takes zero inches for the other; a position that states
neither keeps neither. Within a group, and on a slide of a declared
[presentation](presentations.md), an object without a place stands at the origin of its
container. Elsewhere the place decides how the object stands:

- an object with a place is **fixed**: its coordinates are measured from the
  origin of the page on which it falls, and it takes no room in the text. It lies
  in front of the text of its page, wherever the source states it, or behind that
  text if `wrap` is `"behind"`; `"in_front"` is the default. A line is always
  fixed, since its ends state its place. Within a cell of a table it is measured as in
  Word: from the left edge of the cell and from the top of its text;
- an object without a place is **set in the text**: it stands between the blocks
  before and after it and takes the room of its frame, or of the smallest
  upright rectangle about its frame if the object is turned.

An object set in the text is a block of its own and never a part of a line. One that is
written within a paragraph divides it, and the words before and after it are separate
paragraphs. Word can hold a shape within a line of text; Mote has no such form. A shape
set in the text begins at the left edge of its column, since its `alignment` is that of its
own text; a group that states an `alignment` places the shapes that it holds.

On a page without a body, `wrap` states in the same way whether an object lies in
front of the other content of its page or behind it.

### Text about an object

The text of a document can give way to an object. The `wrap` of a shape, a group or an
[image](images.md) then states how:

| `wrap` | The text |
| --- | --- |
| `"square"` | runs beside the smallest upright rectangle about the object |
| `"tight"` | runs along the outline of the object, which is as wide at each height as the object there |
| `"top_and_bottom"` | stops above the object and goes on below it |

The `wrap` of a [table](tables.md) is `"square"` or is not stated.

An object that states no place then **floats**: it stands at a side of its column, level with
the block after it, and moves with that block. The side is the `alignment` of a group, an image
or a table, which is the left one unless stated. A shape has none, and floats on the right within
a group. An object that does not fit above the lower margin goes to the next page together with
the text beside it.

An object that states a place, by the `x` and `y` of its `position`, stands there. The `anchor` of
the position states from where they are measured:

| `anchor` | `x` | `y` | The object |
| --- | --- | --- | --- |
| `"page"`, if none is stated | from the left edge of the page | from its upper edge | is fixed to the page |
| `"paragraph"` | from the left edge of the column | from the top of the block after the object | moves with that block |

The text of its page gives way to an object that is fixed, whether the source states that text before
the object or after it. An object that moves with its paragraph may stand beside any part of it, and
below it; where it stands higher than its paragraph, the text before gives way to it as well. One that
the text runs about is kept between the sides of the page and between its margins, and goes to the next
page together with its paragraph if it does not fit below the top of that. An
`anchor` is stated of a shape, a group, an [image](images.md) or a [table](tables.md), with any `wrap`
or none.

A line runs on beyond an object in its middle. Nine points are kept free on both sides of an
object, and nothing above and below it. The room beside an object is filled from a quarter of an
inch on, if the next word fits into it; no word is divided there. An indent is measured from the
column, and so has no effect where the object reaches beyond it. The shading and the borders of a
paragraph leave the object free. A block that is no text, such as a chart or a table, stands
beside an object where there is room for the whole of it, and below the object elsewhere.

```mote
#group(alignment = "right", wrap = "tight")[
  #shape(position = { width = inch(2), height = inch(2) }, kind = "ellipse", fill = "#dbeafe")
]

The text of this paragraph runs along the circle on its right, and is as wide as the
column again below it.
```

Only the text of a document runs about an object. In a cell, a shape, a note, a header or a
footer, and on a page without a body, these three values and the anchor `"paragraph"` have no effect,
of which a warning is given.

```mote
#shape(position = {x = inch(1), y = inch(2), width = inch(3), height = inch(1)},
       kind = "rounded", fill = "#e6f2ed",
       border = {width = pt(1), color = "#28734f"})[
  A positioned drawing with editable text.
]
```

`kind` names one of the preset shapes of DrawingML, each of which the table
gives beside the preset that defines it. The aliases `rect`, `rounded`, and
`oval` normalize to `rectangle`, `round_rect`, and `ellipse`. An omitted kind
remains omitted in the model and uses rectangle geometry in output, unless the
shape states an [outline](#outlines) of its own. Optional `name` accepts a string
or number and becomes text.

| Family | Kinds, each with its preset where the names differ |
| --- | --- |
| Basic | `rectangle` (rect), `round_rect` (roundRect), `ellipse`, `triangle`, `right_triangle` (rtTriangle), `diamond`, `parallelogram`, `trapezoid`, `non_isosceles_trapezoid`, `pentagon`, `hexagon`, `heptagon`, `octagon`, `decagon`, `dodecagon`, `plus`, `cloud`, `l_shape` (corner), `half_frame`, `diagonal_stripe` (diagStripe), `plaque`, `bevel` |
| Flowchart | `terminator`, `document`, `multidocument`, `input_output`, `predefined_process`, `internal_storage`, `manual_input`, `manual_operation`, `preparation`, `delay`, `display`, `off_page_connector`, `punched_card`, `punched_tape`, `summing_junction`, `or`, `collate`, `sort`, `merge`, `offline_storage`, `magnetic_disk`, `magnetic_drum`, `magnetic_tape` and `stored_data` (flowChartOnlineStorage); the others are the presets `flowChart` with the name of the kind |
| Solids | `cylinder` (can), `cube` |
| Arrows | `right_arrow`, `left_arrow`, `up_arrow`, `down_arrow`, `left_right_arrow`, `notched_right_arrow`, `chevron`, `home_plate`, `circular_arrow`, `up_down_arrow`, `quad_arrow`, `left_up_arrow`, `left_right_up_arrow`, `bent_arrow`, `bent_up_arrow`, `u_turn_arrow` (uturnArrow), `striped_right_arrow`, `swoosh_arrow`, `curved_right_arrow`, `curved_left_arrow`, `curved_up_arrow`, `curved_down_arrow`, `left_circular_arrow`, `left_right_circular_arrow` |
| Arrows with a box | `right_arrow_callout`, `left_arrow_callout`, `up_arrow_callout`, `down_arrow_callout`, `left_right_arrow_callout`, `up_down_arrow_callout`, `quad_arrow_callout` |
| Callouts | `rect_callout` (wedgeRectCallout), `round_rect_callout` (wedgeRoundRectCallout), `ellipse_callout` (wedgeEllipseCallout), `cloud_callout` |
| Callouts with a line of one, two or three parts | `callout1`, `callout2`, `callout3`; with a border `border_callout1` to `border_callout3`; with a bar `accent_callout1` to `accent_callout3`; with both `accent_border_callout1` to `accent_border_callout3` |
| Rectangle variants | `snip_rect` (snip1Rect), `snip_top_rect` (snip2SameRect), `snip_diagonal_rect` (snip2DiagRect), `snip_round_rect`, `round_top_rect` (round2SameRect), `round_single_rect` (round1Rect), `round_diagonal_rect` (round2DiagRect), `folded_corner`, `frame` |
| Arcs and rings | `arc`, `pie`, `pie_wedge`, `chord`, `donut`, `block_arc`, `no_symbol` (noSmoking) |
| Braces and brackets | `left_brace`, `right_brace`, `brace_pair`, `left_bracket`, `right_bracket`, `bracket_pair` |
| Stars and banners | `star4`, `star5`, `star6`, `star7`, `star8`, `star10`, `star12`, `star16`, `star24`, `star32`, `explosion1` (irregularSeal1), `explosion2` (irregularSeal2), `ribbon`, `ribbon_up` (ribbon2), `curved_ribbon` (ellipseRibbon), `curved_ribbon_up` (ellipseRibbon2), `left_right_ribbon`, `vertical_scroll`, `horizontal_scroll`, `wave`, `double_wave` |
| Symbols | `heart`, `lightning_bolt`, `teardrop`, `sun`, `moon`, `smiley_face`, `gear6`, `gear9`, `funnel`, `math_plus`, `math_minus`, `math_multiply`, `math_divide`, `math_equal`, `math_not_equal` |
| Buttons | `action_button_blank`, `action_button_home`, `action_button_help`, `action_button_information`, `action_button_back_previous`, `action_button_forward_next`, `action_button_beginning`, `action_button_end`, `action_button_return`, `action_button_document`, `action_button_sound`, `action_button_movie` |
| Marks | `corner_tabs`, `square_tabs`, `plaque_tabs`, `chart_x`, `chart_star`, `chart_plus` |

A process of a flowchart is a `rectangle`, or a `round_rect` where it is an alternative one,
a decision a `diamond`, a connector an `ellipse`, and an extraction a `triangle`: the presets
of these names have the same form. The kinds `funnel`, `chart_x`, `chart_star` and
`chart_plus` have no connection sites, so that no line can join them.

Six arguments adjust the preset of a kind. On a shape of another kind each is
retained without effect, and output reports a warning.

`corner_radius` is a nonnegative length: the radius of each corner of a
`round_rect` shape. The radius is at most half the shorter side of the shape,
and a greater length is drawn as that half. If `corner_radius` is omitted, the
radius is one sixth of the shorter side, so that the corner grows with the
shape.

```mote
#shape(position = {width = inch(3), height = inch(2)}, kind = "round_rect",
       corner_radius = pt(6), fill = "#dcfce7")[A card]
#shape(position = {y = inch(2.5), width = inch(1), height = inch(0.3)},
       kind = "round_rect", corner_radius = pt(6), fill = "#dcfce7")[A tag]
```

`tail` is a table of the lengths `x` and `y`: the point at which the tail of a
`rect_callout`, a `round_rect_callout`, an `ellipse_callout` or a `cloud_callout` ends, measured
from the origin from which the `x` and `y` of the position of the shape are
measured. A coordinate that is omitted keeps the default of the preset, whose
tail ends below the left half of the frame. The tail turns and flips with the
shape.

`angles` is a table of the numbers `start` and `end`, in degrees clockwise from
the right, each of which may be text with a `deg` suffix. A `pie` is the sector
from `start` clockwise to `end`, an `arc` the curve of that sector, a `block_arc`
the band so bounded, and a `circular_arrow` runs from `start` clockwise to its head at `end`. An angle that
is omitted keeps the default of the preset. `from` and `to` are aliases of `start` and
`end`, for a source that enables Lua, which reserves the word `end`; the canonical name
wins over its alias.

`thickness` is a nonnegative length, at most half the shorter side of the
shape: the width of the ring of a `donut`, of the band of a `frame`, or of the
arc of a `block_arc` or a `circular_arrow`.

`head` is a table that describes the head of a `circular_arrow`: `width`, the length of
the head across the arc, at most half the shorter side of the shape, and `angle`, the
number of degrees from the `end` of the arc to the point of the head, which may be text
with a `deg` suffix. A field that is omitted keeps the default of the preset, whose head
is a quarter of the shorter side wide. An arc is at most as thick as its head is wide.

`point` states how far the point of a `teardrop` reaches from the centre of the frame, as
a percentage of the way to the upper right corner. The value is from 0 to 200, and may be
text with a percent sign; the default is 100. Beyond that the point leaves the frame.

```mote
#shape(position = {x = inch(1), y = inch(1), width = inch(1), height = inch(1)},
       kind = "teardrop", point = 150, rotation = -45, fill = "#28734f")
```

```mote
#shape(position = {x = inch(1), y = inch(1), width = inch(2), height = inch(1)},
       kind = "rect_callout", tail = {x = inch(3.5), y = inch(2.5)})[Note]
#shape(position = {x = inch(4), y = inch(1), width = inch(1), height = inch(1)},
       kind = "pie", angles = {start = 270, end = 180}, fill = "#28734f")
#shape(position = {x = inch(6), y = inch(1), width = inch(1), height = inch(1)},
       kind = "donut", thickness = pt(8), fill = "#28734f")
```

### Outlines

An **outline** is the form of a shape that no kind gives. The string `outline`
states it in the path notation of SVG, as a sequence of commands, each a capital
letter followed by its coordinates. A **contour** begins with the command `M` and
ends with the command `Z`, or where the next contour begins.

| Command | Coordinates | Meaning |
| --- | --- | --- |
| `M` | x y | A contour begins at the point |
| `L` | x y | A line to the point |
| `H` | x | A horizontal line |
| `V` | y | A vertical line |
| `Q` | x y, x y | A quadratic Bézier curve: its control point and its end |
| `C` | x y, x y, x y | A cubic Bézier curve: its two control points and its end |
| `Z` | none | The contour is closed by a line to its start |

A coordinate is a share of the frame: `0 0` is its upper left corner and `1 1`
its lower right corner. A point may lie outside the frame. The outline therefore
takes the size of the frame, and the thickness of the border is unchanged by it.
Spaces or commas separate the coordinates. A command may be followed by the
coordinates of several segments; those after the first point of `M` are lines.

```mote
#shape(position = {x = inch(1), y = inch(1), width = inch(3), height = inch(1)},
       fill = "#003a70", outline = "M 0 0 L 1 0 L 0.85 1 L 0 1 Z")[A slanted panel]
#shape(position = {x = inch(1), y = inch(2.5), width = inch(1), height = inch(1)},
       fill = "#c2410c",
       outline = "M 0 0 H 1 V 1 H 0 Z M 0.25 0.25 H 0.75 V 0.75 H 0.25 Z")
#shape(position = {x = inch(3), y = inch(2.5), width = inch(2), height = inch(1)},
       border = {width = pt(3), color = "#003a70"},
       outline = "M 0 1 C 0.2 0 0.5 0 0.6 0.5 Q 0.8 1.2 1 0")
```

The fill covers a point that the contours enclose an odd number of times, so that
a contour within another leaves a hole, whichever way it runs. A contour that is
not closed is filled as if it were, and its border is an open line. The text has
the whole of the frame.

A shape takes a `kind` or an `outline`, and compilation fails if it states both. A
stated one replaces the other if a scoped default gives that. An outline fails to
compile if it holds another command, a small letter among them, if a command
lacks a coordinate, if a contour does not begin with `M`, or if it has no
segment.

### Appearance

`fill` is a color or a [gradient](#gradients). `border` uses the image-border fields `width`, `color`, `style`,
and `opacity`. Styles are `single`, `solid`, `dashed`, `dotted`, or `none`.
`rotation` accepts a number or string with an optional `deg` suffix, removed in
the model. `flip_horizontal` and `flip_vertical` use the boolean rules.
`opacity` is retained as text after removing an optional percent suffix.

`shadow` contains `color`, `blur`, `distance`, `opacity`, and `angle`. Blur and
distance are lengths; angle follows the rotation rule, and the editable formats
write the direction as the equivalent angle from 0 up to 360 degrees. Unknown nested properties
are retained as metadata without implied output behavior.

## Shape text

The optional `text` object supplies text defaults. It supports `font`, `size`,
`color`, `highlight`, `bold`, `italic`, `underline`, `small_caps`, `strike`, and
`double_strike`, using the existing span rules, and the
[effects of text](spans.md#capitals-spacing-opacity-and-shadow) `capitalization`,
`letter_spacing`, `opacity` and `shadow`, which are not those of the frame. A numeric nested font name becomes
a string. `alignment` accepts left, center, right, or justify;
`vertical_alignment` accepts top, center, or bottom (`middle` means center).
`margin` is a map of lengths, normally left, right, top, and bottom.

`fit` is `clip`, `shrink`, or `resize_shape`. The aliases `none`, `autofit`, and
`resize` normalize respectively to those values. A shape whose text falls
below its text area, because `fit` is `clip` or absent or because shrinking has
reached its least size, gives a warning that names the shape. `scale` and
`line_spacing_reduction` state [how much a text shrinks](presentations.md#box-appearance-and-text).
Word itself shrinks no text in a shape, so that DOCX states the sizes that the layout
finds. `text.paragraph`
uses the paragraph-style property family. Text and `text.list` also accept the
established `spacing`, `spacing_before`, `spacing_after`, `line_spacing`, and
`indent` fields.
In a document the text of a shape has the font, the size and the color that the same
text has outside it, from `Normal`, `Heading1` and the other styles or from the
defaults of the document, unless the shape states its own. On a page without a body
it has 18 points where nothing is stated.
The text of a shape is set at single line spacing, with no space before or after
a paragraph, unless these fields or a declared paragraph style state otherwise.

```mote
#shape(position = {width = inch(2), height = inch(1)},
       text = {size = pt(16), color = "#123456", alignment = "center",
               vertical_alignment = "middle", fit = "autofit",
               margin = {left = pt(4), right = pt(4)}})[Status]
```

Direct shape attributes also retain text defaults: font, size, color, highlight,
the boolean formatting fields, alignment, vertical alignment, and margin.
Nested `text` values take precedence when output resolves them. Direct highlight
and font metadata remain as authored; use the nested text fields for their
normalized forms. The usual `properties` override rules apply before normalization.

## Lines and connector ends

`line` takes named arguments and no body. Required `from` and `to` objects each
contain required `x` and `y` lengths. `name`, `border`, and `opacity` follow the
shape rules. `cap` accepts `flat`, `round`, or `square`.

```mote
#line(from = {x = inch(1), y = inch(1)},
      to = {x = inch(3), y = inch(2)},
      border = {width = pt(2), color = "#28734f"},
      arrow = "triangle", cap = "round")
```

An end may instead name a shape of the same page or group with `shape`, and a
`side` of it, `top`, `bottom`, `left` or `right`, or a `site` number. The end
then lies at a connection site of the shape: one of the points that the
DrawingML definition of its kind gives, at which a connector meets the
outline. The sites of a shape that states its outline are its corners, in the
order in which the outline states them, and after them the middles of its
straight edges. A `side` takes the site nearest the middle of that side of the frame
among those that face within an eighth of a turn of that way, or among all the
sites where none faces so; a `site` counts the sites from zero in the order of
the definition. The site turns and flips with the shape. Normalization replaces the
end with the `x` and `y` of the site and records the number of the site
beside `shape`, so that an editable connector stays attached to the shape. The
name must belong to one shape alone of the page, or of the outermost group of
a text; a name that no shape of the page or group of the line bears, an
end with both `shape` and `x` or `y`, and a site that does not exist are errors.

```mote
#document(body = false)

#shape(name = "receive", kind = "parallelogram",
       position = {x = inch(1), y = inch(2), width = inch(1.8), height = inch(0.8)})
#shape(name = "validate", kind = "chevron",
       position = {x = inch(4), y = inch(2), width = inch(1.8), height = inch(0.8)})
#line(from = {shape = "receive", side = "right"},
      to = {shape = "validate", side = "left"}, arrow = "triangle")
```

`route` states the course of a line: `straight`, the default, `elbow`, which turns at
right angles, or `curved`, which bends where an elbow would turn. A routed line leaves
a shape in the direction in which its connection site faces, or in the nearest of right,
down, left and up, and reaches the other shape likewise. It turns halfway between its
ends where both face each other, and otherwise leads a quarter of an inch past what it
goes round. An end at a point faces the other end where that lies ahead of the shape
there, and else takes the direction of the shape. A line between two points begins along
the longer of the two distances between them. A route considers its ends alone, so that
it may cross the shapes about them.

```mote
#document(body = false)

#shape(name = "draft", position = {x = inch(1), y = inch(1), width = inch(1.8), height = inch(0.8)})
#shape(name = "print", position = {x = inch(4), y = inch(3), width = inch(1.8), height = inch(0.8)})
#line(from = {shape = "draft", side = "right"},
      to = {shape = "print", side = "top"}, route = "elbow", arrow = "triangle")
```

Normalization records the degrees in which the site of a routed line faces as `facing`
beside its number.

`arrow` may be a string selecting the end marker, or an object containing
`start` and `end`. Marker kinds are `none`, `triangle`, `stealth`, `diamond`, and
`oval`; `arrow` is an alias for `triangle`. Object fields `from` and `to` are
aliases for `start` and `end`; an explicit canonical field wins over its alias.

Shared `size` and `length` fields apply to markers. `start_size`, `start_length`,
`end_size`, and `end_length` supply individual values. Their `from_` and `to_`
aliases normalize to `start_` and `end_`. Values `small`, `medium`, and `large`
normalize to `sm`, `med`, and `lg`; the short forms are also accepted.

A line belongs to a page, or to a [group](presentations.md#groups). Its ends may
name the shapes that stand beside it, which on a page must have a place of their
own. Lua provides `document.shape` and `document.line` with
the same argument and normalization rules. As with other Lua block constructors,
explicitly construct paragraphs when the shape body requires paragraph structure.

## Gradients

A fill of several colors is an object:

- `gradient`: a list of two colors or more. A color stands for itself, or is an object
  with `color` and `position`, a number from 0 to 100. Positions ascend. The first
  color without a position stands at 0, the last at 100, and the others at equal
  distances between their neighbors.
- `angle`: the direction in degrees, clockwise from the left to the right edge. It is
  90 if omitted, from the upper to the lower edge. The first color is that of the corner
  from which the direction comes, and the last that of the corner to which it goes.
- `kind`: `"linear"`, the default, or `"radial"`, from the middle to the corners.

A gradient turns with its object, and `opacity` applies to all its colors. It can fill
shapes and text boxes and lie behind a page as its `background`, but not fill text,
paragraphs or table cells.

```mote
#shape(position = { width = pt(200), height = pt(60) }, fill = { gradient = { "#1e3a8a", "#38bdf8" }, angle = 0 })

#shape(position = { width = pt(200), height = pt(60) }, fill = { gradient = { "#ffffff", { color = "#f97316", position = 30 }, "#7c2d12" }, kind = "radial" })
```

Word draws a gradient without its opacity, and DOCX output says so. A gradient of two
colors has the color between them as a third in DOCX and PPTX, since Office for Mac
mixes two alone more brightly than PDF viewers do.

---

Previous: [Document constructors in Lua](document-constructors.md) · Next: [Charts](charts.md) · Index of every page: [llms.txt](../llms.txt)
