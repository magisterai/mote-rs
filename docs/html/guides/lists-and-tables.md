# Lists and tables

> Bulleted, numbered and task lists, Markdown and directive tables, merged cells, borders and table defaults.

Lists and tables are written in Markdown first. The directive forms are used when
a list or table needs formatting that Markdown cannot express.

## Lists in Markdown

A line beginning `-` starts a bulleted item, and `1.` a numbered one. An indented
marker begins a nested list, and `[ ]` or `[x]` makes an item a task.

```mote
- Prepare the report
  1. Check the totals.
  2. Write the summary.
- Share the report.
- [x] Book the room.
- [ ] Send the agenda.
```

## Formatted lists

The `#list` and `#ordered_list` directives hold `#item` directives. The ordered
form takes a starting number and a numbering format.

```mote
#ordered_list(start = 3, format = "upper_roman", indent = { left = pt(36), hanging = pt(18) })[
  #item[Review the findings.]
  #item[Approve the budget.
    #list[
      #item[Operations]
      #item[Research]
    ]
  ]
]
```

The `format` is `decimal`, `lower_alpha`, `upper_alpha`, `lower_roman` or
`upper_roman`. A list body can contain only items.

## Tables in Markdown

A Markdown table has a header line, a delimiter line and body lines. A colon in
the delimiter aligns its column; the header row is bold and repeats on each page.

```mote
| Region | Revenue | Change |
| :--- | ---: | :---: |
| North | 4.2 | +12% |
| South | 3.1 | +4% |
```

## Formatted tables

The `#table`, `#row` and `#cell` directives give control of every edge and cell.
A cell holds block content: paragraphs, lists, images and further tables.

```mote
#table(
  width = inch(6),
  alignment = "center",
  cell = { margin = { vertical = pt(4), horizontal = pt(8) } },
  borders = { all = { style = "single", width = pt(0.5), color = "#cbd5e1" } }
)[
  #row(repeat_header = true)[
    #cell(fill = "#1e3a8a")[#span(bold = true, color = "#ffffff")[Region]]
    #cell(fill = "#1e3a8a", alignment = "right")[#span(bold = true, color = "#ffffff")[Revenue]]
  ]
  #row[#cell[North] #cell(alignment = "right")[4.2]]
  #row[#cell(colspan = 2, fill = "#f1f5f9")[Totals are in millions of dollars.]]
]
```

- The table takes `width`, `alignment`, a `cell` object of defaults for every
  cell, and `borders`, whose edges are `top`, `right`, `bottom`, `left`,
  `inside_h` and `inside_v`, or the groups `all`, `outside` and `inside`.
- A row takes `repeat_header`, `cant_split` and `height`.
- A cell takes `width`, `colspan`, `rowspan`, `fill`, `alignment`,
  `vertical_alignment`, `margin` and `borders`.

## One look for every table

A house table style is declared once with `#set table(...)`, and then applies to
Markdown tables as well:

```mote
#set table(
  width = inch(6.5),
  cell = { margin = { vertical = pt(6), horizontal = pt(10) } },
  borders = { all = { style = "none" }, inside_h = { width = pt(0.5), color = "#d5dbe8" } }
)

| Item | Cost |
| --- | ---: |
| Survey | 1,200 |
| Analysis | 800 |
```

## Merged cells and row heights

A cell spans columns with `colspan` and rows with `rowspan`. A row takes a
`height`, and a cell a `vertical_alignment`.

```mote
#table(width = inch(5), borders = { all = { width = pt(0.5), color = "#94a3b8" } },
       cell = { margin = { vertical = pt(4), horizontal = pt(8) } })[
  #row[#cell(rowspan = 2, vertical_alignment = "center", fill = "#f1f5f9")[**North**] #cell[First half] #cell(alignment = "right")[2.0]]
  #row[#cell[Second half] #cell(alignment = "right")[2.2]]
  #row(height = pt(30))[#cell(colspan = 2, vertical_alignment = "bottom")[Total] #cell(alignment = "right", vertical_alignment = "bottom")[**4.2**]]
]
```

## Content in cells

A cell holds block content, so a list, several paragraphs or an image can stand
in a cell.

```mote
#table(width = inch(5.5), borders = { all = { width = pt(0.5), color = "#cbd5e1" } },
       cell = { margin = { all = pt(6) } })[
  #row(repeat_header = true)[#cell[**Stage**] #cell[**Tasks**]]
  #row[
    #cell[Design]
    #cell[
      - Interview users.
      - Draw the screens.
    ]
  ]
  #row[
    #cell[Build]
    #cell[#image("photo.png", width = inch(1))]
  ]
]
```

## Rows from data

A loop generates rows where the table accepts them, so a table follows its data.

```mote
#let(sales = json("sales.json"))

#table(width = inch(4), borders = { all = { style = "none" }, inside_h = { width = pt(0.5), color = "#cbd5e1" } })[
  #row(repeat_header = true)[#cell[**Region**] #cell(alignment = "right")[**Revenue**]]
  #for region in sales.regions {#row[#cell[#region.name] #cell(alignment = "right")[#region.revenue]]}
]
```

## Reference

- [Lists](../agents/references/lists.md) and
  [tables](../agents/references/tables.md) in the agent skill.
- [Lists](../language/lists.md) and
  [tables](../language/tables.md) in the language reference.

---

Previous: [Quotations, code and definitions](blocks.md) · Next: [Images and figures](images-and-figures.md) · Index of every page: [llms.txt](../llms.txt)
