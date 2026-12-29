# Line and connector

[Directive index](README.md) · [Drawing property inventory](attributes/shapes-and-lines.md)

The [language model](../specification/drawings.md) is covered by
[normalization and capture tests](../../tests/drawings.rs). Editable PPTX and native PDF/PNG have
[captured coverage](../../tests/fixtures/presentation-shapes/README.md).
All DrawingML line properties, marker ends,
transform records, connection metadata and value domains remain in the shared
inventory, including properties without an authoring mapping.

- [x] Named arguments only; no content body or positional arguments.
- [x] `name`: string or number, normalized to a string.
- [x] Required `from` and `to` point objects, each with required `x` and `y` lengths,
  or a `shape` that names a shape of the same slide or group with a `side` (top,
  bottom, left or right) or a `site` number; see [connection sites](#connection-sites).
- [x] `route`: straight, elbow or curved. DOCX and PPTX write the connector presets
  `bentConnector2` to `bentConnector5` and `curvedConnector2` to `curvedConnector5` with
  their adjustments, from whose definitions native output draws the line. The course
  between all pairs of directions, and the slant of an arrowhead on a curve, agree with
  the exports of Word and PowerPoint ([tests](../../tests/line_routes.rs)).
- [ ] The places at which a routed line turns have no argument, and a route does not go
  round the shapes in its way.
- [x] `border`: width, color, style (single/solid/dashed/dotted/none), opacity. A dashed
  line is four widths on and three off, as the [border of a shape](shape.md) is.
- [x] `cap`: flat, round or square.
- [x] `opacity`: numeric or percentage text, normalized to text.
- [x] `arrow` string selects the end marker; none, triangle/arrow, stealth,
  diamond and oval kinds.
- [x] `arrow` object start/end markers; from/to aliases normalize to start/end.
- [x] Shared size/length and start_size/start_length/end_size/end_length;
  from_size/from_length/to_size/to_length aliases normalize to start/end fields.
- [x] Marker sizes small/sm, medium/med and large/lg normalize to sm/med/lg.
- [x] Shared `properties` overrides and retained unknown nested metadata.
- [x] `animate`: effects on the clock of a slide; see [animation](slide.md#animation).
- [x] Lua `document.line` uses the same validation and typed attributes.

- [x] `wrap`: in_front or behind the text of the page.

A line that stands by itself is fixed on its page, and one in a [group](group.md)
moves with it. DOCX writes either as a connector shape. Shape borders are a separate
supported drawing property and must not be confused with line directives.

Positioned-slide output covers the existing drawing vocabulary: geometry,
transforms, fills, stroke patterns and opacity, names and text defaults. Shapes
also require preset text bounds, fitting and shadows; connectors require endpoint
geometry, caps and start/end marker kinds and sizes. Editable and native slide
coverage is captured. Native diamond markers use four vertices; marker width and
length resolve independently, including per-end overrides. A small, medium or
large marker is two, three or five times as long and as wide as its line, which
counts as at least two points wide. The line ends half that width within a
triangle marker and at the notch of a stealth marker, so that the narrowing head
does not lie over the full width of the line
([test](../../tests/output_edges.rs)); a translucent line ends at the base of the
triangle, where it does not show through. An oval or a diamond marker is centred
on the end and covers it. The
[powerpoint-arrowheads](../../tests/office/probes/powerpoint-arrowheads.mote) probe
holds these measures, which Word shares. The native PNG painter draws the cap and
the opacity that the stroke states, as the PDF painter does
([test](../../tests/presentation_rendering.rs)).

## Connection sites

An end that names a shape lies at a connection site of that shape: a point
that the `cxnLst` of its preset definition gives, which lies on the outline
that native output draws, turned and flipped with the shape. A `side` takes the
site nearest the middle of that side of the frame among those that face within
an eighth of a turn of that way, or among all the sites where none faces so; a
`site` numbers the sites in the order of the definition. Every site of every
kind lies on the drawn outline but the third of a block_arc, which the standard
sets at the centre of the frame. The line names a shape of its
own slide or group, and the name belongs to one shape alone of the slide, or of
the outermost group of a document; else, or where the site does not exist,
evaluation fails. PPTX writes `a:stCxn` and `a:endCxn`, so that PowerPoint keeps
the connector on the shape when the shape is moved. DOCX and native output draw
the line between the sites. The sites lie on the frame that `position` states,
which a shape whose text resizes it outgrows
([tests](../../tests/connection_sites.rs)).
