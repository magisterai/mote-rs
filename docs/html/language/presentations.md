# Presentations and positioned boxes

> Positioned boxes, groups, text properties and the animation of objects.

A presentation is a sequence of [pages without a body](https://github.com/magisterai/mote-rs/blob/master/docs/specification/pages.md), each of which is a
slide. This chapter defines what stands on such a page beside the text, images,
tables, charts and shapes of any document: the `box`, the `group`, and the animation
of objects.

## Positioned boxes

`box` ordinarily requires a block body and a `position` table. The assignment of a
[layout slot](presentation-layouts.md) has exceptions. `width` and `height` are
required; omitted `x` and `y` become zero inches. All four values are lengths, and
`x` and `y` may be negative. The origin is the slide's upper-left corner, horizontal
coordinates increase rightward and vertical coordinates increase downward. The page
cuts off what lies beyond its edges.
Unknown position fields remain metadata.

A box contains text flow, images, tables and charts, in any order. Empty boxes
are allowed and warn. Text may include the paragraphs, headings, spans, links,
lists and block quotes defined earlier.

A **piece** of a box is a run of consecutive text flow, or a single image, table
or chart. A box of one piece is a single object. A box of several pieces is a
stack: the pieces follow one another down the frame of the box in their order,
each at the full width of the frame. A text piece takes the height of its lines.
An image takes the height its proportion gives at the width of the frame, and
no more than an equal share of the height the text leaves. The tables and charts
divide equally the height that remains. The `fill`, `border` and `shadow` of
the box apply to the frame, the text arguments to every text piece, and `fit`
to every image, where the default is `contain`. A stack ignores `text.fit`.

```mote
#document(body=false,page={size="16:9"},background="#ffffff")
#section(title="Opening")[
  #box(position={x=inch(1), y=inch(1), width=inch(8), height=inch(1)})[
    #heading(level=1)[Quarterly review]
  ]
  #box(position={x=inch(1), y=inch(2.3), width=inch(8), height=inch(2)})[
    Revenue increased by #span(bold=true, color="#2563eb")[12%].
  ]
]
```

## Box appearance and text

Box appearance reuses the [shape formatting](drawings.md) definitions: `fill`,
`border`, `opacity`, `shadow`, alignment, vertical alignment, margins, direct run
formatting, and nested `text` properties. `name` accepts text or a number; `style`
is a retained text style hint. Box `fit` accepts contain, cover or stretch for an
image child, and is contain where omitted: the whole image is shown in its
proportion, centred in the box. A `width` or `height` of the image itself has
no effect in a box. Rotation and flip metadata are not box geometry controls.

An empty paragraph and an empty line after a line break are as high as the text that
they would hold. `#paragraph[#span(size = pt(20))[]]` is an empty line for text of 20
points.

`text.fit` normalizes none to clip, autofit to shrink, and resize to resize_shape.
A box whose text falls below its frame, because `text.fit` is clip or absent or
because shrinking has reached its least size, gives a warning that names the
box. Text that fits gives none.
A text that shrinks to its frame is drawn at whole points, and what is stated in points
between its lines and paragraphs, and its indents, stay as they are. `text.scale` states
the size in place of the one at which the text would fit, as a percentage from 1 to 100,
and `text.line_spacing_reduction` the percentage from 0 to 100 that is taken from line
spacings that are multiples: with 20, a multiple of 1 becomes 0.8. PowerPoint stores both
numbers in a deck, and keeps them until the text is edited. They need `fit = "shrink"`.
Nested text supports margins, alignment, vertical alignment, font and run
formatting, paragraph properties, and list spacing/indentation. Model support
records these properties; each output must separately implement their effects.

The run formatting of a box, its font, size, color and emphasis, is direct
formatting of each plain paragraph within: it overrides the `Normal` style,
which governs what the box leaves unstated. A named paragraph style and the
formatting of a heading are not overridden. A table in a box takes the same
run formatting, beneath the text formatting of its table style and of its
cells. A row that repeats as a header has nothing to repeat upon a slide and
is an ordinary row there. The height of a row upon a slide is a minimum: a row
is never lower than the text of its cells. The rows that state no height share
the box equally, save that a row whose text needs more than an equal share
takes what it needs and the others divide the remainder equally. A warning
names the box where the rows cannot fit and the table passes the lower edge of
its frame.
A table on a slide that states no borders, neither itself nor its style or a cell, has the
look that PowerPoint gives a new table: its cells have a tint of the first accent, and the
first and last rows and columns that its style names have the accent, with bold white
letters. The other cells have dark letters. A color that the style `Normal` states is meant for
the ground of the slide, and does not apply upon these fills. What the box, the table, its style
or a cell states takes the place of that look. With
`borders = { all = { style = "none" } }` a table has no look but its own.

```mote
#section(body=false)[
  #box(position={width=inch(6), height=inch(2)}, fill="#f8fafc",
       margin={left=pt(12), right=pt(12)}, vertical_alignment="middle",
       text={size=pt(24), fit="shrink", alignment="center"})[
    A positioned message.
  ]
]
```

The Lua constructor `document.box` returns a typed block element under the same
validation.

```mote
#document(body=false, page={size="16:9"})
#let(placed=document.box({position={width=inch(6),height=inch(2)}},"From Lua"))
#placed
```

A positioned box may accompany loose text on the same page.

```mote
#section(body=false)[
  Loose text.
  #box(position={width=inch(4),height=inch(1)})[Positioned text.]
]
```

## Groups

A group gathers positioned objects of a slide into one object. `group` takes
named arguments and a required body, and produces a block `group` element. The
body holds boxes, shapes, lines and groups only; any other content is invalid,
as is a box assigned to a layout slot. Optional `name` accepts a string or
number and becomes text. A group is itself a positioned object, so that a slide
may hold groups beside boxes, shapes and lines, and a group may hold groups.

Text, a heading, a list and every other block belong in a box or a shape of
the group, where they are written exactly as in a box or a shape outside it. A
group has no frame of its own in which loose content could be placed.

The objects of a group are measured from the **corner** of the group. A group
without arguments has its corner at the origin of its container, so that each
object within keeps the place its own `position`, or its `from` and `to`, gives
it. `position` is a table whose members are all optional. `x` and `y` are
lengths of either sign that state the corner; one stated alone takes zero for
the other. `width` and `height` are nonnegative lengths that state the frame of
the group; where they are omitted, the frame reaches from the corner to the
furthest right and lowest edge of the objects. The frame neither moves, scales
nor cuts off an object.

On a slide the corner displaces every object of the group, and the frame has no
effect. In a document a group follows the rule of a
[shape](drawings.md#shapes): a group whose position states a place is fixed on
its page, and a group whose position states none is set in the text, where it
takes the room of the smallest upright rectangle about its frame and its
objects, as they are turned. `alignment` is `left`, `center` or `right`, and places
the room of a group set in the text within its column; the default is `left`. `rotation` is a number of
degrees, or text with an optional `deg` suffix, by which the group is turned
clockwise about the centre of the smallest rectangle that holds its objects.
A group may thus be written once and placed many times. The Lua constructor is
`document.group`.

```mote
#section(body=false)[
  #group(name="Card")[
    #shape(position={x=inch(1), y=inch(1), width=inch(4), height=inch(2)},
           kind="round_rect", fill="#dcfce7")
    #box(position={x=inch(1.2), y=inch(1.2), width=inch(3.6), height=inch(1)})[
      A caption on the card.
    ]
  ]
]
```

## Animation

The objects of a slide are animated on one clock. A time is a number of seconds
from the moment at which the slide is first shown.

`animate` is an argument of a box, a shape, a line and a group. Its value is
one effect or a list of effects, and an effect is a table. `effect` is required
and names the effect. `start` is the time at which the effect begins, and is
zero where omitted. `duration` is the time the effect takes, and is half a
second where omitted. Both are numbers of seconds, not negative. `easing` is
`linear`, `ease_in`, `ease_out` or `ease_in_out`, and is `linear` where
omitted: an effect that eases in gathers speed uniformly through the first
half of its duration, and an effect that eases out loses speed uniformly
through the second half.

| Effect | Arguments | Meaning |
| --- | --- | --- |
| `fade_in` | | The object comes into view by degrees. |
| `fade_out` | | The object passes out of view by degrees. |
| `wipe_in` | `from` | The object comes into view progressively, beginning at the edge `from`. |
| `wipe_out` | `from` | The object passes out of view progressively, beginning at the edge `from`. |
| `appear` | no `duration` | The object comes into view at `start`. |
| `disappear` | no `duration` | The object passes out of view at `start`. |
| `move` | `by` required | The object is displaced by the lengths `x` and `y` of `by`, of either sign. |
| `scale` | `to` required | The object is enlarged about its centre by the positive factor `to`. |
| `rotate` | `by` required | The object is turned clockwise about its centre by `by` degrees. |

The extent of an object is the smallest upright rectangle about its frame, and
that of a group the smallest about the extents of its members. `from` names an
edge of the extent, is `left`, `right`, `top` or `bottom`, and is `left` where
omitted. A `wipe_in` that is a fraction complete shows the part of the object
within that fraction of the extent, measured from the edge `from`; a `wipe_out`
that is a fraction complete hides that part and shows the rest.

An object whose first effect upon its visibility is `fade_in`, `wipe_in` or
`appear` is out of view until that effect begins. The effects of one object accumulate: a
second `move` begins where the first ended. An effect on a group acts upon the
group as one object. An argument that an effect does not take, or a member of a displacement other
than `x` and `y`, is retained without effect, and output reports it in a warning.

The binding `time` holds the time at which the source is rendered. Its value is
that of the `--time` option of the command line where one is given, otherwise
zero. A value may therefore be computed
from `time`, in Mote or in Lua, where no effect expresses the change required:
a number that counts upward is an example. The option `--frames` renders the
source at successive times, and ends at the latest end of an effect or of a
page `duration` unless `--to` is given.

A slide rendered without `--time` is the slide as
authored: every effect is disregarded, and every object is in view at its
place. At a time, each object is drawn as its effects leave it at that time.

```mote
#document(body=false,page={size="16:9"})
#section(duration=3)[
  #shape(position={x=inch(1), y=inch(1), width=inch(2), height=inch(1)},
         fill="#2563eb",
         animate={
           {effect="fade_in", duration=1},
           {effect="move", by={x=inch(4)}, start=1, duration=2, easing="ease_in_out"},
         })[Seconds: #time]
]
```

Current output support and review status are recorded in the
[page without a body](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/slide.md), [box](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/box.md) and [group](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/group.md) checklists. They are separate from the language model.

---

Previous: [Charts](charts.md) · Next: [Named presentation layouts](presentation-layouts.md) · Index of every page: [llms.txt](../llms.txt)
