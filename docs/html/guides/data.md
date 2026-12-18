# Data, loops and conditions

> Bindings, JSON and CSV files, loops that generate rows and paragraphs, conditions, imports, and number and date formatting.

A document often repeats a pattern over data: a row for each region, a paragraph
for each telescope. Mote reads JSON and CSV files and repeats content over them
without any scripting.

## Bindings

The `#let` declaration names a value, and `#name` inserts it.

```mote
#let(client = "Acme", total = 1234.5, accent = color("#2563eb"), report = { quarter = "Q3", totals = { 10, 20 } })
#let(second = report.totals.1)

#heading(level = 1)[Report for #client]

The #report.quarter total is #span(color = accent)[#format_money(total)], and the second figure is #second.
```

A path such as `report.quarter` reads a field. An array member is read in an
expression, counted from zero, as `report.totals.1`, and bound to a name for
insertion.

## Files

The helper `json(path)` reads a JSON file, and `csv(path)` reads a CSV file as an
array of objects keyed by its header row. Every CSV value is a string. A path is
relative to the source.

```mote
#let(sales = json("sales.json"), rows = csv("sales.csv"))

#chart(kind = "line", title = sales.title, data = sales.chart)

#for row in rows {#paragraph[#row.region: #row.revenue million, up #row.change%.]}
```

## Loops

The form `#for name in value {content}` repeats its content for each member of an
array or object. A loop can generate rows, cells, list items and paragraphs
wherever the enclosing directive accepts them.

```mote
#let(sales = json("sales.json"))

#table[
  #row(repeat_header = true)[#cell[**Region**] #cell[**Revenue**]]
  #for region in sales.regions {#row[#cell[#region.name] #cell[#region.revenue]]}
]
```

## Conditions

The form `#if(value)[content] else [other content]` includes one branch. The
values `nil`, `false`, zero, an empty string, an empty collection and a zero
length are false; every other value is true.

```mote
#let(sales = json("sales.json"))

#for region in sales.regions {
  #paragraph[#region.name: #if(region.paid)[paid] else [awaiting payment].]
}
```

A comparison such as `count > 3` is a Lua expression, and requires
[Lua](lua.md).

## Numbers, money and dates

| Helper | Example | Result |
| --- | --- | --- |
| `format_number` | `format_number(1234.5, 1, grouping = true)` | `1,234.5` |
| `format_money` | `format_money(1234.5)` | `$1,234.50` |
| `format_date` | `format_date("2026-01-31", "ddd D MMM")` | `Sat 31 Jan` |
| `days_between` | `days_between("2026-01-31", "2026-03-14")` | `42` |
| `add_days`, `add_months` | `add_months("2026-01-31", 1)` | `2026-02-28` |
| `date_part` | `date_part("2026-03-14", "week")` | the week number |

The binding `today` holds the date of the compilation, and the option
`--today 2026-11-04` fixes it, so that the document does not change from day to day.

```mote
#let(start = date("2026-01-31"), finish = "2026-03-14")

The work runs from #format_date(start) to #format_date(finish, "ddd D MMM"):
#days_between(start, finish) days.
```

## Imports

`#import("shared")` evaluates `shared.mote` beside the source and makes its
bindings, defaults, styles and fonts available, without inserting its text. A
house style, a set of brand colors, or a component written in Lua is shared in
this way between documents.

## A document from one data file

The pieces combine. One JSON file supplies a heading, a chart, a table and a
sentence for each record, and the document follows the file when it changes.

```mote
#let(sales = json("sales.json"))

# #sales.title

#chart(kind = "column", data = sales.chart, width = inch(5), height = inch(2.2), legend = "bottom")

#table(width = inch(5))[
  #row(repeat_header = true)[#cell[**Region**] #cell(alignment = "right")[**Revenue**] #cell[**Status**]]
  #for region in sales.regions {
    #row[#cell[#region.name] #cell(alignment = "right")[#format_money(region.revenue)] #cell[#if(region.paid)[Paid] else [Awaiting payment]]]
  }
]
```

## Reference

- [Data, conditions and loops](../agents/references/data.md) in the
  agent skill.
- [Bindings](../language/bindings.md),
  [JSON data](../language/json-data.md),
  [CSV data](../language/csv.md),
  [conditions and iteration](../language/control-flow.md),
  [value helpers](../language/value-helpers.md) and
  [imports](../language/imports.md) in the language reference.

---

Previous: [Slide decks](slides.md) · Next: [Lua and functions](lua.md) · Index of every page: [llms.txt](../llms.txt)
