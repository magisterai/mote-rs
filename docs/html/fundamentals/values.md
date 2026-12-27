# Values

> Strings, numbers, lengths, colors, objects and arrays, and the helpers that construct them.

An argument takes a **value**. The kinds of value are few, and the same few
appear in every directive.

## Strings, numbers and booleans

A **string** is quoted with double or single quotes, as in `"center"` or
`'Acme'`. The escapes `\n`, `\t`, `\"`, `\'` and `\\` have their usual meaning
inside a string.

A **number** is written in decimal, with an optional minus sign: `3`, `12.5`,
`-2`. A number begins with a digit, so a half is `0.5` and never `.5`.

The words `true` and `false` are **booleans**, and `nil` stands for the absence of
a value. They are distinct from the strings `"true"` and `"false"`.

## Lengths

A **length** is a number with a unit, constructed by a helper: `pt(12)`,
`inch(1)`, `cm(2.5)` and `mm(5)`. A helper inside an argument is written without
`#`.

```mote
#paragraph(indent = { left = cm(1) }, spacing = { after = pt(10) })[An indented paragraph.]
```

> [!NOTE]
> A number without a unit is an error where a length is expected, and the message names
> the argument. Zero needs none, and the size of text counts points, so that
> `size = 12` and `size = pt(12)` are the same.

## Colors

A **color** is a hexadecimal string: `"#2563eb"`. The helper `color("#2563eb")`
constructs the same value explicitly, which is useful when a color is bound to a
name and reused.

## Objects and arrays

Braces enclose both kinds of collection. An **object** has named fields, and an
**array** has values in order:

```mote
#let(
  margins = { top = inch(1), bottom = inch(1), left = inch(1.2), right = inch(1.2) },
  quarters = { "Q1", "Q2", "Q3", "Q4" }
)
#let(last = quarters.3)

#document(margin = margins)

The last quarter of the year is #last.
```

An object groups related settings, such as the four margins above. Fields can
nest, as in `spacing = { line = { rule = "multiple", value = 1.15 } }`. An array
member is read by its index, counted from zero, in an expression such as
`quarters.3`; the inserted form `#quarters.3` is not an index, so a member is
first bound to a name.

## Bindings

The `#let` declaration gives a value a name, and `#name` inserts it into content.
A dotted path such as `#report.quarter` reads a field of an object.

```mote
#let(report = { quarter = "Q3", total = 1234.5 })

The #report.quarter total was #format_money(report.total).
```

A binding made inside a directive body ends with that body. Bindings, data files
and loops are developed in [Data, loops and conditions](../guides/data.md).

## Helpers

A **helper** is a function that returns a value. Besides the length and color
helpers, the most common are:

| Helper | Result |
| --- | --- |
| `json("data.json")` | The contents of a JSON file, as objects and arrays. |
| `csv("data.csv")` | The records of a CSV file, as an array of objects. |
| `format_number(1234.5, 1, grouping = true)` | `1,234.5` |
| `format_money(1234.5)` | `$1,234.50` |
| `date("2026-11-04")` | A date, for the date helpers. |
| `upper("text")`, `lower("TEXT")` | The text in another case. |

Arithmetic and comparison, such as `total * 1.2`, are not helpers: they are Lua
expressions, enabled by the `--lua` option and described in
[Lua](../guides/lua.md).

---

Previous: [Markdown and directives](markdown.md) · Next: [Styles and defaults](styles.md) · Index of every page: [llms.txt](../llms.txt)
