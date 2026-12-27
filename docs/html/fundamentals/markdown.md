# Markdown and directives

> Every Markdown form is lowered to a directive, so that the two spellings produce the same element and can be mixed freely.

Markdown is not a separate language alongside the directives. Each Markdown form is
**lowered** to a directive when the source is read: `**text**` becomes
`#strong[text]`, and a pipe table becomes `#table` with its rows and cells. The
document model holds the same element either way, so that styles, defaults and
every output treat the two spellings alike.

## The same document, twice

The first source is plain Markdown.

```mote
## Results

Revenue rose by **12%**, _ahead_ of the plan.

> The sample is small.

See [the survey](https://example.com).
```

The second source writes out the directives that the first is lowered to. Both
compile to the same document model, and so to the same pages.

```mote
#heading(level = 2)[Results]

#paragraph[Revenue rose by #strong[12%], #emphasis[ahead] of the plan.]

#blockquote[The sample is small.]

#paragraph[See #link("https://example.com")[the survey].]
```

The command `mote source.mote` prints the model, and shows the lowered form of
any source.

## Inline forms

| Markdown | Directive |
| --- | --- |
| `**strong**` or `__strong__` | `#strong[strong]` |
| `*emphasis*` or `_emphasis_` | `#emphasis[emphasis]` |
| `~~struck~~` | `#strike[struck]` |
| `` `code` `` | `#code[code]` |
| `[text](https://example.com)` | `#link("https://example.com")[text]` |
| `$x^2$` | `#math("x^2")` |
| `text[^note]` with `[^note]: Body.` | `text#footnote[Body.]` |

## Block forms

| Markdown | Directive |
| --- | --- |
| Text between blank lines | `#paragraph[...]` |
| `## Title` | `#heading(level = 2)[Title]` |
| `- item` | `#list[#item[item]]` |
| `1. item` | `#ordered_list[#item[item]]` |
| `- [x] item` | `#list[#item(checked = true)[item]]` |
| `> quoted` | `#blockquote[quoted]` |
| `![alt](photo.png)` | `#image("photo.png", alt = "alt")` |
| `---` | `#divider()` |
| `+++` | `#break()`, a new page |
| A fenced code block | `#raw("...", language = "text", preserve_space = true)` |
| A pipe table | `#table[#row[#cell[...]]]` |

The line `+++` is the one form in the table that Markdown itself does not know. It stands
alone on its line, as `---` does.

## Lists

A Markdown list and its directive form produce the same list. The directive form
is longer, and is the one that accepts formatting.

```mote
- Prepare the report.
- Share the report.
```

```mote
#list[
  #item[Prepare the report.]
  #item[Share the report.]
]
```

## Tables

A pipe table is lowered to rows and cells. The header row becomes a row with
`repeat_header = true` whose cells are strong, and a colon in the delimiter line
becomes the `alignment` of each cell of its column.

```mote
| Region | Revenue |
| :--- | ---: |
| North | 4.2 |
```

```mote
#table[
  #row(repeat_header = true)[#cell[#strong[Region]] #cell(alignment = "right")[#strong[Revenue]]]
  #row[#cell[North] #cell(alignment = "right")[4.2]]
]
```

## What the model also records

The lowered element is the same, but the model keeps three details of the Markdown spelling:

- A heading and a list item record the `marker` that wrote them, such as `#` or
  `-`.
- A footnote written `[^name]` records its name as its `id`.
- A Markdown list item holds its text directly, while the body of `#item` is
  block content, so its text is a paragraph within the item. The two are laid
  out alike.

## Why it matters

- **Defaults reach Markdown.** `#set paragraph(...)` and `#set table(...)` apply
  to a paragraph or a table however it was written, because both are the same
  element.
- **Styles reach Markdown.** A `# Title` takes the style `Heading1` exactly as
  `#heading(level = 1)` does.
- **A passage can be upgraded in place.** When one table needs a merged cell, or
  one paragraph a border, only that passage is rewritten as a directive, and the rest of the source stays Markdown.

```mote
#set paragraph(alignment = "center")

A Markdown paragraph, centred by the default.

#paragraph(alignment = "left")[A directive paragraph, which overrides it.]
```

## Where Markdown stops

Markdown has no spelling for an argument. Anything that needs one, such as a
colour, a width, a merged cell, a caption, a chart or a position, is written as
a directive. The reverse is never a problem: anything Markdown can say, a directive can say too.

---

Previous: [Writing a source](sources.md) · Next: [Values](values.md) · Index of every page: [llms.txt](../llms.txt)
