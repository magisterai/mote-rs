# Document configuration

> Document-wide page geometry, margins, equal-width columns, text defaults and model inspection.

## A declaration without content

`document` sets document-wide properties. It accepts named arguments and no body,
returns no visible content, and does not split the content into sections. Put it
near the start so the page setup is easy to find. It also takes effect when called
later or inside an evaluated body, as with font and style declarations. Between two
lines of text it ends the paragraph above it, and the line below begins another, as
it does for `metadata`, `font`, `style`, `layout`, and `set`.

`page` and `margin` are property objects. Omitted values remain omitted in the
model. Repeated declarations merge their fields: a later field replaces the same
field, while other earlier fields survive. This does not change earlier text.

## Body

`body` is a boolean, and true where it is omitted. Text flows through the pages of
a document with a body, and makes as many of them as it needs. A document without
one consists of [pages on which each thing stands where it is put](https://github.com/magisterai/mote-rs/blob/master/docs/specification/pages.md), such
as the slides of a presentation or a diagram. A section may state its own `body`.

```mote
#document(body = false)
```

## Page size and orientation

`page.size` names a paper size. The supported names are `letter` (also
`us_letter`), `legal` (`us_legal`), `tabloid` (`ledger`), `a3`, `a4`, and `a5`, and
for screens `16:9` (`wide`, `widescreen`) and `4:3` (`standard`), of 960 by 540 and
720 by 540 points.
Size names are case-insensitive when selecting paper. The original value remains
in the model. An omitted or unrecognized size uses Letter dimensions unless
explicit dimensions are supplied.

`page.width` and `page.height` accept the non-negative length forms already
defined in [Formatting attributes](formatting-attributes.md). Either overrides
the corresponding dimension of the named size. `page.orientation` is exactly
`"portrait"` or `"landscape"`. Landscape swaps the dimensions when height exceeds
width; portrait does not swap explicit dimensions.

```mote
#document(page = { size = "a4", orientation = "landscape" })

#paragraph[A landscape page.]
```

## Margins

`margin.top`, `right`, `bottom`, and `left` give the body margins.
`margin.header` and `margin.footer` give distances from the page edges to the
header and footer areas; they do not create header or footer content. A page without a
header begins its text at `margin.top`, even where that is less than `margin.header`.
`margin.gutter` reserves a binding margin. Each accepts a non-negative length,
including zero. A number without a unit is an error, except zero.

```mote
#document(page = { width = inch(6), height = inch(9) }, margin = { top = inch(1), bottom = inch(1), left = cm(2), right = cm(2) })
#document(margin = { left = cm(3), gutter = pt(6) })

#paragraph[The later declaration changes the left margin and adds a gutter.]
```

The model retains authored arguments under `document`. A repeated argument
replaces its previous authored value there. The normalized `page` and `margin`
objects contain merged geometry; length strings normalize there, while the raw
argument remains unchanged. The implicit section uses that merged geometry.

Extra page fields and document arguments remain metadata, without an implied
formatting effect. Extra margin fields must still be valid lengths. A declaration's
`properties` argument is retained as an ordinary argument, not flattened.
Arguments named `default_*` or `language` are additionally retained in `defaults`;
only the defaults defined below have an effective formatting mapping. DOCX passes over a
property without a Word mapping and reports a warning that names the property.

## Invalid uses

A body is invalid because `document` configures the document rather than creating
content:

```mote
#document()[Text]
```

Flat geometry aliases are invalid; use the nested property objects:

```mote
#document(page_size = "a4")
```

Unknown orientation values are invalid:

```mote
#document(page = { orientation = "sideways" })
```

Negative margins are invalid:

```mote
#document(margin = { top = pt(-1) })
```

Explicit sections and header/footer content will be defined separately. These declarations establish geometry, not pagination or a
claim of visual conformance.

## Equal-width columns

`columns` is a document property object. `count` is a positive integer or an
integer string within the signed 64-bit range. Integer strings retain their exact
count without passing through floating-point conversion. `gap` is a non-negative length between columns. `separator` is a boolean requesting a vertical line between columns.
Booleans use the normalization rules in Formatting attributes. `widths` is a list
with a length for each column, and gives their number where `count` is omitted.

Repeated calls merge column fields just like page and margin fields. The model
retains the authored count in `columns.properties` and exposes its parsed number
as `columns.count`. JSON omits the derived `separator` when false, but preserves
an explicit false in the properties. Omitted fields stay omitted.

```mote
#document(columns = { count = 2, gap = pt(18), separator = true })

#paragraph[Text flows through two equal-width columns.]
```

Without `count` and `widths`, gap and separator remain model configuration without a
column layout. An omitted gap selects the half inch of Word. No output supports
`widths` yet: every column has an equal share of the width, and each output warns.

```mote
#document(columns = { widths = { cm(5), cm(10) } })
```

Column configuration itself introduces no break or section boundary.

## Document text defaults

`default_font`, `default_size`, `default_tab`, and `language` provide inherited text defaults.
They are document-wide, and later declarations replace the same argument. They
remain in both the authored `document` object and the `defaults` object. Unlike
page geometry, these arguments are retained without value normalization, apart from
`default_tab`.

`default_font` is a literal typeface string or a declared font alias, using the
font rules from [Styles and fonts](styles-and-fonts.md). Omission or an empty
string selects Helvetica. A declared alias supplies its script mappings; when
it has no Latin mapping, the document default adds Helvetica for Latin while
retaining its other script mappings. The implicit `mono` alias selects Courier
New unless explicitly declared.

`default_size` accepts a number in points, a numeric string, a point string such
as `"12pt"`, or a typed length from the length helpers. Omission selects 11 points.
Output rounds to half-points; the result must be positive. Typed point lengths
round directly to half-points. Point strings and other typed lengths first round
to twips, then half-points. Other unit strings are not accepted for DOCX default
sizes; use the corresponding helper. Invalid values remain inspectable in JSON
but fail DOCX emission.

`default_tab` is the distance between the usual tab stops, a positive length. Omission
selects half an inch. A tab leads to the next stop that its paragraph or its style states,
and beyond the last of them to the next multiple of this distance from the edge of the
text.

`language` is a string language tag for the default text, such as `"en-GB"`. A screen
reader pronounces the text by it.
Omission or an empty string leaves it unset. It does not translate text or select
font files. Language tags are retained rather than validated against a registry.

```mote
#font(name = "body", latin = "Aptos", east_asian = "Yu Gothic", complex_script = "Arial")
#document(default_font = "body", default_size = pt(12), default_tab = inch(1), language = "en-GB")

#paragraph[Default text and #span(size = pt(14))[a direct size override].]
```

Defaults are not copied into each content node. Explicit styles and direct
formatting keep their own properties, which override inherited defaults in Word.
Built-in headings, code, and quotes retain the sizes and other properties supplied
by their styles. The explicit `StyleResolver` API still resolves authored styles;
it does not synthesize document or output defaults. Font measurement and native
layout remain separate capabilities.

---

Previous: [Styles and fonts](styles-and-fonts.md) · Next: [Flow breaks](flow-breaks.md) · Index of every page: [llms.txt](../llms.txt)
