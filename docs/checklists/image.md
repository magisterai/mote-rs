# Image

[Directive index](README.md) · [Standard properties](attributes/images.md)

[Language definition](../specification/images.md) · [Tests](../../tests/images.rs) ·
[Captured outputs](../../tests/fixtures/images/README.md)

## Content and attributes

- [x] Required nonempty string `src`, positional or named; no body.
- [x] `name`, `alt`, `description`, `title`, `style`, `link`: strings; fallback metadata precedence is specified separately.
- [x] `width`, `height`: normalized lengths; natural 96-DPI dimensions and aspect-ratio inference.
- [x] `alignment`: left, center, right, justify; `spacing.before` and `spacing.after`.
- [x] `placement`: width/height, align; horizontal alignment and relative-to column fallback.
- [x] `position.anchor`: page, or paragraph, by which the object moves with the block after it. DOCX measures
  such a place from the column and from the paragraph that holds the anchor.
- [x] `wrap`: in_front, behind, square, tight or top_and_bottom. The text of a document runs about
  the room of a picture with its border, or along the shape to which it is cut.
- [x] Retained placement fields: x/y, margin, type, float, wrap, anchor, allow_overlap, behind_text, layout_in_cell, locked, relative_height; axis offset, relative_to, alignment.
- [x] `crop`: left/top/right/bottom percentage values.
- [x] `content`: `scale`, `width`, `height`, `x` and `y` percentages and
  `rotation` degrees, which place the raster within the frame. DOCX and PPTX hold
  a turned content as a turned picture whose custom outline traces the frame.
- [x] `outline`: the path notation of a [shape](shape.md); `kind`: the kinds of a
  shape. Either cuts the picture to an area of its frame, and an image that states both,
  or that turns its content as well, is refused. Office fits the source to the box about
  the outline, for which DOCX and PPTX state the part of the source that lies in that
  box; the picture and its border then lie in Word's and PowerPoint's exports where
  native output has them ([tests](../../tests/cut_pictures.rs)).
- [x] `corner_radius`: nonnegative length; the corners of a picture of the kind
  `round_rect`, at most half its shorter side; a warning on another form
  ([tests](../../tests/cut_pictures.rs)).
- [ ] The other adjusting arguments of a shape on a picture. The areas of a kind that has
  several, such as a cube, are not compared with Office.
- [x] `rotation`: degrees, about the centre of the frame; in a document the turned
  picture takes the room of the upright rectangle about it; `flip_horizontal`, `flip_vertical`: booleans.
- [x] `border`: width, color, opacity, style (single, solid, dashed, dotted, none).
  It lies wholly beyond the edges of the picture, as Word and PowerPoint draw it,
  and takes room in a document, for which DOCX states an effect extent; the
  [picture-borders](../../tests/office/probes/picture-borders.mote) and
  [powerpoint-picture-borders](../../tests/office/probes/powerpoint-picture-borders.mote)
  probes hold its place and its dashes.
- [x] `effects`: brightness, contrast, transparency percentages; grayscale boolean.
- [x] `opacity`: fraction, percentage number or percentage string; multiplies
  the image's alpha in DOCX, PPTX and native PDF/PNG, together with
  `effects.transparency`.
- [x] `properties`: flattened overrides and retained extra metadata.
- [x] Markdown image syntax; source-relative and custom resolver assets.
- [x] PNG, JPEG and first-frame GIF assets; explicit missing/unsupported asset diagnostics.

## Limits

The linked inventory contains every reachable picture/placement property and
value domain. The anchors of `placement`, additional blip effects,
geometry presets and three-dimensional transforms are not enabled merely by
retaining their metadata. DrawingML cannot state both a crop and a gap: where
`content` leaves a gap beside a cropped edge, DOCX and PPTX show the cropped part
of the picture there, while native output leaves the gap. Images inside
flattened quote/list text use a visible native placeholder.

A single image inside a positioned `box` supports contain/cover/stretch, crop,
flips, effects, whole-picture rotation and links. The box owns its frame and an
image border overrides the box border. See the [box support notes](box.md) and
[picture captures](../../tests/fixtures/presentation-images/README.md) for fitting
and missing-asset differences between output formats. Cropped slide contain/cover
uses the same source aspect ratio and resolved frame in PPTX and native output.
