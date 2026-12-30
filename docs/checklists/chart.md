# Chart

[Directive index](README.md) · [Chart properties](attributes/charts.md) ·
[Chart extensions](attributes/chart-extensions.md)

The [chart language](../specification/charts.md) and
[model capture tests](../../tests/charts.rs) cover argument normalization and complete editable packages. The complete
retained chart schemas include unsupported kinds and options; their presence does
not introduce Mote attributes. Chart text and appearance also inherit the
[DrawingML text](attributes/drawing-text.md), [shape and image](attributes/images.md)
and [value-domain](attributes/values.md) inventories.

- [x] Named arguments only; required `data` property table; no body or positional
  arguments. Shared `properties` overrides and retained unknown metadata.
- [x] `kind`: column, bar, line, stacked_line, percent_stacked_line, pie, doughnut, stacked_column, stacked_bar,
  percent_stacked_column, percent_stacked_bar, area, stacked_area,
  percent_stacked_area, radar, filled_radar, scatter, bubble, stock, pie_of_pie,
  bar_of_pie, waterfall, funnel, histogram, pareto, box_whisker, treemap, sunburst. Omitted kind stays absent in the model and resolves to column.
- [x] `title`: string or number normalized to text, or an object with `text`,
  `size`, `bold`, `italic`, `color` and `font`; an untitled chart deletes the
  automatic title and reserves no native title space.
- [x] `width`, `height`: non-negative length normalization.
- [x] Width and height output defaults and coordinate interpretation.
- [x] `data.categories`, with `labels` as an alternate key: ordered category
  values converted to text. Generated numeric category labels when absent.
- [x] `data.series`: ordered property tables with `name` and `values`;
  default series names, numeric conversions and differing series lengths.
- [x] Single-series shorthand `data.values` and `data.name`.
- [x] A warning from every output for a stated data member that is not the array
  the chart reads, and for a value that is not numeric; the chart is still
  drawn. See [tests](../../tests/lua_data.rs).
- [x] `legend`: boolean, position string or property table.
  `legend.enabled` and `legend.position`: right→r, left→l, top→t, bottom→b.
  The short legend positions are output model values, not accepted inputs.
- [x] Kind- and series-count-dependent legend output defaults.
- [x] `axis.category.title`/`name` and `axis.value.title`/`name`. A title is a
  string or a table with the `text`, `size`, `bold`, `italic`, `color` and `font`
  of the chart title, honoured by editable and native output; see the
  [package test](../../tests/charts.rs) and the
  [native test](../../tests/chart_axis_labels.rs).
- [x] `axis.category.visible` and `axis.value.visible`: booleans, written as the `delete`
  of the axis. The plot takes the room of a hidden axis as in the exports of Word and
  PowerPoint ([tests](../../tests/chart_kinds.rs)).
- [x] Default text sizes of chart style 201, which Office gives a new chart: a
  chart title of 14 pt, an axis title of 10 pt and labels of 9 pt. Editable
  output states each size, since Word and PowerPoint draw a title run of no
  stated size at 18 pt. Native output fits its frames and reserves to Word and
  PowerPoint exports at these sizes, and keeps those measured for 18 pt titles
  and 10 pt labels at those sizes; the placement of pie data labels is not
  fitted. The style's grey for titles, legend entries
  and data labels is not applied; they keep the text color.
- [x] `axis.value.minimum` and `axis.value.maximum`: finite numbers, either alone
  or both with the minimum less than the maximum, written as the `min` and `max`
  of the value axis [scaling](attributes/charts.md#c-ct_scaling). Native output
  uses the stated bounds, chooses the step by the automatic rule for the range in
  force, and confines bars, lines and areas to the plot. An unstated bound keeps
  its automatic value, moved outward to a whole number of steps. The
  percentage-stacked, pie and doughnut kinds ignore a stated range with a
  warning; a DOCX package omits the range from these kinds without one. See the
  [specification](../specification/charts.md#dimensions-and-appearance), the
  [package test](../../tests/charts.rs) and the
  [native test](../../tests/chart_axis_labels.rs). The placement of the automatic
  bound and of the labels of clipped bars is not compared with Office. The
  logarithmic base, the orientation and the minor unit have no argument.
- [x] `axis.value.step`: a positive finite number, written as the `majorUnit` of
  the value axis and used by native output as the distance between labelled
  ticks and major gridlines, which start at the minimum in force. A step that
  divides the range into more than 100 intervals is rejected: at evaluation when
  both bounds are stated, and otherwise by native output, where the range
  follows from the data. Editable output with an unstated bound writes such a
  step unchecked. The inapplicable kinds are those of the stated range. See the
  [package test](../../tests/charts.rs) and the
  [native test](../../tests/chart_axis_labels.rs).
- [x] Native output warns once for each chart whose category labels, value axis
  labels, legend entries or data labels are reduced below the label size to fit
  their places; see the [native test](../../tests/chart_axis_labels.rs). The
  titles are not reported.
- [x] `colors`: arrays and property tables normalize every color member.
- [x] `series1`, `series2`, ... lookup; default palette and missing-color behavior.
- [x] `background`: normalized chart-area color.
- [x] `border`: boolean, color, or property table with enabled, color and width.
- [x] `plot_area`: boolean or property table; background/fill/color normalization
  and nested border properties.
- [x] `gridlines`: boolean or property table with major, minor, color and width.
  An unstyled gridline defaults to `#D9D9D9` at 0.75 pt in editable and native
  output.
- [x] Office default axis styling: a `#D9D9D9` 0.75 pt category axis line, no
  value axis line, no tick marks, and axis labels in the text color tinted by
  `lumMod` 65% and `lumOff` 35%; see the
  [specification](../specification/charts.md#dimensions-and-appearance), the
  [package test](../../tests/charts.rs) and the
  [native test](../../tests/chart_axis_labels.rs). An attribute for axis lines or
  tick marks is not defined. Labels are 9 pt, the Office default, unless
  `text.size` states another size.
- [x] `data_labels`: boolean or property table with enabled, value, category,
  series, percent/percentage and position. Position aliases: center/ctr,
  inside_base/inBase, inside_end/inEnd, outside_end/outEnd, best_fit/bestFit,
  left/l, right/r, top/t and bottom/b.
- [x] `text`: a property table whose only member is `size`, a positive length
  that defaults to 9 pt. The size governs the axis tick labels, the category
  labels, the legend entries and the data labels, and leaves the chart title and
  the axis titles at their own sizes. Editable output writes the size as
  `a:defRPr@sz` in the `c:txPr` of each axis, of the legend and of the data
  labels, and writes none of them at the default size; native output measures
  and paints the same text at the size and scales the label frames and the space
  reserved for them in proportion. Any other member is an evaluation error. The
  other DrawingML run properties of `c:txPr`, such as typeface, weight and
  colour, have no chart argument. See the
  [specification](../specification/charts.md#dimensions-and-appearance), the
  [evaluation and package tests](../../tests/charts.rs) and the
  [native tests](../../tests/chart_axis_labels.rs).
- [x] `gap_width`, `overlap`: signed integer normalization.
- [x] Gap and overlap output range handling: the editable chart confines the
  gap to 0 through 500 and the overlap to -100 through 100, as
  [the chart tests](../../tests/charts.rs) require.
- [x] `style`: retained name; retained metadata alone has no formatting effect.
- [x] Lua `document.chart` uses the shared constructor and typed JSON values.

Data and axis tables, apart from `visible` and the normalized range of the value axis, remain
unchanged in the evaluated model and resolve through
one shared chart model during output. DOCX contains editable chart XML, cached
values and an embedded workbook, with complete package capture tests across the
column, bar, line, area, pie and doughnut kinds and the stacked forms of the first two and
of areas. Doughnut label positions are omitted from editable XML so Office
can choose their placement. Editable pie/doughnut charts use the first series; the
workbook retains every series. Workbook columns retain every supplied value and category; absent entries do not
create numeric cells. Caches and workbook column ranges retain the same lengths.
Shared-string counts include repeated cell references. Native document PDF/PNG supports column and bar kinds, including stacked and
percentage variants, titles, axis titles, legends, fills, borders, gridlines and
data labels. Width fits the current column while preserving aspect ratio; zero
dimensions omit the chart. Native gap is clamped at zero, horizontal bars ignore
overlap, and pie/doughnut charts use positive values for sector angles, radial labels and
category legends. Radial labels retain their preferred position when it fits;
otherwise they occupy separated side columns with leaders outside the circle.
Labels paint after the doughnut center. Numeric axis labels follow tick precision.
A vertical value axis pads each nonzero end of the data by a twentieth of its
range and takes the finest step of one, two or five times a power of ten that
the plot height admits, and labels every major tick, as Word does; a horizontal
value axis omits colliding text while retaining every gridline.
If the values, or the running totals of a stacked kind, have one sign, differ,
and span no more than a sixth of the magnitude of the one farthest from zero,
the axis of either direction excludes zero: the end nearer zero lies half the
span beyond the data and the other end a twentieth of it, each moved outward to
a whole number of steps, and the bars and areas stand on that end. The
[chart-axis-floor probe](../../tests/office/probes/chart-axis-floor.mote) holds
the rule to Word for column, bar, line, area and stacked kinds, and the
[native test](../../tests/chart_axis_labels.rs) holds its ticks. A horizontal
axis that starts at zero keeps an older rule, and its range differs from
Word's for four charts of the probe. Editable output states no bound, so that
Word and PowerPoint apply their own rule.
Pie label-position overrides use automatic placement with a
warning; doughnut centers use the plot, chart or default white background. Native line and area kinds share axes,
scales and legends; line charts include circular markers and automatic labels.
Labels prefer above their points, then below or beside them to avoid nearby
labels, series marks and plot edges. Crowded charts can still have collisions
when none of those positions is clear. Authored label positions remain advisory
in native line charts. See the [label placement tests](../../tests/chart_rendering.rs).
Area charts omit data labels with a warning. A single-category line chart retains its marker and labels without a line segment.
A single-category area chart retains its axes and legend without a filled area. Gap and overlap have no native line/area effect. Native
table cells and flattened running stories omit chart geometry with a warning.
A chart cell uses `[chart]`, or `[chart: title]` when a title is present, with
ordinary paragraph spacing. Flattened running stories omit the chart.
[Fallback captures](../../tests/fixtures/output-fallbacks/README.md) verify both.
[Bar captures](../../tests/fixtures/chart-native-bars/README.md) and
[line/area captures](../../tests/fixtures/chart-native-curves/README.md), and
[pie/doughnut captures](../../tests/fixtures/chart-native-pie/README.md) separately
record geometry, pixel comparisons and retained layout limitations.
Positioned presentation placement, shared theme defaults, editable workbooks
and native painting have [captured coverage](../../tests/fixtures/presentation-charts/README.md).
The levels of stacked lines, the range and the steps of their shares and the order of a
side legend agree with the exports of Word and PowerPoint
([tests](../../tests/chart_kinds.rs)); data labels stand above the points in native
output and to the right of them in Office. Native percentage stacks normalize by the sum of absolute category values and
retain each sign. All-zero categories paint no area. Chart labels fit their
allocated frames; bar labels paint above all series marks. Top/bottom legends
wrap into rows and side legends reserve measured label heights. A left legend
has separate space beside the value-axis title. These behaviors have
[combined captures](../../tests/fixtures/rendering-audit/README.md).

A radar chart is written with the style `marker`. Its radius, its scale, whose ends are
not padded, its labels and the lines into which they break lie within a point of the
exports of PowerPoint for charts of 150 to 250 points height and labels of 9 to 14
points ([tests](../../tests/chart_kinds.rs)). Its data labels stand a fifth of the
radius beyond their points, as in Office. A value below a stated minimum is drawn at the centre, which is not
compared with Office.

- [x] `data.series` entries `kind`, and `axis`: secondary, in column, line and area
  charts and their stacked forms; a warning elsewhere. Editable output writes one chart
  for each kind and axis. A hidden first axis beside a second one is written with no
  labels instead of `delete`, since Office measures all series by the axis that remains.
  The plot, both scales and the legend lie within a point of the exports of PowerPoint and
  Word for labels of 9 points, except that the step of the second axis may differ where
  its height lies near a limit ([tests](../../tests/chart_kinds.rs)).
- [x] `axis.secondary`: `title`, `minimum`, `maximum`, `step` and `visible` of the second
  axis; a warning where no second axis stands. The plot, the title and the labels lie within
  a point of the exports of PowerPoint and Word for labels of 9 points, and a hidden axis is
  written with no labels instead of `delete`. Beside a stated minimum above zero Office
  chooses a lower automatic maximum than native output
  ([tests](../../tests/chart_kinds.rs)).
- [x] `data.series` entry `x`: the places of the points of a scatter chart, written as
  `xVal` and in a column of the workbook before the values.
- [x] `axis.category` entries `minimum`, `maximum` and `step` of a scatter chart, and
  `data.series` entry `kind`: line, which joins the points of a series; both agree with the
  exports of PowerPoint and Word ([tests](../../tests/chart_kinds.rs)).
- [x] `smooth` and `markers`: booleans of a chart or of a series; the curves of lines, and
  their marks. `data.series` entry `kind`: column and area as well as line. `data.series`
  entry `sizes` of a bubble chart. `split`: positive integer; the parts beside a divided pie,
  written as `splitType` pos ([tests](../../tests/chart_forms.rs)).

The bubbles, the bars and lines of a stock chart, the two plots of a divided pie, the areas
of a filled radar chart and the curves lie within a point of the exports of PowerPoint for
labels of 9 points. The prices of a stock chart, whose colours have no argument, are white
and dark. The labels of a second pie are not compared with Office.

The points of a scatter chart are joined where a series asks for it. The ranges and steps
of both its axes, its plot, its legend and its data labels lie within a point and a half of
the exports of PowerPoint for labels of 9 points ([tests](../../tests/chart_kinds.rs)).

Unsupported standard families remain in the linked inventories: 3D charts, other
combinations of charts, surface charts, chart drawings, arbitrary formulas
and external data, trendlines, error bars, date axes, per-point overrides,
manual layouts, legend-entry overrides, rich label formatting, map charts
and Microsoft chart styling extensions. No new authoring names are
assigned to those properties here.

Positioned slide chart output requires box geometry, editable chart parts and
embedded workbooks, all chart kinds, and the authored title,
axes, legends, labels, fills, borders, gridlines, palette, gap and overlap fields.
Deck palette and text defaults must also reach native chart layout. Presentation
captures cover these fields separately from the existing document captures.

## Kinds of Office 2016

- [x] `waterfall` with `totals`: array of category names, `funnel`, `histogram` with `bins`:
  positive integer or `bin_width`: positive number, `pareto`, `box_whisker`, `treemap` and
  `sunburst`; `data.categories` entries of the last two may be arrays of names from the
  outermost branch inward.

DOCX and PPTX write these kinds as extended chart parts, each with a workbook, a style part
and a color part, within alternate content whose fallback is a text box. PowerPoint for Mac
refuses the package without the style and color parts. The published schema of the extended
chart parts was compared by hand; Office departs from it in the prefix of `autoUpdate` and
in the `val` attributes of `axisId`, `binCount` and `binSize`, and the output follows Office.

PDF and PNG draw these kinds from measurements of PowerPoint exports: 32 charts of all kinds
with labels of 9 and 12 points, and 24 waterfalls with short and long category names. Word
exports of the same 32 charts agree. The width at which category names break into lines in
two rows is approximated. The inclusive quartile method, mean lines, open-ended ranges of a
histogram and banner labels of a treemap have no source form. Word for Mac draws
such a chart in a group without the offset of the group; the written place is that of the other
charts, which Word follows.
