# Lua and functions

> Arithmetic, comparison and string formatting in Lua expressions, and functions that return text, data or content.

Lua 5.1 supplies what Mote's own values do not: arithmetic, comparison, string
formatting and functions. Lua is disabled unless it is enabled, with `--lua` on
the command line or `enable_lua` in the library.

```sh
mote --lua --format docx -o report.docx report.mote
```

## Expressions

With Lua enabled, an argument or a binding can be a Lua expression.

```mote lua
#let(sales = json("sales.json"), north = sales.regions[1].revenue, south = sales.regions[2].revenue)
#let(total = north + south, share = string.format("%.1f", north / total * 100))

Total revenue was #total million, of which North earned #share%.
#if(north > south)[North earned the larger part.]
```

- The operators are `+`, `-`, `*`, `/`, `..`, `==`, `~=`, `<`, `>`, `and`, `or`
  and `not`.
- An index in square brackets counts from one, as Lua does: `sales.regions[1]` is
  the first region.
- An expression is bound with `#let` and then inserted; it is not written inline
  in text.

## Functions

A `#function` definition holds Lua statements and ends with `end`. The result is
inserted where the function is called, and a final parameter named `body`
receives the bracketed content of the call.

```mote lua
#function percent(part, whole)
  return string.format("%.1f%%", part / whole * 100)
end
#function callout(title, body)
  return {document.strong(title), ": ", body}
end

North earned #percent(62, 109) of revenue.

#paragraph[#callout("Note")[Figures are unaudited.]]
```

A function can return text, a number, a value, or content built with the
`document` constructors such as `document.paragraph` and `document.table`.

![Two paragraphs computed by a Lua function from monthly data.](../assets/images/lua-1.png)

## Data from functions

A function can return an array or an object, which a binding holds for a loop, a
table or a chart.

```mote lua
#function column(rows, name)
  local values = {}
  for index, row in ipairs(rows) do values[index] = row[name] end
  return values
end
#let(rows = csv("sales.csv"))
#let(regions = column(rows, "region"), revenue = column(rows, "revenue"))

#chart(kind = "bar", title = "Revenue", data = { categories = regions, values = revenue })
```

## The sandbox

The Lua of a source runs in a sandbox. The `string` and `math` libraries and the
basic functions are available; `os`, `io`, `require`, `load` and the pattern
functions of `string` are not. A compilation can spend ten seconds in Lua, which
`--lua-timeout` changes, and allocate 256 MiB.

## Reference

- [Lua](../agents/references/lua.md) in the agent skill.
- [Lua expressions](../language/lua-expressions.md),
  [functions](../language/functions.md) and
  [document constructors](../language/document-constructors.md) in the
  language reference.

---

Previous: [Data, loops and conditions](data.md) · Next: [Shapes and diagrams](shapes.md) · Index of every page: [llms.txt](../llms.txt)
