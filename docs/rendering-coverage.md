# Rendering coverage

[Documentation](README.md) · [Implementation](implementation.md) ·
[Attribute inventories](checklists/attributes/README.md)

The directive checklists define the accepted attributes, nested fields and value
rules. This map connects those contracts to output tests. A retained property is
not necessarily painted. The linked support notes distinguish editable mappings,
native geometry and unsupported values; checkmarks do not certify Office layout.

The combined [rendering audit](../tests/fixtures/rendering-audit/README.md) tests
interactions across these families. Its sources stay fixed when a discrepancy is
found. Focused tests remain responsible for individual attributes and edge values.
The [comparison with Office](../tests/office/README.md) holds what Word and PowerPoint
made of every review case and probe, and measures how far the native pages differ.

## Document flow and text

| Contracts and attributes | Output evidence | Current boundary |
| --- | --- | --- |
| [Document](checklists/document.md), [section](checklists/section.md): page size, orientation, margins, column count/gap/separator, section starts | [Configuration](../tests/docx_configuration.rs), [sections](../tests/section_rendering.rs), audit `document-sections` | Equal-width columns, supported continuous transitions and section snapshots. `columns.widths` is accepted, and every column has an equal share of the width. A section aligned to the center or the bottom of its pages is moved there; `justified` is drawn at the top. |
| [Paragraph](checklists/paragraph.md), [heading](checklists/heading.md), [blockquote](checklists/blockquote.md): alignment, spacing, indentation, keeps, widow control, fill, borders, outline and numbering | [Paragraph flow](../tests/paragraph_flow.rs), [page foot](../tests/page_foot.rs), [native blocks](../tests/native_blocks.rs), audit `document-typography` and `document-pagination` | DOCX maps the documented paragraph properties. Native borders paint all four sides with one to three lines or with dashes, reserve top and bottom height, and join consecutive paragraphs with identical borders into one box; a paragraph kept with the next block shares the page of a following paragraph, table, chart or picture; a line fits the foot of a page or column that holds it less the space a line multiple above one adds beneath it; outline metadata is not painted. Quote child blocks flatten in ordinary flow; table cells preserve their supported paragraph boundaries, and paint the fill and the borders of their paragraphs by the rule of body text, cut off at the edge of the cell, as Word's export of the [cell-paragraph-shading probe](../tests/office/probes/cell-paragraph-shading.mote) shows ([cell paragraphs](../tests/cell_paragraphs.rs)). |
| [Span](checklists/span.md), [strong](checklists/strong.md), [emphasis](checklists/emphasis.md), semantic formatting: fonts, sizes, colors, emphasis, underline, strike, highlight, small capitals and scripts | [Spans](../tests/spans.rs), [semantic formatting](../tests/semantic_formatting.rs), [decorations](../tests/text_decorations.rs), audit typography/text/notes cases | Direct wrapper formatting has output-specific limits. Native wave underlines follow shared paths; none suppresses the line. Script metrics differ between documents and slides. |
| [Style](checklists/style.md), [font](checklists/font.md): inheritance, run/paragraph/table defaults, script mappings, font files and variants | [Styles](../tests/layout_styles.rs), [measurement](../tests/measurement.rs), [font resolution](../tests/font_resolution.rs), [installed fonts](../tests/installed_fonts.rs) | Static font measurement and PDF embedding are supported. Complex script shaping and variable-font interpolation remain outside the current scope. Document line-height calibration does not apply to drawing text. |
| [List](checklists/list.md), [ordered list](checklists/ordered-list.md), [item](checklists/item.md): numbering identity, start/restart, format, level, indentation, spacing and tasks | [Editable lists](../tests/docx_lists.rs), [native blocks](../tests/native_blocks.rs), audit `slide-text` and `slide-automatic` | Document item child blocks flatten; nested lists keep their markers. Slide lists use presentation paragraph and marker metrics. |
| [Tab](checklists/tab.md), [line break](checklists/line-break.md), [break](checklists/break.md): inline controls, custom tab stops, page and column boundaries | [Tabs](../tests/tabs.rs), [breaks](../tests/breaks.rs), [line layout](../tests/line_layout.rs), audit `document-typography` | DOCX and native document text support authored tab stops, leaders and half-inch default stops; the text of a slide or a shape has the same stops, without leaders on a slide. Explicit breaks and natural pagination have separate tests. |
| [Code](checklists/code.md), [raw](checklists/raw.md), [definition lists](checklists/definition-list.md), [divider](checklists/divider.md): literal content, whitespace, term/definition flow and rule styling | [Block content](../tests/block_content.rs), audit `document-typography`, `slide-text` | Literal language labels do not enable syntax highlighting. Definition paragraphs flatten without added separators in ordinary native flow; table cells preserve separate paragraphs. |
| [Header](checklists/header.md), [footer](checklists/footer.md), [page number](checklists/page-number.md): variants, inheritance, height, distance, current/total fields | [Sections](../tests/section_rendering.rs), audit `document-pagination`, `document-sections`, `document-table-flow` | A header or a footer holds the blocks of the body; on a slide its text and its pictures, and a table there becomes its text in PPTX. Page-count fields resolve after pagination. |
| [Footnote](checklists/footnote.md), [endnote](checklists/endnote.md): identifiers, note bodies and semantic wrappers | [Notes](../tests/notes.rs), [note rendering](../tests/note_rendering.rs), [section notes](../tests/section_notes.rs), audit `document-formatted-notes` | Native placement supports stable notes in every single-column section, with footnotes at the foot of the reference page in that section's geometry and endnotes after the last section. Table cells, running stories, figures and multi-column sections retain fallback content and warn with the context named. Footnotes are not split. Note text uses document kerning. Endnote continuations reserve measured visible footer content and any larger declared footer height. |
| [Link](checklists/link.md), [label](checklists/label.md), [bookmark](checklists/bookmark.md), [reference](checklists/ref.md): destinations, reference text/page, titles and links | [References](../tests/reference_rendering.rs), [links](../tests/links.rs), audit typography/pagination/layout cases | Unsupported anchor placements warn. Links and reference text are tested independently of Office field refresh. |

## Tables and drawings

| Contracts and attributes | Output evidence | Current boundary |
| --- | --- | --- |
| [Table](checklists/table.md), [row](checklists/row.md), [cell](checklists/cell.md): width/alignment, styles, margins, fills, merges, borders, header repetition and splitting | [Tables](../tests/tables.rs), [table rendering](../tests/table_rendering.rs), audit `document-table-flow`, `document-table-edges`, `slide-table` | Document and slide table engines have distinct height, direction and no-wrap rules. A slide row is never lower than its text and takes what it needs from the slack of the other rows; a document row of exact height that cuts off its content is reported, as is a slide table that passes its box ([overflow](../tests/text_overflow.rs)). Native document indent, cell spacing, layout and column style regions remain limited as described in their checklists. |
| [Image](checklists/image.md): asset resolution, dimensions, alignment, crop, rotation, flips, effects, opacity, border and link | [Images](../tests/images.rs), [slide rendering](../tests/presentation_rendering.rs), audit `document-objects`, `slide-media-edges` | Native document image borders are solid/opaque; slide picture borders support patterns and opacity. Slide contain/cover fits the cropped aspect ratio in editable and native output. |
| [Figure](checklists/figure.md), [caption](checklists/caption.md): alignment, position, labels, sequences and numbering | [Captions](../tests/caption_rendering.rs), [figure pagination](../tests/figure_pagination.rs), audit `document-objects` | Native flow honors caption position; editable ordering follows authored content. The blocks of a figure share a page in both outputs unless a page cannot hold them; a figure in a table cell is not kept together natively. Nested caption counters and flattened content have documented limits. |
| [Shape](checklists/shape.md), [line](checklists/line.md), [group](checklists/group.md): preset geometry, corner radius, transforms, fill/opacity, stroke, shadows, connectors, arrows and text bounds | [Shape geometry](../tests/shape_geometry.rs), [shape text](../tests/shape_text.rs), [slide rendering](../tests/presentation_rendering.rs), audit `slide-text`, `slide-media-edges` | Preset-specific text bounds and fitting are measured, and text that the frame cuts off is reported. Unsupported presets, effects and marker combinations report their limits. Exact canvas-edge clipping remains visible in the fixtures. |
| [Chart](checklists/chart.md): kind, data, size, colors, legend, titles, axes, labels, gap/overlap, chart/plot styling, label text size | [Charts](../tests/charts.rs), [chart rendering](../tests/chart_rendering.rs), audit `document-objects`, `slide-positioned-charts` | Editable charts retain workbooks. A chart title defaults to 14 pt, an axis title to 10 pt and a label to 9 pt, the sizes of the chart style Office gives a new chart. Native painting supports the documented twelve kinds. Zero-valued bars paint no area but retain labels. Signed percentage stacks normalize by total magnitude. Numeric ticks use interval-based precision and suppress colliding text while retaining gridlines. Radial labels move into separated side columns when needed; doughnut centers paint before text. Label frames and their reserved space scale with `text.size`. Extreme density can still require small text or leave data labels in collision. |

The text of a document runs about a shape, a group, a picture or a table that states a `wrap`. The
probes `text-around-*` hold every line, shape and shading to Word's, over 153 pages; where a line is
filled to within a tenth of a point of its end, Word may take one word more or less. Where several
objects lie upon one another, Word may set the text between them otherwise. The [wrapping
tests](../tests/text_around_objects.rs) lay out random documents, in which no word may be lost or
lie upon an object.

## Presentation composition and evaluated content

| Contracts and attributes | Output evidence | Current boundary |
| --- | --- | --- |
| [Pages without a body](specification/pages.md): `body` of a document and a section, page breaks, stacked and placed content, backgrounds, styles, headers and footers | [Bodies](../tests/bodies.rs), the probes [pages without a body](../tests/office/probes/pages-without-a-body.mote), [in PowerPoint](../tests/office/probes/powerpoint-pages-without-a-body.mote) and [drawing layers](../tests/office/probes/drawing-layers.mote) | PDF, PNG and DOCX hold all pages of a source, and PPTX those without a body. DOCX states each page as a section whose objects are anchored; its text lies within about a point of the native pages. A background fills the pages of text as well, from the header of the section in DOCX. |
| [Slide](checklists/slide.md): titles, backgrounds, footers, notes and page breaks | [Presentations](../tests/presentations.rs), [PPTX](../tests/pptx.rs), [slide rendering](../tests/presentation_rendering.rs), audit automatic/media cases | Native slides are painted independently from PPTX. PPTX alone divides a source of text. Notes are package content. |
| [Box](checklists/box.md): position, size, text defaults, margins, alignment, clip/shrink/resize, image fit, fill, border and shadow | [Slide rendering](../tests/presentation_rendering.rs), [editable text boxes](../tests/pptx.rs), audit `slide-text`, `slide-table`, `slide-media-edges`, `slide-positioned-charts` | Boxes contain supported text, images, tables and charts, and report text that the frame cuts off; a box of several pieces is stacked down its frame and written to PPTX as a group. A box with a fill or a border casts its shadow in every output; the shadow of the text of a box without a fill is drawn by PowerPoint alone, with a warning. Loose content is stacked, and what exceeds the margins gives a warning. |
| [Animation](checklists/slide.md#animation): effects, start, duration, easing, the time of rendering, group offset and rotation | [Slide rendering](../tests/presentation_rendering.rs), [command line](../tests/cli.rs), [scripting](../tests/scripting.rs) | PPTX writes the effects as a timing tree, each starting with the slide after its delay. Native PDF and PNG draw the slide as authored, or as it stands at a stated time; a faint, enlarged or turned object is one layer, which PNG resamples. A value computed from `time` does not play in PowerPoint. |
| [Layout](checklists/layout.md): built-ins, inheritance, typed slots, order, overrides, removal and required content | [Named layouts](../tests/presentation_layouts.rs), audit `slide-layouts` | Slot resolution precedes shared editable/native layout. Local overrides do not mutate the declaration or sibling slides. |
| [Scoped defaults](checklists/set.md), [imports](checklists/import.md), bindings, functions, control flow, JSON and CSV | [Defaults](../tests/scoped_defaults.rs), [imports](../tests/imports.rs), [functions](../tests/function_captures.rs), [control flow](../tests/control_rendering.rs), [CSV](../tests/csv.rs) | These produce the same model consumed by the renderers. Source-relative resources, evaluation scope and constructor defaults have separate regression captures; they do not grant additional output properties. |

## Assistive software

A PDF states the structure of its document, by which a screen reader reads it: headings,
paragraphs, quotations, code, captions, lists with their labels, tables with their heads and
spans, links, equations, notes and figures. A part that pages divide is one part. The
structure follows the order of the source, and on a page without a body that of its objects.

| Content | What is read |
| --- | --- |
| An image | Its `description`, `alt` or `title`; a warning counts the figures that have none |
| A chart | Its `description` or `alt`, or else its kind, its title and its values, of which it names no more than sixty |
| A shape | Its text, or its `description`, `alt`, `title` or `name` where it holds none |
| Borders, fills, rules, separators, backgrounds, headers, footers and the repeated rows of a table | Nothing |

The `language` of `#document` and the `title` of `#metadata` are those of the file; a
document without a title is known by its first heading. A warning is given where no language
is stated. The file claims conformance with PDF/UA-1 only if it has a language, a title and
words for every figure, holds all of its fonts, for which `--embed-fonts` is needed where a
text is set in Helvetica, Times or Courier, and has no link in a header or a footer. The
[structure tests](../xtask/src/accessibility.rs) read the files through an independent parser,
those of every review case and probe among them.

## Equations, controls and annotations

| Contracts | Output evidence | Current boundary |
| --- | --- | --- |
| [Math](checklists/math.md) | [Math captures and validation](../tests/mathematics.rs) | Editable OMML in DOCX/PPTX; native typesetting with the OpenType MATH table, or italic source text with a warning when no math font is available. Raw XML is validated before package insertion. |
| [Checkbox](checklists/checkbox.md), [field](checklists/field.md), [comment](checklists/comment.md) | [Annotation captures](../tests/annotations.rs) | DOCX controls, instructions and comment stories; native textual document checkboxes, omitted general fields and visible comment bodies. Slides omit standalone controls and fields. |
| [Metadata](checklists/metadata.md), [value helpers](checklists/value-helpers.md) | [Annotations](../tests/annotations.rs), [helpers](../tests/value_helpers.rs) | DOCX title/author and PPTX title mappings; other metadata retained. Formatting helpers feed ordinary text and existing layout properties. |

No output refuses a document for what stands where. A list item, a quotation, a
definition or a cell of a slide shows an object that it cannot hold as its text, and a
picture or a chart as its description, alike in every output and with a warning. The
[containment tests](../tests/containment.rs) write every kind of content in every holder.

Broader form controls and additional OOXML mappings remain outside these supported subsets. Unsupported properties stay
visible in the standard inventories.

The [authoring content captures](../tests/fixtures/authoring-content/README.md)
cover Markdown strike/heading lowering, structured list and quote acceptance,
recursive table-cell flow, list spacing inheritance and numeric URL segments.
[DOCX diagnostics tests](../tests/docx_diagnostics.rs) distinguish safe omissions
with source locations from unsupported or invalid inputs that still fail.
