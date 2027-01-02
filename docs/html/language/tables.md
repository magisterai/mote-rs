# Tables

> Row and cell structure, sizing, merges, borders and Markdown tables.

[Specification](index.md) · [Table checklist](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/table.md) ·
[Row checklist](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/row.md) · [Cell checklist](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/cell.md)

A table contains rows; each row contains cells. These directives each require
exactly one body and accept named arguments. A table body contains only rows and
separating whitespace; a row body contains only cells and separating whitespace.
Empty tables and rows are accepted with a warning. A cell body accepts block
content, including ordinary text, which becomes a paragraph.

```mote
#table[
  #row(repeat_header = true)[#cell[Name] #cell[Amount]]
  #row[#cell[Subscriptions] #cell[120]]
]
```

This produces a block `table` with two `row` children, each containing two
`cell` children. Rows and cells have the `table_part` category in JSON. Each cell
contains one paragraph. Only the first row has `repeat_header = true`.

`width` and `cell_spacing` on a table are nonnegative lengths. `indent` is the distance
of the table from the left edge of the text, and a negative one lets the table begin to
the left of it, as in `#table(indent = pt(-40))`. A centred table or one on the right
disregards its indent.
`layout` accepts auto, autofit or fixed. In document layout a column of a table that
is not fixed is never narrower than its longest word and the margins of the cell.
The other columns then give what the `width` of the table does not allow for, each in
proportion to what it has beyond its own longest word; columns that do not fill the
stated `width` grow in proportion. A table that cannot hold its longest words grows
to the width of the text, and divides words only if that does not suffice. If only
some columns state a width, the others take what these leave of the `width` of the
table, each in proportion to its longest line, or that line itself if the table
states no width. So does every column where none states a width. A cell of several
columns that states its width decides the column that the others leave open. A column that states a width gives way only once the others are as
narrow as their longest words. A fixed
table, and any table on a slide, keeps the stated widths. `alignment` accepts left, center, right,
or justify; justify uses left table placement. `wrap = "square"` lets the
[text run about](drawings.md#text-about-an-object) a table at that side of its column, or at the
`position` that it states; such a table is never divided between pages. `style` names a table style as
defined in [Styles and fonts](styles-and-fonts.md). A table's `cell` object
supplies defaults for margin, fill, alignment, vertical_alignment,
text_direction, no_wrap and borders. Individual cells override those defaults.
Use `cell.margin`; `cell_padding` is rejected.

Rows accept boolean `repeat_header` and `cant_split`, a nonnegative `height`,
and `height_rule` of auto, at_least or exact. Repeated headers are the consecutive
leading header rows. Exact heights may clip content; at_least permits expansion.
A warning names a row whose exact height cuts off its content in native output.
Ordinary rows may split across pages unless `cant_split` applies. The space after the
last paragraph before the split stays on its page, and the next page takes what the
space before the following paragraph has beyond it. In document layout a row whose first
cell begins with a paragraph of `keep_with_next` stays with the next row, and the last row
with the paragraph after the table.

Cells accept nonnegative `width`, positive integer `colspan` and `rowspan`, and
hexadecimal `fill`. `opacity` is that of the fill, a percentage from 0 to 100, and a fill
that takes the place of another is opaque unless it states one. Word has none, so that
DOCX mixes the fill with white and says so. Spans occupy logical grid columns and rows; following cells
use the next available column. `alignment` selects left, center, right or justify
text. `vertical_alignment` accepts top, center, middle or bottom; middle
normalizes to center. `margin` has top, right, bottom and left lengths; the older
name `padding` is rejected. Margin shorthands apply in order: `all`, then
`vertical`/`horizontal`, then individual edges. In document layout all cells of a row
have the largest top and the largest bottom margin among them. `no_wrap` is boolean. `text_direction` accepts ltr,
rtl, tb_rl or bt_lr. `style` supplies a named style for native cell formatting and applicable table-style
regions. In presentation layout, an explicit cell alignment takes precedence
over table-style paragraph alignment; an explicit paragraph alignment inside
the cell takes precedence over the cell. DOCX applies table text defaults without adding a paragraph-style
reference solely from this cell attribute.

In document layout a cell takes each property from the cell itself, else from
the `cell` attribute of its table, else from a first-row or last-row region or a
row band of the table style, else from what the style gives every cell. The
last row takes precedence over the band on which it lies. A `margin` is resolved
side by side in that order, except that the margin of a region takes precedence
over the margin of the table; a side that nothing states is 4 points above and
below and 6 points at the sides. The `vertical_alignment` that the style gives
every cell takes precedence over that of a region. A table takes its `width`
and its `alignment` from its style unless it states them; the `alignment` of a
table style places the table, and the `alignment` of its `cell` object places
the text of the cells.

Table and cell `borders` objects specify physical edges: top, right, bottom and
left, plus table inside_h and inside_v. Each edge records style, width or size,
and hexadecimal color. `all` supplies every edge; table `outside` and `inside`
override their edge groups, followed by individual sides. `insideH`/`insideV`
are retained aliases that take precedence over `inside_h`/`inside_v`. Border
`width` is in points when numeric, otherwise a length; `size` is in eighths of a
point. `space` records a point distance in DOCX, and `val` is a fallback for
`style`. `none` and `nil` remove the edge. Standard border values beyond the implemented subset
remain listed in the attribute inventory; recording them does not imply painting
support. Border conflicts are resolved once per shared physical edge. In document layout
the top border of a row takes room above it, and the bottom border of the last row below
it. A wider bottom border of any other row is drawn into the row that follows.

`properties` follows the usual flattened-override rules for all three directives.
Nested cell content uses the definitions from earlier chapters: paragraphs,
headings, spans, links, lists, quotes and images. Tables can also be nested in
cells. Retained properties without a native effect produce diagnostics.
The box of a paragraph in a cell, as the
[formatting chapter](formatting-attributes.md) defines it, is measured within the
text area of the cell: the cell less its margins. The borders and the shading of
the paragraph follow the rules of that chapter, lie above the fill of the cell,
and end at the edge of the cell.

A Markdown table requires a header line and a matching delimiter line with at
least two pipe-separated cells. Delimiters contain at least three hyphens;
leading/trailing colons select left/right alignment, and both select center.
Outer pipes are optional. Escaped pipes and pipes inside brackets or parentheses
do not divide cells. The header row repeats and its nonempty cells are bold.

```mote
| Name | Amount |
| :--- | ---: |
| Subscriptions | 120 |
```

This produces the same two-row table structure as above, with left alignment on
the first column, right alignment on the second, and `strong` content in header
cells. Markdown cells retain inline children directly; directive cell bodies
normalize text into paragraphs. A malformed delimiter remains ordinary text.

---

Previous: [Images](images.md) · Next: [Sections, headers and footers](sections-and-stories.md) · Index of every page: [llms.txt](../llms.txt)
