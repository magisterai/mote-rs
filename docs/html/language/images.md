# Images

> Block media, dimensions, transforms, and asset resolution.

[Specification](index.md) · [Checklist](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/image.md)

An image is a block containing external raster media. `#image("diagram.png")`
produces an `image` element with `src = "diagram.png"` and no children. Unlike
inline text, an image starts its own flow block. An image written within a paragraph
therefore divides it: the words before the image, the image and the words after it are
three blocks. An image cannot stand within a line of text, as a picture that Word places
"in line with text" does. `src` is a required nonempty
string, positional or named; supplying both is invalid. The directive accepts
no content body. A positional source overrides `properties.src`.

`![Diagram](diagram.png "Overview")` produces an image with `src`, `alt =
"Diagram"`, and `title = "Overview"`. The alternative text is the evaluated
inline label flattened to text. File paths resolve relative to the source file;
custom asset resolvers can supply named bytes without filesystem access. The
filesystem resolver does not fetch network URLs, and the confined filesystem
resolver of the library refuses a path outside its root, as the
[JSON chapter](json-data.md) defines. PNG, JPEG and GIF are supported;
GIF uses its first frame for native rendering.

`width` and `height` accept nonnegative lengths. With neither, the natural size
is the pixel size at 96 DPI. With one positive dimension, the other follows the
source aspect ratio. With both, the image stretches into that frame. Use explicit
units: `#image("diagram.png", width = pt(144))` produces an image with a
144-point width. The asset is resolved during output, not language evaluation.

`alignment` is left, center, right, or justify. `spacing = { before = pt(4),
after = pt(8) }` sets block spacing; a side that is not stated has that of the
`Normal` style. `placement.width`/`height` are fallbacks for
omitted direct dimensions; direct alignment wins over `placement.align`, then
`placement.horizontal.alignment`. An image of a document without a stated size is
at most as wide as its column or its cell, in every output. A stated size holds
even where it exceeds the column, of which native output warns, and widens the column
of a table that is not fixed. An image that cannot be read leaves its `alt` text or
its source in brackets. Placement metadata does not create floating layout, which `wrap` states.

`position = { x = pt(300), y = pt(80) }` gives an image a place of its own, under the
rules for the [place](drawings.md) of a shape: the corner of its frame is measured from
the origin of the page, the image takes no room in the text, and it lies in front of the
text, or behind it if `wrap` is `"behind"`. The `wrap` of an image may also let the [text
run about it](drawings.md#text-about-an-object), with a place or without, and its `position` may have an
`anchor`, by which it moves with the text. A position holds `x` and `y` alone, of which
an omitted one is zero; `width` and `height` stand beside it. An image without `x` and
`y` is set in the text.

```mote
#image("logo.png", position = { x = pt(400), y = pt(40) }, width = pt(90))
```

`placement` also accepts lengths `x`, `y`, and `margin` fields; `type` (inline,
anchor, floating), `float` (none, top, bottom), `wrap` (inline, square, tight,
through, top_bottom, behind, in_front), `anchor` (page, margin, paragraph,
character), booleans `allow_overlap`, `behind_text`, `layout_in_cell`, `locked`,
and nonnegative integer `relative_height`. Its horizontal/vertical objects accept
`offset`, `alignment` (left, center, right, top, bottom, inside, outside), and
`relative_to`. Horizontal references are margin, page, column, character;
vertical references are margin, page, paragraph, line. Unsupported positioning
retains its metadata and reports that ordinary flow is used.

The **content** of a directive is the independent matter that the directive holds and does
not itself describe: the raster of an image, and in like manner any vector drawing or
moving picture that a directive may later hold. The **frame** is the rectangle that the
directive gives to its content, by `width` and `height` or by the box of a slide.
Unless `content` is stated, the content is as large as the frame, or as `fit` makes it in
the box of a slide, and has the same centre.

`content` is an object that places the content within the frame. The frame stays where
it is, and no part of the content is shown beyond it.

- `scale` is a positive percentage of the size that the content otherwise has. A content
  of more than 100 is cut off by the frame, and one of less leaves a gap, through which
  the page shows. `width` and `height` are positive percentages that take the place of
  `scale` in one direction, and so stretch the content.
- `x` and `y` are percentages of the width and the height of the frame. They move the
  centre of the content to the right and downwards from that of the frame.
- `rotation` is a number of degrees, or a string with optional `deg`, by which the content
  is turned clockwise about its own centre.

An omitted scale is 100, and any other omitted field is 0. Percentage strings may end in
`%`. `#image("photo.png", width = inch(3), height = inch(2), content = { scale = 120,
x = 5, rotation = 20 })` has a frame of three inches by two, in which the picture is a
fifth larger than the frame, stands 0.15 inch to the right, and is turned by 20 degrees.
The `border` lies about the frame, and the `rotation` of the image itself turns the frame
together with its content.

`outline` cuts the image to an area of its frame. The value is an
[outline](drawings.md) in the notation of a shape, whose coordinates are shares of the
width and the height of the frame, and the even-odd rule decides what lies within it.
`kind` cuts the image to a kind of shape instead, under the names that a shape has; the
kind `rectangle` leaves the frame. An image that states both is refused.
`corner_radius` is the radius of the corners of the kind `round_rect`, as for a
[shape](drawings.md): a nonnegative length, at most half the shorter side of the image.
On an image of another form it has no effect, and output reports a warning.

```mote
#image("photo.png", width = inch(4), height = inch(2.5),
  outline = "M 0 0 L 1 0 L 0.75 1 L 0 1 Z")
```

The right edge of the image slants. The content has the size and the place that it has
in the frame of an image without an outline, so that the outline hides a part of it and
does not deform it. An image that is flipped or turned takes its outline with it, and its
`border` follows the outline and lies wholly beyond it. An image with an outline or a
kind cannot turn its content by `content.rotation`, which is an error.

`crop` has left, top, right and bottom percentages. Cropping fills the original
frame; it does not change the frame's aspect ratio. What remains of a cropped image is
its content. `rotation` is a number or a
string with optional `deg`. `flip_horizontal` and `flip_vertical` are booleans.
The transform order is crop, flips, effects and opacity, the placing of the content, then
rotation. A picture is
turned clockwise about the centre of its frame after it has the size of that frame, so
that its corners remain square. In a document the turned picture takes the room of the
smallest upright rectangle about it, and `alignment` places that rectangle in the column.
No part of the picture is cut off.

`effects` accepts `brightness`, `contrast` and `transparency` percentages and
`grayscale`. Native effects clamp brightness/contrast to -100..100 and
transparency/crop to 0..100. Percentage strings may end in `%`.

`opacity` states how much of an image shows over whatever lies beneath it. The
value is a number from 0 to 1, or a percentage: a number above 1 or a string
ending in `%`. An image with `opacity = 0.4` and one with `opacity = "40%"` are
drawn alike, at two fifths of their own strength, in DOCX, PPTX, PDF and PNG. If
`effects.transparency` is also stated, the image keeps the product of its
opacity and the complement of that transparency.

`border` accepts a length `width`, hex `color`, `opacity` from 0 to 1 or a
percentage (a number above 1 or a string ending in `%`), and `style`: single, solid, dashed, dotted, or none.
The border lies wholly beyond the edges of the image, which keeps its size, and in a
document it takes room in the text. Its dashes begin at the upper left corner of the
image and run clockwise; they are flipped and turned with it.

`name`, `alt`, `description`, `title`, `style`, and `link` are strings. The Word
object name prefers name, then title, then its generated media filename. Its
description prefers description, alt, title, then src. `link` makes the image
clickable in DOCX/PDF; PNG has no interactive destination. `style` is retained
metadata for images. `properties` follows the established override rules.

Missing or unsupported assets produce a warning and visible placeholder text.
In quote or list text, native output uses the alternative text in square brackets
and reports that fallback; DOCX retains the editable image. Image allocation limits and output-format
mechanics are documented alongside implementation tests.

A zero dimension remains authored metadata in DOCX; native sizing treats it as
unspecified. Prefer positive dimensions when sizing an image.

---

Previous: [Links](links.md) · Next: [Tables](tables.md) · Index of every page: [llms.txt](../llms.txt)
