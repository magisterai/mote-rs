# Charts

> Chart data, kinds, dimensions, appearance, legends and labels.

A **chart** is a block element that associates categories and numeric series with
a chart kind and appearance properties. `chart` takes named arguments, requires
a `data` property table, and accepts no content body or positional arguments.
The evaluated model retains chart data and normalized formatting attributes.
Output support is recorded separately in the [chart checklist](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/chart.md).

## Data and chart kinds

A **category** labels a position in a series. A **series** has a name and an ordered
array of values. The conventional data form uses `categories` for the category
array and `series` for an array of property tables; each series table contains
`name` and `values`. Values can come from the bindings, JSON resources, or Lua
constructors defined in earlier chapters.

```mote
#chart(kind = "column", title = "Quarterly revenue", data = {
  categories = {"Q1", "Q2"},
  series = {{name = "Revenue", values = {10, 12}}}
})
```

This produces one chart element with no children. Its data retains both labels
and the named values array. Data contents are not normalized during evaluation:
strings remain strings, array lengths remain unchanged, and extra data fields are
retained. Model acceptance alone does not validate that data can be plotted.

The kinds are `column`, `bar`, `line`, `stacked_line`, `percent_stacked_line`, `pie`,
`doughnut`, `stacked_column`,
`stacked_bar`, `percent_stacked_column`, `percent_stacked_bar`, `area`,
`stacked_area`, `percent_stacked_area`, `radar`, `filled_radar`, `scatter`, `bubble`, `stock`,
`pie_of_pie`, `bar_of_pie`, `waterfall`, `funnel`, `histogram`, `pareto`, `box_whisker`,
`treemap`, and `sunburst`. Kind names are case-sensitive.
The lines of `stacked_line` add the values of the series before them, negative values
included, and those of `percent_stacked_line` add their shares of the category.
A `radar` chart places the categories about a centre, clockwise from the top, and
measures the values from there. Its gridlines join the categories, the line of a series
returns to its first value unless the series is shorter than the categories, and the
labels of the categories, of which each has at most a quarter of the width of the plot,
stand outside. Its axes have no titles. A `filled_radar` chart fills the area within the
line of each series, a later one over the earlier ones.

```mote
#chart(kind = "radar", data = {
  categories = {"Speed", "Strength", "Balance", "Skill"},
  series = {{name = "2025", values = {3, 5, 4, 2}}, {name = "2026", values = {4, 4, 5, 3}}}
})
```

A `scatter` chart draws points that have a place along each of two value axes. A series
has the array `x` beside its `values`, one place for each value; without it the points
stand at 1, 2 and so on. Points for which one of the two is missing are not drawn.
The chart has no categories: `axis.category` names or hides its horizontal axis, and
states its `minimum`, `maximum` and `step` under the rules of the value axis. A point beyond
either range is not drawn. A series with `kind = "line"` has its points joined by straight
lines in their order. Its gridlines run from both axes, and where an automatic range
leaves out zero it extends a twentieth of the span beyond the data on both sides. A data
label stands to the right of its point unless its position is another of `left`, `top`,
`bottom` and `center`.

```mote
#chart(kind = "scatter", data = {series = {
  {name = "Sample", x = {152, 160, 171, 183}, values = {52, 61, 70, 83}}
}}, axis = {category = {title = "Height"}, value = {title = "Weight"}})
```

```mote
#chart(kind = "scatter", data = {series = {
  {name = "Measured", x = {1, 2.5, 4}, values = {3, 5, 4}},
  {name = "Trend", kind = "line", x = {1, 4}, values = {3, 5}}
}}, axis = {category = {minimum = 0, maximum = 5, step = 1}})
```

A `bubble` chart is a scatter chart whose series have the array `sizes` as well. The area
of a bubble is in proportion to its size, and the largest of the chart has a quarter of
the shorter side of the plot as its width. A size that is not positive draws nothing.

```mote
#chart(kind = "bubble", data = {series = {
  {name = "Markets", x = {10, 20, 35}, values = {3, 5, 4}, sizes = {10, 40, 20}}
}})
```

A `stock` chart shows prices by day. Its series are, in this order, the highest, the lowest
and the closing price, or the opening, the highest, the lowest and the closing one; another
number of series is an error of output. A line joins the highest and the lowest price of
each day. A mark stands at the closing price, or a bar from the opening price to it, which
is white where the price rose and dark where it fell.

```mote
#chart(kind = "stock", data = {categories = {"Mon", "Tue"}, series = {
  {name = "Open", values = {38, 42}}, {name = "High", values = {44, 48}},
  {name = "Low", values = {36, 40}}, {name = "Close", values = {42, 41}}
}})
```

A `pie_of_pie` or a `bar_of_pie` takes the last parts out of a pie and shows them in a
smaller pie or in a bar beside it. A sector named `Other` stands for them in the pie. The
argument `split` states how many parts they are; without it they are the last third,
rounded up. The colour of that sector follows those of the parts, and is paler where the
palette would begin anew.

```mote
#chart(kind = "bar_of_pie", split = 2, data = {
  categories = {"Rent", "Wages", "Food", "Other"}, values = {40, 35, 15, 10}
})
```

`smooth = true` draws the lines of a chart as curves through their points, and
`markers = false` leaves out the marks of the points. A series may state either for itself,
which goes before what the chart states. Both concern the lines of any chart, those of a
scatter chart included.

```mote
#chart(kind = "line", smooth = true, markers = false, data = {
  categories = {"Q1", "Q2", "Q3"}, series = {{name = "North", values = {3, 7, 2}}}
})
```

A series of a column, line or area chart, stacked or not, may state `kind = "line"`,
`"column"` or `"area"`, which draws it in that form with the others. Areas lie beneath
columns, and columns beneath lines, and the legend names them in this order. A series may
also state `axis = "secondary"`, which measures it by
a second value axis at the right of the plot. The series of another form do not take part in the stacking
of the others. The arguments of `axis.value` belong to the first axis, and `axis.secondary`
takes the same ones for the second: `title`, `minimum`, `maximum`, `step` and `visible`. A
second axis that is not visible still measures its series; where every series is on the second axis, the chart
has that axis alone at its usual place. The first axis of a percentage-stacked chart
measures shares, so that a series of another form there without the second axis is an error of output.

```mote
#chart(kind = "column", data = {categories = {"North", "South"}, series = {
  {name = "Sales", values = {30, 52}},
  {name = "Share", kind = "line", axis = "secondary", values = {12.5, 14}}
}})
```

```mote
#chart(kind = "column", data = {categories = {"North", "South"}, series = {
  {name = "Sales", values = {30, 52}},
  {name = "Share", kind = "line", axis = "secondary", values = {12.5, 14}}
}}, axis = {value = {title = "Tonnes"},
            secondary = {title = "Percent", minimum = 0, maximum = 20, step = 5}})
```

### Kinds of Office 2016

The kinds `waterfall`, `funnel`, `histogram`, `pareto`, `box_whisker`, `treemap` and
`sunburst` belong to Office 2016 and later. A program that does not know them shows a
notice in the place of the chart. Apart from `box_whisker`, each of them shows the first
series alone. The text, the titles, the legend, the colors and the areas follow the rules
of the other charts. Their data labels have fixed places and no percentages.

A `waterfall` chart starts each bar where the one before it ends, so that the values are
changes. The argument `totals` is an array of category names; the bar of such a category
starts at zero and shows its whole value. The first three colors belong to increases,
decreases and totals, and the legend names these three.

```mote
#chart(kind = "waterfall", totals = {"Start", "End"}, data_labels = true, data = {
  categories = {"Start", "Sales", "Costs", "End"}, values = {100, 60, -45, 115}
})
```

A `funnel` chart centers a horizontal bar for each category, from the top down. The width
of a bar is in proportion to its value.

```mote
#chart(kind = "funnel", data_labels = true, data = {
  categories = {"Visits", "Leads", "Orders"}, values = {500, 320, 90}
})
```

A `histogram` counts the values of its series in ranges of one width, and takes no
categories. Each range includes its upper end, and the first one its lower end as well.
The argument `bins` states the number of ranges, a positive integer, or `bin_width` their
width, a positive number, which has precedence. Without either, the width follows Scott's
rule, 3.5 standard deviations divided by the cube root of the count, in two digits.

```mote
#chart(kind = "histogram", bin_width = 5, data = {
  values = {21, 22, 24, 27, 28, 28, 31, 33, 34, 38, 41}
})
```

A `pareto` chart sorts the categories from the greatest value to the least. A line in the
second color shows the share of the total that the categories up to each one have, by a
percentage axis at the right.

```mote
#chart(kind = "pareto", data = {
  categories = {"Late", "Broken", "Dirty"}, values = {40, 95, 25}
})
```

A `box_whisker` chart sums up each series in one box and takes no categories. The box
reaches from the first quartile to the third, with a line at the median and a cross at the
mean. The quartile at a share p of n values lies at the place p(n + 1) of the sorted
values. The whiskers reach the farthest values within one and a half times the height of
the box, and every value beyond them has a mark of its own.

```mote
#chart(kind = "box_whisker", data = {series = {
  {name = "North", values = {12, 15, 17, 18, 20, 22, 24, 29, 61}},
  {name = "South", values = {8, 9, 14, 15, 16, 19, 21, 22, 25}}
}})
```

A `treemap` divides a rectangle and a `sunburst` a circle among the categories in
proportion to their values, the greatest first. A category of either is a name, or an
array of names from the outermost branch to the category itself. A branch has the sum of
the categories within it. The colors belong to the outermost branches, which the legend
names. A sunburst has one ring for each level. Values that are not positive are left out.
Both kinds label their parts with their names unless `data_labels` states otherwise, and
leave out a label that has no room.

```mote
#chart(kind = "treemap", data = {
  categories = {{"Fruit", "Apple"}, {"Fruit", "Plum"}, {"Roots", "Beet"}},
  values = {30, 20, 40}
})
```

```mote
#chart(kind = "sunburst", legend = "right", data = {
  categories = {{"North", "Oslo"}, {"North", "Bergen"}, {"South", "Rome"}},
  values = {8, 5, 9}
})
```

An omitted kind remains absent in the evaluated model and selects `column` when
resolved for output. Data interpretation is separate from argument normalization.

## Resolving data

`data.categories` supplies category labels; `data.labels` is used when categories
is not an array. Category values become text without trimming. When the selected
array is empty or absent, labels `1`, `2`, and so on cover the longest series.

`data.series` supplies ordered series tables. Entries without a `values` array are
skipped. Series names are trimmed; an empty or absent name becomes `Series N`,
where N is the entry's original one-based position. If `series` is not an array,
`data.values` supplies one series named by `data.name`, defaulting to `Series 1`.
An existing series array takes precedence over this shorthand, even when empty.

Numeric values remain numeric; numeric text is parsed after trimming. Other
unparseable values become zero. Non-finite values are rejected during output.

A chart that loses data by these rules is still drawn, and every output reports
the loss by a warning: a `categories` or `labels` member where neither is an
array, a `series` entry that is not a table with a `values` array, a `series` or
`values` member that leaves the chart without a series because it is not an
array, and a value that is not numeric.
Arrays retain their different lengths. Editable workbook columns preserve exactly
the supplied category and series entries, matching their chart caches; missing
cells stay absent. As in Word and PowerPoint, a chart shows only as many categories
as its longest series has values, and a line, an area or the columns of a shorter
series end with its last value. Values beyond the category labels are ignored.

## Dimensions and appearance

`title` accepts a string or number and normalizes it to text. A title object
instead supplies `text` together with optional formatting: `size` (a length),
`bold` and `italic` (booleans), `color` (a hex color), and `font` (a typeface
name). An omitted field keeps the default title formatting.

Chart text defaults to the body typeface and the text colour: Aptos and black in
text that flows, and the font and the colour of the [text of the page](https://github.com/magisterai/mote-rs/blob/master/docs/specification/pages.md#text) on
a page without a body. The
default sizes are those of the chart style that Office gives a new chart: 14
points for the chart title, 10 points for an axis title and 9 points for a
label. Editable output writes the typeface, the colour and the size into the
chart's text properties and into every title run, since Office otherwise draws a
title run at 18 points in its own default typeface.

A **label** of a chart is an axis tick label, a category label, a legend entry
or a data label. `text` accepts a property table whose only member is `size`, a
positive length with a unit, as in `text = {size = pt(14)}`; the size replaces
the default of 9 points for every label. The chart title and the axis titles
are not labels and keep their own sizes. Any other member of the table is
retained without effect, and output reports it in a warning; a value that is
not a property table is a type error.

```mote
#chart(kind = "column",
       title = {text = "Live coral cover", size = pt(13), bold = true, color = "#0b3b4f"},
       data = {categories = {"North", "South"}, series = {{name = "2026", values = {26, 27}}}})
```

A chart without a title has no title area: editable output marks the automatic
title as deleted, and native output gives the space to the plot. `width` and `height`
use the established non-negative length rules. Chart dimensions default to 6 inches
by 3.5 inches.
`background` accepts a hex color.

`colors` accepts an array of colors or a property table of colors. Every member
is normalized, including additional property-table keys. `axis` accepts a property
table and retains its contents unchanged, apart from `visible` and the ranges
defined below. `style` accepts a string and is retained;
its presence does not establish a formatting effect. Arrays choose colors in
order. Property tables use consecutive `series1`, `series2`, and so on, stopping
at the first missing entry. Remaining colors use the repeating palette `#2563EB`,
`#059669`, `#D97706`, `#DC2626`, `#7C3AED`, `#0891B2`. Pie and doughnut colors
apply to points in the first series. Axis tables use `category.title` and
`value.title`, with `name` as a fallback for an empty title. An axis title
accepts a string or a title object with the members and rules of the chart
`title`, as in `axis = {value = {title = {text = "Tonnes", size = pt(12), bold =
true}}}`; an omitted `size` is 10 points.

`axis.category.visible` and `axis.value.visible` accept a boolean, by default true. An
axis that is not visible has no labels, no line and no title, and leaves its room to the
plot. Its gridlines remain, and so does a stated range. Pie and doughnut charts have no
axis to hide.

```mote
#chart(data = {categories = {"North", "South"}, series = {{name = "2026", values = {26, 27}}}},
       axis = {value = {visible = false}}, gridlines = false, data_labels = true)
```

The value axis has an automatic range, chosen from the data. The automatic
range starts at zero and extends beyond the value farthest from zero. If the
values all have one sign, are not all equal, and differ by no more than a sixth
of the magnitude of the value farthest from zero, the range instead starts
beyond the value nearest zero by half that difference, moved outward to a whole
number of steps, as in Office. A stacked kind is judged by the running totals of
each category in place of its values, and a percentage-stacked kind is exempt. A
stated minimum of zero restores the start at zero. A stated range
replaces the automatic one: `axis.value.minimum` and `axis.value.maximum` each accept a finite
number, or a string that is one, and normalize to a number. Either may be given
alone, and the other bound then remains automatic. If both are given, the
minimum must be less than the maximum. A value that is not a finite number, or a
minimum not less than the maximum, is an error. The step between labelled values
is automatic and is chosen for the range in force, unless `axis.value.step`
states it. The step is a positive finite number, or a string that is one; any
other value is an error. The step is the distance between labelled values and
between major gridlines, and may be stated with or without a bound. The first
labelled value is the minimum, and the last is the greatest that does not exceed
the maximum. An unstated bound beside a stated step is the automatic bound moved
outward to a whole number of steps. A stated step may divide the range in force
into no more than 100 intervals: a finer step is an error when both bounds are
stated, and otherwise an error of PDF and PNG output, where the range follows
from the data.
The category axis crosses the value axis at zero, or at the bound nearer zero if
the range excludes zero.

A stated range may exclude data. A bar, line or area is then drawn only where it
lies within the range, and ends at the edge of the plot. A line marker or data
label belongs to a value within the range; the data label of a bar is drawn if
any part of the bar lies within the range, and is placed inside the end of a bar
that reaches a stated bound. A stated range does not change with the data, so
that charts with different data share one scale.

The percentage-stacked kinds have a fixed percentage scale, and the pie and
doughnut kinds have no value axis. A range or step stated for one of these kinds is
retained in the model, has no effect on output, and is reported by a warning in
PPTX, PDF and PNG output.

The labels of the categories beneath a chart are divided between words where they
exceed the width of their category. Where a word alone exceeds it, Word, PowerPoint,
PDF and PNG output slant the labels, set them upright where the categories are
narrower still, and beyond that show only every second or a later one. Turned labels
take at most about half of the height of the plot and are cut short beyond it. PDF
and PNG output reports labels that are cut short or left out by a warning.

PDF and PNG output reduces the category label of a bar chart, a value axis label, a
legend entry or a data label that does not fit its place, so that the label is smaller than
the label size of its chart. One warning for each chart names the chart and the
kinds of label that were reduced. A shorter label, a wider chart or a smaller
`text.size` removes the reduction.

`border` accepts a boolean, color, or property table. Its table form normalizes
`enabled` as a boolean, `color` as a color, and `width` as a length. `plot_area`
accepts a boolean or property table; its table normalizes `background`, `fill`,
and `color` as colors, and `border` by the same border rules. Chart and plot areas default to no fill
and no border. An enabled border defaults to one point and `#D1D5DB`. In a plot
area table, the first nonempty background/fill/color supplies its fill. A boolean
plot area has no appearance effect.

`gridlines` accepts a boolean or property table. Its table normalizes `major` and
`minor` as booleans, `color` as a color, and `width` as a length. `gap_width` and
`overlap` accept signed integers or integer strings and normalize to numbers;
evaluation does not apply an output-specific percentage range. Editable bar and
column charts confine the gap to the range from 0 to 500 and the overlap to the
range from -100 to 100, which are the ranges of the chart format; stacked
variants default to 100% overlap. Omitted gridlines enable major lines and disable
minor lines; a boolean controls major lines.

```mote
#chart(data = {categories = {"A", "B"}, series = {{values = {4, 7}}}},
       width = inch(6), height = inch(3),
       colors = {"#2563eb", "#059669"}, background = "#fff",
       border = {color = "#cbd5e1", width = pt(1)},
       plot_area = {fill = "#f8fafc", border = false},
       gridlines = {major = true, minor = false}, gap_width = "75", overlap = -25)
```

The model retains typed dimensions, normalized colors, the nested property tables,
and numeric gap/overlap values. Additional nested metadata is retained without an
implied formatting effect.

The lines of a chart follow the default style of an Office chart. A gridline
without an authored color or width is drawn in `#D9D9D9` at three quarters of a
point; an authored color or width replaces the corresponding default. The
category axis is a line of the same color and width, the value axis has no line,
and neither axis has tick marks. An axis label takes the chart's text color with
its luminance scaled to 65% and raised by 35%, which is `#595959` for black text;
a chart in flowing text uses black, and one on a page without a body the color of the
text there.

## Legend and labels

`legend` accepts a boolean, the strings `true` or `false`, a position string, or a
property table. Input positions are `right`, `left`, `top`, and `bottom`; they
normalize to `r`, `l`, `t`, and `b`. The shortened forms are model values and are
not accepted as legend input positions. Without a legend attribute, pie and
doughnut charts show a legend, and other charts show one when more than one series
exists. Line and area kinds place it at the top; others use the bottom. A legend beside
stacked lines names the last series first, as Office does. A legend
table defaults to enabled and normalizes `enabled` as a
boolean and `position` by the same position rules.

`data_labels` accepts a boolean or property table. Its table normalizes `enabled`,
`value`, `category`, `series`, `percent`, and `percentage` as booleans. Both percentage
keys remain distinct in the model and either can enable percentages. A true
boolean enables value labels. A property table defaults to enabled; when it
selects no value/category/series/percentage component, value labels are enabled.
Position names normalize as follows; each
normalized value is also accepted as label input.

| Label position | Normalized value |
| --- | --- |
| `center` | `ctr` |
| `inside_base` | `inBase` |
| `inside_end` | `inEnd` |
| `outside_end` | `outEnd` |
| `best_fit` | `bestFit` |
| `left`, `right`, `top`, `bottom` | `l`, `r`, `t`, `b` |

```mote
#chart(data = {series = {{name = "Total", values = {4, 7}}}},
       legend = {enabled = true, position = "bottom"},
       data_labels = {value = true, category = true, position = "outside_end"})
```

The legend position becomes `b` and label position becomes `outEnd`. These are
normalized authoring intentions; output support does not follow from storing them.

Native output sets a pie's labels just inside the circle on each sector's middle
ray, and a doughnut's within its ring. A label may cross into a neighbouring
sector, as Office's best fit allows. If two labels would overlap, or a pie label
would leave the circle, the labels move into columns beside the chart with leader
lines.

## Overrides and constructors

As with other content directives, named arguments are type-checked before
`properties` overrides are merged. The resulting designated formatting fields
are then normalized. `data` must be supplied as a named argument even when a
`properties` table also contains it. Data contents, and axis contents other than `visible` and the ranges
of the axes, remain unchanged by normalization. An override can therefore retain values that output cannot use.

With Lua enabled, `document.chart` constructs the same element from a property
table. It accepts no body arguments. Its data can use previously loaded JSON
objects without a second parsing or conversion rule.

---

Previous: [Shapes and lines](drawings.md) · Next: [Presentations and positioned boxes](presentations.md) · Index of every page: [llms.txt](../llms.txt)
