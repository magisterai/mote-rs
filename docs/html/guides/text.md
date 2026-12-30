# Text and paragraphs

> Paragraph alignment and spacing, inline formatting, breaks and tabs, and the fonts that set the text.

The text of a document is written as Markdown. Use the `#paragraph`, `#heading` and `#span` directives when a passage needs its own formatting.

## Paragraphs

A blank line separates two paragraphs, and a single line ending within a
paragraph is a space. The `#paragraph` directive writes a paragraph with
formatting:

```mote
#paragraph(
  alignment = "justify",
  spacing = { before = pt(6), after = pt(12), line = { rule = "multiple", value = 1.15 } },
  indent = { left = pt(18), first_line = pt(12) }
)[The year closed with revenue above forecast in every region, and with costs
held at the level of the previous year.]
```

- `alignment` is `left`, `center`, `right` or `justify`.
- `spacing` gives `before` and `after`, the space outside the paragraph, and
  `line`, either an exact length or an object whose `rule` is `multiple`,
  `exact` or `at_least`.
- `indent` gives `left`, `right`, `first_line` and `hanging`.

## A boxed paragraph

The `fill` argument shades a paragraph, and `border` rules it. Consecutive
paragraphs with the same border share one box.

```mote
#paragraph(
  fill = "#eef4ff",
  border = { all = { width = pt(1), color = "#2563eb", space = pt(8) } }
)[The survey found no planet larger than Neptune within the habitable zone.]
```

## Headings

A Markdown heading has one to six `#` marks. The `#heading` directive writes the
same heading with formatting, and accepts the arguments of a paragraph.

```mote
# Annual report

#heading(level = 2, alignment = "center")[A year of growth]
```

The heading levels take the styles `Heading1` to `Heading6`, which a document
usually declares once, as shown in [Styles and defaults](../fundamentals/styles.md).

## Inline formatting

The Markdown forms are `**strong**`, `*emphasis*` or `_emphasis_`, `~~struck~~`
and `` `code` ``. They may be nested, as in `*a **strong** word*`. The `#span` directive applies any combination of character
formatting, and further directives name one formatting each.

```mote
Revenue reached #span(bold = true, color = "#15803d")[$4.2 million], or
#span(size = pt(14))[12% above] the plan. Water is H#subscript[2]O, the area is
3 m#superscript[2], and #underline(style = "double")[this] is underlined,
#highlight(fill = "#fef08a")[this] highlighted, and #small_caps[this] in small
capitals.
```

The `#span` arguments are `font`, `size`, `color`, `highlight`, `bold`,
`italic`, `underline`, `small_caps`, `strike` and `double_strike`. An explicit
`false` turns off formatting inherited from a style.

A span can also change the letters that it shows, set them apart, let what lies behind
them through and give them a shadow:

```mote
#span(capitalization = "upper", letter_spacing = pt(1.5))[Section one]

#span(size = pt(26), color = "#1d4ed8", shadow = { blur = pt(4), distance = pt(2), angle = 45, opacity = 40 })[A title with a shadow]

#span(size = pt(26), opacity = 40)[Faint]
```

`capitalization` is `"upper"`, `"lower"`, `"words"` for a capital at each word, or
`"default"`. The same arguments stand in the `run` of a style and in the `text` of a box
or a shape. A shadow makes a line of a document higher by what it reaches above and
below the letters, as it does in Word.

## Breaks and tabs

`#line_break()` begins a new line within a paragraph, and `#tab()` advances to the
next tab stop. The stops stand half an inch apart, or as far as
`#document(default_tab = inch(1))` states. The `tabs` argument sets those of a paragraph:

```mote
#paragraph(tabs = { { position = inch(6), alignment = "right", leader = "dot" } })[Introduction#tab()1]
#paragraph[First line#line_break()Second line]
```

A line of three plus signs, `+++`, begins a new page, as `#break()` does.

## Fonts

A font is named by its typeface, in a style or a span. The Word file names the
typeface and Word supplies it. For PDF and PNG, Mote measures and draws the font
itself, so a `#font` declaration can supply its files:

```mote
#font(name = "Body", latin = "Source Serif 4", files = { regular = "fonts/SourceSerif4-Regular.ttf" })
#style "Normal" (run = { font = "Body", size = pt(11) })

Text set in Source Serif 4.
```

The `name` is the alias that styles use; `latin`, `east_asian` and
`complex_script` give the typeface for each script; and `files` gives
`regular`, `bold`, `italic` and `bold_italic` paths, relative to the source.
A face that is neither declared nor installed is substituted in PDF and PNG,
with a warning.

## Underline, strike and highlight

Each kind of decoration has a directive, and the `#span` arguments of the same
names combine them. An underline takes a `style`, such as `single`, `double`,
`dotted`, `dashed` or `wave`.

```mote
A #underline[single] and a #underline(style = "wave")[wavy] underline,
#strike[struck] text, a #highlight(fill = "#bbf7d0")[green highlight], and
#span(bold = true, italic = true, underline = true, color = "#b91c1c")[all at once].
```

## Keeping text together

Four booleans govern where a page can break. They belong to a paragraph, a
heading or a style, and a heading style usually sets `keep_with_next`.

| Argument | Effect |
| --- | --- |
| `keep_with_next` | The block stays on the page of the block after it. |
| `keep_together` | The lines of the paragraph are not divided between pages. |
| `page_break_before` | The block begins a new page. |
| `widow_control` | A single first or last line is not left alone on a page. |

```mote source
#style "Heading2" extends "Normal" (run = { size = pt(15), bold = true }, paragraph = { keep_with_next = true })

#paragraph(keep_together = true)[A paragraph that is never divided between two pages.]
```

## A line with dots

A right-aligned tab stop with a dot leader sets a line of a price list. The tab
stops of a paragraph are given once, in a style, and each line then uses `#tab()`.
A [table of contents](notes-and-references.md#table-of-contents) needs no such style.

```mote
#style "Price" extends "Normal" (paragraph = { tabs = { { position = inch(5), alignment = "right", leader = "dot" } } })

#paragraph "Price"[Coffee#tab()3.20]
#paragraph "Price"[Tea#tab()2.80]
```

## Reference

- [Text and paragraphs](../agents/references/text.md) and
  [styles and fonts](../agents/references/styles-and-fonts.md) in the
  agent skill.
- [Basic content](../language/basic-content.md),
  [inline text](../language/inline-text.md),
  [spans](../language/spans.md) and
  [formatting attributes](../language/formatting-attributes.md) in the
  language reference.

---

Previous: [Outputs and review](../fundamentals/outputs.md) · Next: [Quotations, code and definitions](blocks.md) · Index of every page: [llms.txt](../llms.txt)
