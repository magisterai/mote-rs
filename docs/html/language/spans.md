# Spans

> General inline formatting, normalization, and nested intent.

A **span** is an inline group with optional text formatting. It introduces no
bold or italic intent by itself. `span` takes exactly one inline body, which may
be empty, and no positional arguments. It can nest inside paragraphs, headings,
other spans, strong text, emphasis, and evaluated code. Block children are invalid.
At document level it belongs to an implicit paragraph. It adds no spaces or text
of its own and follows the existing flow and preserved-whitespace rules.

## Attributes

The shared values and `properties` precedence from the preceding chapter apply.
Outer `style` and `font` arguments require strings. Values supplied through
`properties` bypass those outer checks and remain unchanged; size, colors, and
booleans still normalize after merging. Extra attributes remain in the model
without implying formatting support.

| Attribute | Meaning and value |
| --- | --- |
| `style` | Character-style reference string. |
| `font` | Typeface name or font alias string. |
| `size` | Non-negative length; unit-bearing strings normalize to typed lengths. |
| `color` | Text color; normalize a hexadecimal string or typed color. |
| `highlight` | Background color behind text; the same color rules. |
| `bold`, `italic` | Boolean requests for the corresponding text appearance. |
| `underline` | Boolean request for an underline. |
| `small_caps` | Boolean request to display lowercase letters as small capitals. |
| `capitalization` | `"default"`, `"upper"`, `"lower"` or `"words"`; see [below](#capitals-spacing-opacity-and-shadow). |
| `letter_spacing` | Length after each letter beside its width, which may be negative. |
| `opacity` | Percentage from 0 to 100. |
| `shadow` | Shadow of the letters, with the fields of a [shape](drawings.md#appearance). |
| `strike`, `double_strike` | Boolean requests for single and double strikethrough. |
| `properties` | Attribute object whose entries override outer arguments. |

Boolean strings normalize under the shared rules. Omission is unspecified;
explicit false requests that formatting be disabled. Font size and colors
normalize on `span`; this differs from the authored-value retention on `strong`,
`emphasis`, and `code`. Each directive retains its documented value contract.

```mote
#paragraph[Amount: #span(size = "12pt", color = "#369", bold = true)[42].]
```

The paragraph contains “Amount: 42.” Its span records a 12-point size, the color
`#336699`, and explicit bold formatting. No formatting is copied into the text
node or surrounding content during evaluation.

```mote
#span[]
```

This creates an empty span inside an implicit paragraph, with no attributes.

`preserve_space` retains its supplied value. Boolean true or text equal to `true`
after trimming surrounding whitespace preserves DOCX line-edge whitespace.
It does not expand span tabs or change native layout.

## Capitals, spacing, opacity and shadow

`capitalization` states how letters are shown, whatever the source has. `"upper"` shows
capitals throughout, `"lower"` small letters, and `"words"` a capital at the beginning of
each word, whose other letters stay. `"default"` ends what is inherited. Each letter
stands for one, so that `ß` remains. Word and PowerPoint have a setting for capitals
throughout, and their files keep the letters of the source; the other two are written
as they are shown.

`letter_spacing` follows every letter, the last one too. Word counts it in twentieths of
a point.

`opacity` applies to the text, its lines and its shadow. `shadow` has `color`, `blur`,
`distance`, `angle` and `opacity`. Office scales the shadow of a text by its size; DOCX
and PPTX undo this, so that the stated distances hold.

Word counts a shadow among the letters. In a document, a line whose spacing is not exact
is therefore higher by what the shadow reaches above and below them, in every output. On
a slide it is not.

These four belong to spans, to the `run` of a [style](styles-and-fonts.md) and to the
`text` of a box or a shape. A paragraph takes them from its style alone.

```mote
#span(capitalization = "upper", letter_spacing = pt(1.5))[Section one]

#span(size = pt(28), shadow = { blur = pt(4), distance = pt(2), angle = 45, opacity = 40 })[A title]
```

## Nesting and precedence

Evaluation retains each span's own attributes and child structure. Resolving
formatting later starts with inherited text properties, applies a named style,
then applies direct span attributes. An inner explicit false overrides an
inherited true; an omitted value inherits. A child's overrides do not affect its
siblings. The next chapter defines named declarations and this resolution step.

```mote
#span(bold = true)[First #span(bold = false, italic = true)[second] third]
```

The inner span requests italic text with bold disabled. “First” and “third” keep
the outer bold request. The evaluated model retains two spans rather than
flattening them into separately styled text nodes.

## Invalid uses

A span requires a content body:

```mote
#span(color = "#369")
```

Its body cannot contain blocks:

```mote
#span[#paragraph[Block]]
```

Its underline control is a boolean; named underline styles belong to a separate
directive:

```mote
#span(underline = "wave")[Text]
```

Continue with [Styles and fonts](styles-and-fonts.md). Output support is tracked
separately in the [span checklist](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/span.md).

---

Previous: [Formatting attributes](formatting-attributes.md) · Next: [Styles and fonts](styles-and-fonts.md) · Index of every page: [llms.txt](../llms.txt)
