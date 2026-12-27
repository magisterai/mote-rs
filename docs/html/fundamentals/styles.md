# Styles and defaults

> Named styles, their inheritance, and defaults that apply to every following element of a kind.

Formatting is best declared once, not repeated on every element. A
source that declares its typography at the top is shorter, and a change of
typeface or spacing is a change to one line.

## Named styles

A **style** is a named set of formatting, declared with `#style "Name"`. The
`run` object gives character formatting, and the `paragraph` object gives
paragraph formatting. A style that `extends` another inherits its formatting and
overrides only the fields that it gives.

```mote
#style "Normal" (run = { font = "Helvetica", size = pt(11), color = "#1f2633" })
#style "Heading1" extends "Normal" (
  run = { size = pt(24), bold = true, color = "#14213d" },
  paragraph = { spacing = { before = pt(0), after = pt(12) } }
)
#style "Lead" extends "Normal" (run = { size = pt(14), italic = true, color = "#c2581d" })

# Observing run

#paragraph "Lead"[One clear signal.]

An ordinary paragraph takes the style Normal.
```

Certain names are built in. The style `Normal` underlies every paragraph,
`Heading1` to `Heading6` format the heading levels, and `Caption` formats
captions; a declaration of one of these names sets its formatting. Every style
becomes a named style in the Word document, so that the recipient can restyle
the whole document in Word.

The styles are those of every page. On a slide, a cover or a diagram, the font, the
size and the color of `Normal` reach the lists, the headings and the labels of charts
as well, so that a dark `background` needs a light color there and nothing more:

```mote
#document(body = false, page = { width = inch(6), height = inch(2.6) }, margin = { top = inch(0.4), bottom = inch(0.3), left = inch(0.5), right = inch(0.5) }, background = "#0b1226")
#style "Normal" (run = { size = pt(16), color = "#e8ecf6" })

# Observing run

- Nine transits recorded.
```

## Character styles

A **character style** formats a run of text within a paragraph. It is declared
with `type = "character"` and applied to a `#span`:

```mote
#style "Brand" (type = "character", run = { bold = true, color = "#14213d" })

The survey is run by #span "Brand"[Meridian].
```

## Defaults for every element of a kind

The `#set` directive gives properties to every following element of one kind,
including elements written in Markdown. A paragraph written as plain text, a
table written with pipes and a heading written with `#` all receive the defaults.

```mote
#set paragraph(spacing = { after = pt(10) })
#set table(
  cell = { margin = { vertical = pt(6), horizontal = pt(10) } },
  borders = { all = { style = "none" }, inside_h = { width = pt(0.5), color = "#d5dbe8" } }
)

Every paragraph is followed by ten points.

| Target | Status |
| --- | --- |
| MTS-0412 b | Candidate |
```

Defaults apply from the point at which they are declared. A default declared
inside a body ends with that body, and an argument written on an element
overrides the default; nested objects merge field by field.

## Which formatting wins

The formatting of an element is resolved from the most general to the most
particular:

1. The document defaults of `#document`, such as `default_font`.
2. The named style of the element, with everything it inherits.
3. The defaults of `#set` in scope.
4. The arguments written on the element itself.

A later entry overrides an earlier one field by field, so that a span that sets
only `bold = true` keeps the font and size of its paragraph.

## Keeping defaults separate from the text

Declarations can live in a separate file. A source that begins with
`#import("house-style")` applies the styles, fonts and defaults of
`house-style.mote` beside it, and inserts none of its text. The same file can
instead be placed before a Markdown file on the command line, which leaves the
Markdown itself untouched:

```sh
cat house-style.mote notes.md | mote --format docx -o notes.docx -
```

The [styles and fonts](../guides/text.md#fonts) of the text guide describe font
declarations and font files.

---

Previous: [Values](values.md) · Next: [Outputs and review](outputs.md) · Index of every page: [llms.txt](../llms.txt)
