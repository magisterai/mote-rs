# Charts

> Editable column, bar, line, area, pie and doughnut charts, from inline data or a JSON file.

The `#chart` directive produces a native chart: Word and PowerPoint receive an
editable chart with its data in an embedded workbook, and the PDF and PNG output
draws the same chart. The directive takes arguments and no body.

![A column chart of clear hours at two telescopes, rendered by Mote.](../assets/images/chart-1.png)

## A first chart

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

A single series can be written `data = { categories = ..., values = ... }`.

## Data from a file

The data can come from a JSON file, loaded with `json(...)` and bound with
`#let`. No scripting is needed. Given a file `sales.json` whose `chart` field
holds categories and series:

```json
{
  "title": "Revenue by quarter",
  "chart": {
    "categories": ["Q1", "Q2", "Q3", "Q4"],
    "series": [
      { "name": "North", "values": [12, 15, 16, 19] },
      { "name": "South", "values": [9, 11, 14, 13] }
    ]
  }
}
```

the chart reads it directly:

```mote
#let(sales = json("sales.json"))

#chart(kind = "line", title = sales.title, data = sales.chart, legend = "bottom")
```

## Kinds

The `kind` is `column`, `bar`, `line`, `area`, `pie`, `doughnut`, `pie_of_pie`, `bar_of_pie`,
`radar`, `filled_radar`, `scatter`, `bubble`, `stock`, `waterfall`, `funnel`,
`histogram`, `pareto`, `box_whisker`, `treemap` or `sunburst`, or a stacked
form: `stacked_column`, `stacked_bar`, `stacked_line`, `stacked_area`,
`percent_stacked_column`, `percent_stacked_bar`, `percent_stacked_line` and
`percent_stacked_area`. A pie or doughnut chart plots
its first series.

## Appearance

```mote
#chart(
  kind = "bar",
  title = { text = "Coverage", size = pt(13), bold = true, color = "#0b3b4f" },
  data = { categories = { "North", "South" }, series = { { name = "Cover", values = { 26, 31 } } } },
  colors = { "#2563eb", "#059669" },
  gridlines = { major = true, color = "#e4e8f0" },
  axis = { category = { title = "Region" }, value = { title = "Percent", minimum = 0, maximum = 40 } },
  legend = "bottom",
  data_labels = { value = true, position = "outside_end" },
  text = { size = pt(11) }
)
```

- `colors` gives one color for each series, or for each slice of a pie.
- `legend` is `true`, `false`, or a side: `"right"`, `"left"`, `"top"` or
  `"bottom"`.
- `data_labels` is `true`, or an object choosing `value`, `category`, `series`
  and `percent`, with a `position`.
- `axis.value` takes `minimum`, `maximum` and `step`; without them the range
  follows Office's automatic rules.
- `axis.secondary` takes the same for a second axis at the right, by which the
  series with `axis = "secondary"` are measured.
- `text.size` sets the size of the axis labels, the legend and the data labels.

> [!NOTE]
> Three-dimensional and surface charts are not available, nor are trendlines.

## A gallery of kinds

```mote
#let(data = { categories = { "Q1", "Q2", "Q3", "Q4" }, series = {
  { name = "North", values = { 12, 15, 16, 19 } },
  { name = "South", values = { 9, 11, 14, 13 } } } })

#chart(kind = "line", title = "line", data = data, width = inch(5), height = inch(2.2), legend = "right")
#chart(kind = "stacked_column", title = "stacked_column", data = data, width = inch(5), height = inch(2.2), legend = "right")
#chart(kind = "area", title = "area", data = data, width = inch(5), height = inch(2.2), legend = "right")
```

A pie or a doughnut takes one series, and colors each slice.

```mote
#chart(
  kind = "doughnut", title = "Candidates by status", width = inch(4.5), height = inch(2.6),
  data = { categories = { "Confirmed", "Candidate", "Rejected" }, values = { 12, 28, 8 } },
  colors = { "#14213d", "#c2581d", "#cbd5e1" },
  legend = "right", data_labels = { percent = true }
)
```

## The value axis

The value axis starts at zero and chooses its own step unless a range is stated.
A stated `minimum`, `maximum` and `step` fix the scale, which keeps two charts
comparable.

```mote
#chart(
  kind = "column", width = inch(4.5), height = inch(2.2),
  data = { categories = { "North", "South" }, values = { 50, 120 } },
  axis = { value = { minimum = 0, maximum = 200, step = 50, title = "Units" } },
  data_labels = true
)
```

## Charts on slides

A chart on a slide takes the font and the color of the style `Normal`, as all text
there does. It is stacked with the rest of the slide, or stands in a box at a place of
its own. Set the labels to 14 points or more, since a slide is read from afar.

```mote
#document(body = false, page = { size = "16:9" }, margin = { top = inch(0.6), bottom = inch(0.5), left = inch(0.8), right = inch(0.8) }, background = "#0b1226")
#style "Normal" (run = { size = pt(20), color = "#e8ecf6" })

# Clear hours

#chart(kind = "column", text = { size = pt(16) }, width = inch(11.7), height = inch(5),
       colors = { "#f08a3c", "#7f9cff" }, legend = "bottom",
       data = { categories = { "May", "Jun", "Jul" }, series = {
         { name = "North", values = { 118, 136, 142 } },
         { name = "South", values = { 110, 124, 134 } } } })
```

## Reference

- [Charts](../agents/references/charts.md) in the agent skill.
- [Charts](../language/charts.md) and
  [JSON data](../language/json-data.md) in the language reference.

---

Previous: [Notes and references](notes-and-references.md) · Next: [Slide decks](slides.md) · Index of every page: [llms.txt](../llms.txt)
