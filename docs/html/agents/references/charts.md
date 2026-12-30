# Charts

> Column, bar, line, area, pie and doughnut charts, with their data, colors, legends, labels and axes.

The `#chart` directive produces an editable Office chart in DOCX and PPTX, with
its data in an embedded workbook, and draws the same chart in PDF and PNG. The
directive takes named arguments and no body.

## Data

A **category** labels a position along the chart, and a **series** is a named
sequence of values, one for each category.

```mote
#chart(
  kind = "column",
  title = "Revenue by quarter",
  width = inch(6),
  height = inch(3),
  data = {
    categories = { "Q1", "Q2", "Q3", "Q4" },
    series = {
      { name = "2025", values = { 12, 15, 16, 19 } },
      { name = "2026", values = { 14, 17, 21, 24 } }
    }
  }
)
```

- A single series may be written `data = { name = "Sales", values = { 4, 7 } }`.
- A value is a number or a numeric string; any other value counts as zero, with
  a warning, as does a `values` or `categories` member that is not an array.
- The data may be a binding, such as a JSON resource loaded with `json(...)`.

## Kinds

The `kind` argument is one of `column`, `bar`, `line`, `area`, `pie`,
`doughnut`, `pie_of_pie`, `bar_of_pie`, `radar`, `filled_radar`, `scatter`, `bubble` and
`stock`, one of the Office 2016 kinds `waterfall`, `funnel`, `histogram`, `pareto`,
`box_whisker`, `treemap` and `sunburst`, or one of the stacked forms `stacked_column`, `stacked_bar`,
`stacked_line`, `stacked_area`, `percent_stacked_column`, `percent_stacked_bar`,
`percent_stacked_line` and `percent_stacked_area`. The default is `column`. A pie or doughnut chart plots
only the first series. A `radar` chart sets three or more categories about a centre
and joins the values of each series. A `scatter` chart takes no categories; each series
has its places beside its values: `{ name = "One", x = { 1, 2.5 }, values = { 3, 5 } }`.
A `bubble` chart adds `sizes`. A `stock` chart has the series high, low and close, or open,
high, low and close, in this order. In a `pie_of_pie` or `bar_of_pie`, `split = 3` sets the
last three parts apart. The arguments `smooth = true` and `markers = false` concern the
lines of a chart, or of one series that states them.

A series of a column, line or area chart may state `kind = "line"`, `"column"` or
`"area"`, to have another form than the others, and `axis = "secondary"`, to have a value axis of its own at the right:
`{ name = "Share", kind = "line", axis = "secondary", values = { 12.5, 14 } }`.
The `axis.secondary` table gives that axis its `title`, `minimum`, `maximum`, `step` and
`visible`. In a `scatter` chart, `kind = "line"` joins the points of a series, and
`axis.category` takes a `minimum`, a `maximum` and a `step`.

The kinds of Office 2016 show one series, apart from `box_whisker`:

```mote
#chart(kind = "waterfall", totals = { "Start", "End" }, data = {
  categories = { "Start", "Sales", "Costs", "End" }, values = { 100, 60, -45, 115 }
})
#chart(kind = "treemap", data = {
  categories = { { "Fruit", "Apple" }, { "Fruit", "Plum" }, { "Roots", "Beet" } },
  values = { 30, 20, 40 }
})
```

- `waterfall`: the values are changes; `totals` names the categories whose bars start at
  zero and state a whole value. The colors are those of increases, decreases and totals.
- `histogram`: values without categories; `bins = 5` or `bin_width = 10` states the ranges.
- `pareto`: sorts the categories itself and adds the line of their running share.
- `box_whisker`: each series becomes one box.
- `treemap` and `sunburst`: a category is a name, or an array from the outer branch inward.
- `funnel`: one centered bar for each category.

## Size

The default size is 6 by 3.5 inches. A chart wider than the text column of a
document is reduced to fit, with its proportions kept. The `width` and `height`
arguments require units.

## Appearance

```mote
#chart(
  kind = "bar",
  title = { text = "Coverage", size = pt(13), bold = true, color = "#0b3b4f" },
  data = { categories = { "North", "South" }, series = { { name = "Cover", values = { 26, 31 } } } },
  colors = { "#2563eb", "#059669" },
  background = "#ffffff",
  border = { color = "#cbd5e1", width = pt(1) },
  plot_area = { fill = "#f8fafc" },
  gridlines = { major = true, minor = false },
  axis = {
    category = { title = "Region" },
    value = { title = { text = "Percent", size = pt(11), bold = true } }
  },
  legend = "bottom",
  data_labels = { value = true, position = "outside_end" },
  gap_width = 80,
  text = { size = pt(12) }
)
```

- The `colors` array gives one color for each series in order, or for each slice
  of a pie or doughnut chart. The default palette begins with blue, green and
  amber.
- The `legend` argument is `true`, `false`, or one of `"right"`, `"left"`, `"top"`
  and `"bottom"`. Unless it is given, a pie or doughnut chart, and a chart with
  more than one series, shows a legend.
- The `data_labels` argument is `true` for values, or a table selecting `value`,
  `category`, `series` and `percent`, with a `position` of `center`, `inside_end`,
  `inside_base`, `outside_end`, `best_fit`, `left`, `right`, `top` or `bottom`.
- An `axis` table may hide an axis: `axis = { value = { visible = false } }` or
  `category` leaves out its labels, line and title, and gives their room to the plot.
- The `gap_width` argument is the space between groups of bars, and `overlap` the
  overlap of bars within a group, each as a percentage of a bar's width.
- A chart without a `title` has no title area.
- The `data_labels` argument applies to every kind of chart. A value of zero
  draws its label and no bar.
- The `text` argument is a table whose only member is `size`, as in
  `text = { size = pt(14) }`. The size applies to the axis labels, the legend and
  the data labels; the titles keep their own sizes. The defaults are Office's: 14
  points for the chart title, 10 for an axis title and 9 for the labels. An axis
  title takes a string or the same table as `title`. A
  chart on a slide deserves 14 points or more and a large box.
- The axis labels, legend and data labels take the color of the style
  `Normal`, and no chart argument colors them. A chart on a dark slide is legible
  when that style has a light color.
- The lines follow Office's default chart style: light grey (`#D9D9D9`) gridlines and
  category axis at 0.75 pt, no value axis line and no tick marks. The `gridlines`
  table's `color` and `width` replace the gridline defaults.

## The value axis

The range and step of the value axis follow Office's automatic rules unless a
range is stated. The axis starts at zero and is padded by a twentieth beyond the
data, the step is 1, 2 or 5 times a power of ten chosen for the height of the
chart, and every step is labelled. If the values are all close together, within
a sixth of the largest, the axis starts just below the smallest instead, as in
Office; a stated `minimum = 0` forces zero.

```mote
#chart(
  kind = "column",
  data = { categories = { "North", "South" }, values = { 50, 120 } },
  axis = { value = { minimum = 0, maximum = 200, step = 50 } }
)
```

- The `minimum` and `maximum` of `axis.value` are numbers. Either may be given
  alone, and the minimum must be less than the maximum. The `step` is the distance between labelled
  values; without it the step is automatic, widens for a larger `text` size, and
  may leave the maximum unlabelled.
- A stated range does not follow the data. A chart whose data changes between
  the frames of an animation keeps one scale when both bounds are stated.
- A bar, line or area beyond a stated bound is cut off at the edge of the plot.
- A percentage-stacked, pie or doughnut chart has no free value range, and a
  range or step stated for one has no effect and gives a warning.
- A label too long for its place is drawn smaller in PDF and PNG output, with a
  warning. A shorter label, a wider chart or a smaller `text.size` avoids it.

## Limits

- Surface and 3D charts are not available, nor
  are trendlines, error bars or colors for individual points.
- An area chart shows no data labels in PDF and PNG output.
- In PDF and PNG output, a chart inside a table cell becomes text, and a chart in
  a header or footer is omitted, each with a warning.
- A horizontal bar chart may omit value-axis labels that would collide.

---

Previous: [Notes, links and references](notes-and-references.md) · Next: [Shapes](shapes.md) · Index of every page: [llms.txt](../../llms.txt)
