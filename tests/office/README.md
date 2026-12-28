# Office comparison

Microsoft Word and PowerPoint are the reference renderers for Mote's native
layout. This directory holds what they produced for every review case and probe,
so that the native layout can be compared with Office on any platform without
Office installed.

## References

A reference in [references/](references/) records the text lines of one Office PDF
export: each line's text, the position of its first glyph after any list marker,
and its baseline, in points from the top-left corner of the page. The reference
also records the SHA-256 digest of the package it was exported from and the
version of the application that exported it. The digest covers every part but
the core properties, which state the time of writing, and leaves out the text
that a date field shows until Office replaces it. A reference whose package has
changed fails the comparison until it is recorded again, whether the source or
the writer changed it, since Office has laid out no other package.

Beside each reference lies a picture of the marks of every page that are not
text, named `SUBJECT.marks-PAGE.png`: the fills, the strokes and the frames of
the opaque images, painted without the glyphs at one pixel to the point. The
text lines say where the text lies, and the picture says what is drawn about
it: a border, a shading, a rule or a shape. An image with transparency is left
out, since Word draws a shadow, and text that is not opaque, as such an image.

`cargo xtask office-compare --record` builds each subject's DOCX or PPTX, exports
it through Word or PowerPoint on macOS and replaces the reference. The command is
described in the [repository task guide](../../xtask/README.md#office-comparison).
If the environment variable `MOTE_OFFICE_EXPORTS` names a directory, the command
also leaves there a copy of each exported PDF.

The native side is read from Mote's own PDF with the same extractor, and the two
renderings are paired word by word, since two renderers may divide a row of text
into lines differently where a wide gap separates its parts. Chart and equation
text differs by design, because Office lays it out with its own engines.

The marks of the native PDF are painted likewise and compared with the picture
point by point, each point by the mean of the points within one point of it, so
that a hairline counts alike wherever it falls among the pixels. A point
differs if it lies outside the range of the points within one point of the same
place in the other picture, by more than twelve of 255 in a channel: a mark
shifted by less than a point agrees, and a mark that is moved, absent, of
another width or of another colour does not. A page that one rendering lacks
counts by its marked points. `--marks DIRECTORY` writes the two pictures of
every page and a map of the points at which they differ.

## Allowances

[allowances.json](allowances.json) records, for each subject, how far the native
layout may at present lie from its reference: the lines on another page, the lines
without a partner, the largest and median vertical and largest horizontal
offsets in points, and the greatest number of points on a page at which the
marks differ. A test fails when any subject exceeds its allowance.

An allowance records the present state, not an acceptable one. A layout fix
lowers the allowances it improves, through `--allow`, and an allowance is raised
only for a change that is itself supported by Office evidence.

The command enforces the rule. `cargo xtask office-compare --allow` lowers a
stored value to the present result and raises none: each value becomes the lower
of itself and the present result, a count as it is measured and an offset
rounded up to a tenth of a point. The command lists every value that changed,
with its value before and after, and records a subject that has no allowance. A
subject whose present result exceeds its allowance is refused: the allowance
stands as it was, and the command fails. `--raise SUBJECT`, given with
`--allow` and repeated for each further subject, names a subject whose allowance
may rise to its present result, and the raised values are listed apart.

The test passes an offset that exceeds its stored value by at most 0.05 point,
a margin that absorbs floating-point noise, and `--allow` refuses exactly the
results that the test fails. A result within the margin therefore leaves its
allowance as it was.

## Probes

A probe in [probes/](probes/) isolates one layout rule and sweeps its parameters.
Each probe states its rule in its first paragraph. A combination probe sets two
features together, and a long-document probe sets mixed content over many pages
in one font, so that rules measured alone are also held where they meet. A probe whose name begins with
`powerpoint-` is exported through PowerPoint; every other probe is exported
through Word. The present results are as follows.

| Probe | Rule | Present result |
| --- | --- | --- |
| [exact-line-baseline](probes/exact-line-baseline.mote) | An exact line's baseline lies at four fifths of its height. | Matches Word exactly. |
| [line-baseline](probes/line-baseline.mote) | An automatic line's baseline lies below the line gap and ascender of its font. A multiple above one adds its space beneath the descender, a multiple below one shrinks the line in proportion, and a minimum adds its space above the line. | Within 0.4 point of Word over ten pages. |
| [paragraph-spacing](probes/paragraph-spacing.mote) | The gap between paragraphs follows from the first one's spacing after and the second one's spacing before. | Within 0.3 point of Word. |
| [east-asian-line-height](probes/east-asian-line-height.mote) | A line holding an MS Gothic glyph takes the height Word gives that font. | Within 0.2 point of Word. |
| [chart-value-axis](probes/chart-value-axis.mote) | A vertical value axis pads the data by a twentieth of its range and labels every major tick at a step chosen from the data and the plot height. | Every label of all forty charts matches Word. |
| [chart-axis-floor](probes/chart-axis-floor.mote) | A value axis starts at zero unless the values, or the running totals of a stacked chart, have one sign, differ, and span at most a sixth of the largest magnitude. The axis then starts half the span beyond the value nearest zero and ends a twentieth of it beyond the farthest, each moved outward to a whole number of steps. | Every label of the eighty-three charts whose axis is vertical or excludes zero matches Word. A horizontal axis that starts at zero follows an older rule, and lacks five of Word's labels in four charts. Labels of 14 points lie up to 3.2 points from Word's. |
| [automatic-line-height](probes/automatic-line-height.mote) | A single line follows from the font metrics, scaled by the multiple. | Within 0.6 point of Word over three pages. |
| [footnote-spacing](probes/footnote-spacing.mote) | Footnotes stack at the foot of the page with Word's separator and spacing. | Within 0.3 point of Word. |
| [table-row-height](probes/table-row-height.mote) | A table lies its top border below the preceding paragraph and half its left border within the margin. An automatic column takes the width of its content and margins. A row holds an at-least height within its cells' margins, and an exact height above its cells' bottom margin with its border drawn inside. | Every row lies within 0.2 point of Word, and every column within 0.1 point. |
| [script-position](probes/script-position.mote) | Word moves a superscript or a subscript by a part of its own text size, whatever the line spacing. | Within 0.7 point of Word. |
| [script-sizes](probes/script-sizes.mote) | Word draws a script at the size and in the place that its font states, in half points, but keeps its letters within the reach of the full letters. The line holds the full letters, and those of small capitals, which are drawn at four fifths of their size in half points. A shape follows the same rules. | Within 0.9 point of Word, for seven fonts and twelve sizes. One word is read together with its neighbour. |
| [highlights](probes/highlights.mote) | Word fills one band across a line from its ascender to its descender, whatever the sizes and the scripts of its text. It leaves the space free that a spacing adds, and fills an exact line whole. | Within 0.7 point of Word, and the marks agree. |
| [break-opportunities](probes/break-opportunities.mote) | Word breaks a line at a space and after a hyphen or dash, and divides a longer unbroken token between any two characters. | Every line but one breaks where Word's does. |
| [equation-height](probes/equation-height.mote) | A display equation stands in a paragraph of its own, whose height follows from the parts of the equation. An inline equation alone in its paragraph is displayed likewise. | Fifty-four of the sixty equations measured lie within 0.5 point of Word's height. A line topped by a superscript and an alignment of three rows differ by up to 0.8 point. |
| [radical-height](probes/radical-height.mote) | A radical sign is the smallest of its sizes that covers the radicand, so that the height of a radical moves in steps as the radicand grows. | Fifty-five of the fifty-eight radicals measured lie within 0.5 point of Word's height, and every sign is of Word's size. A sign assembled over six rows differs by 1.0 point. |
| [equation-line-multiple-108](probes/equation-line-multiple-108.mote), [equation-line-multiple-150](probes/equation-line-multiple-150.mote) | A line multiple adds to the height of an equation the space that it adds to a line of text, whatever the height of the equation. | The equations lie within 0.7 point of Word's height under either multiple. |
| [figure-keep](probes/figure-keep.mote) | The content of a figure and its caption stay on one page: a picture or a chart above its caption, a caption above its table, and a table above its caption each begin the next page when the caption or the first row does not fit. | Every figure lies on Word's page, and every line within 0.3 point of Word. |
| [keep-with-next-blocks](probes/keep-with-next-blocks.mote) | A paragraph or heading kept with the next block moves to the page of a chart, a picture or the first row of a table that does not fit below it. | Every kept paragraph lies on Word's page, and every line within 0.2 point of Word. |
| [page-foot](probes/page-foot.mote) | A line lies at the foot of a page that holds the line less the space a line multiple above one adds beneath its descender. The space before a paragraph must fit, the space after it need not, and a table row must fit whole. Widow control and a kept paragraph apply the same measure to the last line that they require on the page. | Every sample lies on Word's page on both sides of each threshold, over seven fonts and sizes. Word's line of Helvetica 11 is 0.05 point taller than the native line, so that sample is held 0.05 point beyond the threshold. |
| [foot-above-notes](probes/foot-above-notes.mote) | The last line above the footnotes of a page stands there only if the page holds the whole line and the space after its paragraph. | Every sample lies on Word's page on both sides of the threshold. |
| [section-footnotes](probes/section-footnotes.mote) | A footnote lies at the foot of the page that cites it, within the side margins and above the bottom margin of its section. A page that continuous sections share takes the bottom margin of the first of them. The numbering continues through every section. | Every note carries Word's number and lies within 0.3 point of Word. |
| [section-endnotes](probes/section-endnotes.mote) | The endnotes follow the content of the last section, in the page geometry of that section, numbered through every section. | Within 0.3 point of Word. |
| [paragraph-shading](probes/paragraph-shading.mote) | The box of a paragraph runs from its leftmost line to its right indent. The shading passes the box by 1.5 points on each side; a right rule draws the shading out to itself, and as far beyond the left edge where a left rule stands. Shading crosses the space between two paragraphs whose boxes and borders are identical. | Within 0.4 point of Word. The probe measures the lines, and each sample states the extent of its shading in Word's PDF; the [border tests](../paragraph_borders.rs) hold the native shading and rules to those extents within the 0.25 point of Word's grid. |
| [cell-paragraph-shading](probes/cell-paragraph-shading.mote) | A paragraph in a table cell is shaded and ruled by the rule of body text, measured from the text area of its cell. The shading ends at the borders of the cell and the rules at its edge. The paragraphs of one cell share a box and carry shading across the space between them, and a box is left open where its row is divided between pages. A border widens no automatic column. | Within half a point of Word. The probe measures the lines, and each sample states the extent of its shading in Word's PDF; the [cell paragraph tests](../cell_paragraphs.rs) hold the native shading to those extents within 0.3 point. |
| [column-gap](probes/column-gap.mote) | Columns that state no gap stand half an inch apart, and every continuous section balances its columns by itself. | Every line lies in Word's column and within 0.3 point of Word. |
| [column-flow](probes/column-flow.mote) | Headings, lists, quotations, tables and code pass from column to column and from page to page. | Every line lies in Word's column and within 0.4 point of Word over four pages. |
| [column-balance](probes/column-balance.mote) | The columns of a continuous section have the least height that holds its blocks, on the last page that the section reaches. | Every line lies in Word's column and within 0.8 point of Word. The larger recorded offsets pair equal lines of two columns. |
| [column-breaks](probes/column-breaks.mote) | A column break stands at the head of the block after it, whose first line takes its height in both columns. The text after the columns begins below the deepest. A list or a table, which cannot hold the break, follows a paragraph of one point. | Within 0.4 point of Word. |
| [inline-code-breaks](probes/inline-code-breaks.mote) | A line of code is divided where a line of text is. | Every line breaks where Word's does, within 1.8 points over fifty lines that mix two fonts. |
| [mixed-line-height](probes/mixed-line-height.mote) | A line reaches from the highest ascender to the lowest descender of the text that it holds, whatever the size of its paragraph. | Within 0.5 point of Word over three pages, for three multiples and a minimum. |
| [powerpoint-break-opportunities](probes/powerpoint-break-opportunities.mote) | PowerPoint divides a line at a space and after a hyphen, and a longer token between any two characters, in code as in other text. | Every line breaks where PowerPoint's does. |
| [table-column-minimum](probes/table-column-minimum.mote) | A column of stated width is widened to its longest word at the expense of the slack of the other columns, unless the layout of the table is fixed. | Every column of twelve tables lies within 0.4 point of Word. |
| [table-column-automatic](probes/table-column-automatic.mote) | A column that states no width takes what the columns of a stated width leave of the table, and several share it in proportion to their longest lines. The stated columns give way only once the others are as narrow as their longest words. | Every column of fourteen tables lies within 0.7 point of Word. |
| [nested-table-cell-end](probes/nested-table-cell-end.mote) | A cell whose content ends with a nested table is closed in the package by an empty paragraph, to which Word gives no height: the row after the cell lies where the nested table alone requires. A nested table lies the width of its top border below the content above it, and the row that begins a page lies the width of its top border below the top of the text area. | Within 0.2 point of Word over two pages, for top borders of none, a half, three and six points. The column that holds a nested table is wider than its grid by the halves of its side borders that lie outside the grid, within 0.2 point of Word across. |
| [table-page-borders](probes/table-page-borders.mote) | The row that begins a page lies its top border below the top of the text area, and a repeated header row lies the top border of the table below it. Word draws the bottom border of the table beneath the last row on a page, so a row fits the foot of a page that holds it and the excess of that border over its own. | Every row lies on Word's page and within 0.2 point of Word, for a table with outer borders of six points and inner borders of half a point. Word's export of the same table with a bottom border of 5.25 points, with inner borders of two points, and with the first page moved by 2.6 points agreed likewise. |
| [table-header-rows](probes/table-header-rows.mote) | The header rows of a table lie on the page of the row that follows them: a table begins on a page only if the page holds its header rows and the row below them, whether or not a cell spans the header rows. | Every row lies on Word's page and within 0.3 point of Word, for one and two header rows above room for one, two and three rows. |
| [shape-page-foot](probes/shape-page-foot.mote) | A shape that moves to a new page leaves the space after the paragraph above it behind, and the paragraph that anchors it is one point high. | Within 0.2 point of Word. |
| [table-row-division](probes/table-row-division.mote) | A table begins on a page that holds the first part of its first row, below its header rows if it has any. A row of exact height is not divided, and a row of a least height begins only on a page that holds that height. | Every line lies on Word's page and within 0.3 point of Word. |
| [page-break](probes/page-break.mote) | A page break below a full page leaves no page empty, two page breaks leave one, and the block after a page break lies at the head of its page without the space before it. | Every line lies on Word's page and within 0.4 point of Word. Word's export of the same source with each break in a paragraph of its own had three empty pages more. |
| [block-gaps](probes/block-gaps.mote) | A line break between blocks and the gap between two adjacent tables are each an empty paragraph, with the height and the spacing of a paragraph without text. | Within 0.2 point of Word. |
| [paragraph-borders](probes/paragraph-borders.mote) | Consecutive paragraphs with identical borders and identical side indents share one box, which holds the space between them and no rule there. A top or bottom border adds its space and its width to the height of a paragraph. | Within 0.2 point of Word. The probe measures the lines; the rules and the shading were measured from Word's PDF and are held by the [border tests](../paragraph_borders.rs). |
| [inline-drawings](probes/inline-drawings.mote) | A shape or a group whose position states no place stands inline in a paragraph of its own, which takes the height of its frame and the space after a paragraph beneath it; the frame of a group is the reach of its objects from its corner unless its position states one. A shape or a group that states a place is fixed on the page in a paragraph of a negligible height. | Within 0.2 point of Word. The probe measures the lines about the drawings and the text within them; Word draws the objects of each group, a line and a nested group among them, in their places. |
| [shape-text](probes/shape-text.mote) | Word lays out the text of a shape as body text, aligns the block of lines in the text rectangle, and keeps the text clear of the inner half of the outline. | Within 0.3 point of Word. |
| [table-border-dashes](probes/table-border-dashes.mote) | A dot of a table border and the gap after it are each 0.96 of the width of the border, and a dash and its gap four times that. The dashes begin at whole periods from the edge of the page. | Within 0.2 point of Word, for five widths. The marks differ at the ends of the borders. |
| [powerpoint-border-dashes](probes/powerpoint-border-dashes.mote) | A dash is four widths long and a dot one, with three widths after each, on the borders of shapes, boxes and tables and on lines. A round end lies within that length, and the border of a table begins half its width before the corner. | The marks differ only at the square ends of a line, which native output leaves out. |
| [shape-lists](probes/shape-lists.mote) | A list in a shape of a document has the indents and the spacing of a list in the text of the document. | Within 0.4 point of Word. |
| [underlines](probes/underlines.mote) | Word takes the place and the thickness of an underline and of a strike from the font, in steps of a three-hundredth of an inch. An underline runs on straight through letters of another size, at the average of its parts, and passes below a superscript. | Within 0.2 point of Word, and the marks agree, for five fonts and four sizes. |
| [powerpoint-underlines](probes/powerpoint-underlines.mote) | PowerPoint does the same in whole points. The dots of an underline are as long as the line is thick, its dashes three times as long, and a double underline takes twice the room of a single one. | Within 0.2 point of PowerPoint. The marks differ only at the ends of the line below a subscript and of some dotted lines. |
| [powerpoint-baselines](probes/powerpoint-baselines.mote) | PowerPoint divides six fifths of the size of the text between the ascender and the descender of the font. A line that ends a paragraph, or that ends with a break, also holds the mark of its end, in the body font of the theme and in the size of its last text. | Within 0.2 point of PowerPoint, for six fonts and lines of mixed fonts and sizes. |
| [powerpoint-letter-spacing](probes/powerpoint-letter-spacing.mote) | PowerPoint sets each letter a whole number of eighths of a point wide. It kerns the pairs that the font lists from twelve points, as the master states, at the size stated for a script or for small capitals. Two letters of different formatting take their pair from the older table of the font. | Within 0.1 point of PowerPoint across the line, and 0.2 point down it. |
| [powerpoint-list-markers](probes/powerpoint-list-markers.mote) | A bullet or a number of a slide has the font, the size, the weight and the colour of the first word, and is not underlined. The text follows at once upon a marker that fills its indent. | Within 0.2 point of PowerPoint, and the marks agree. |
| [powerpoint-arrowheads](probes/powerpoint-arrowheads.mote) | A small, medium or large head is two, three or five times as long and as wide as its line, which counts as at least two points wide. The line reaches half that width into a triangle, and ends at the notch of a stealth head, which lies one, two or three of those widths from the tip. | The marks agree, for four kinds, eight widths and six sizes. |
| [picture-borders](probes/picture-borders.mote) | The border of a picture lies beyond its edges and takes room in the text, once the package states that room; Word cuts it off otherwise. | Within 0.2 point of Word, and the marks agree. |
| [powerpoint-picture-borders](probes/powerpoint-picture-borders.mote) | The border of a picture lies beyond its edges. Its dashes begin at the upper left corner of the picture, run clockwise, and are turned over and turned with it. | The marks agree. |
| [headers-and-footers](probes/headers-and-footers.mote) | A header or footer taller than its margin pushes the body: the body begins at the foot of the header and ends at the top of the footer. A section changes both stories. | Every line lies on Word's page and within 0.3 point of Word over four pages. |
| [shape-kinds](probes/shape-kinds.mote) | Word draws each of the forty-eight shape kinds, and the kinds that a tail, angles, a thickness or a corner radius adjusts, with a number as its text. | Every number within 0.2 point of Word; the marks differ only at the tips of the four-pointed star. |
| [powerpoint-shape-kinds](probes/powerpoint-shape-kinds.mote) | PowerPoint draws the same shapes on slides. | Every number within 0.2 point of PowerPoint; the marks differ only at the tips of the four-pointed star. |
| [quotes-and-lists-across-pages](probes/quotes-and-lists-across-pages.mote) | A quotation and a list are divided between pages. A list item keeps widow control and lies at the foot of a page whenever its own lines fit. | Every line lies on Word's page and within 0.2 point of Word. |
| [lists-in-tables](probes/lists-in-tables.mote) | Lists, nested lists and numbered lists lie in table cells and beside a table. | Within 0.2 point of Word. The marks differ only at the bullets, which the native painters draw as discs in a font without a file, such as Helvetica, and Word draws as text. |
| [images-in-flow](probes/images-in-flow.mote) | Pictures stand beside text, in a table cell, at the foot of a page and after a heading. | Every line lies on Word's page and within 0.4 point of Word. |
| [tabs-and-justification](probes/tabs-and-justification.mote) | Tab stops with leaders and alignments lie in the body, in a list and in a cell, beside justified text of mixed sizes and indents. | Within 0.3 point of Word. The hyphen leader in the cell has one hyphen fewer than Word's. |
| [long-document-times](probes/long-document-times.mote), [long-document-georgia](probes/long-document-georgia.mote), [long-document-calibri](probes/long-document-calibri.mote) | A document of eighteen chapters of headings, paragraphs, lists, tables, quotations and justified text, in Times New Roman of 12 points, Georgia of 10.5 points and Calibri of 11 points, keeps its pages and its lines with Word. | Every line of the twenty-five pages in Times New Roman and of the twenty-three in Calibri lies on Word's page and within 0.4 point of Word. In Georgia one line breaks a word before Word's, and the rest of its page lies a line below Word's; every other line of the twenty-one pages lies within 0.2 point of Word. One table of each document has its columns up to 1.7 points from Word's, and one cell line in Calibri breaks a word before Word's. |
| [powerpoint-line-height](probes/powerpoint-line-height.mote) | PowerPoint sets a line at six fifths of its font size whatever the font, and every baseline a whole number of points below the top of the text. | Within 0.2 point of PowerPoint. |
| [item-paragraphs](probes/item-paragraphs.mote), [powerpoint-item-paragraphs](probes/powerpoint-item-paragraphs.mote) | The paragraphs of an item, a quotation and a definition stand a line apart, as those of a Markdown item do. | Within 0.2 point. |
| [table-wide-page](probes/table-wide-page.mote), [powerpoint-table-inside-lines](probes/powerpoint-table-inside-lines.mote) | A table of a wide page takes the width that it states. Word reads the columns of a table of fixed layout from the file, which holds those that the layout measures. The inside lines of a table on a slide are drawn in either spelling. | Within 0.2 point. |
| [header-objects](probes/header-objects.mote), [powerpoint-header-objects](probes/powerpoint-header-objects.mote) | Pictures, tables, headings, lists and lines stand in a header or a footer as in the body, and the body begins below them. A slide has a box for each run of the text and for each picture. | Within 0.2 point. |
| [paragraph-border-styles](probes/paragraph-border-styles.mote), [table-border-lines](probes/table-border-lines.mote) | A border of two lines takes three times its width and one of three lines five times, in a paragraph and in a table. The dashes are whole multiples of the width and begin at whole periods from the edge of the page. | Within 0.2 point, and the text beside a border of 15 points within 0.7. |
| [table-cell-charts](probes/table-cell-charts.mote) | A chart or an equation in a cell has its own size, gives the row its height, and is cut off where it is wider than the cell. | Within 0.2 point, but for the labels of the charts and the root of an equation. |
| [bullet-signs](probes/bullet-signs.mote), [powerpoint-bullet-signs](probes/powerpoint-bullet-signs.mote) | A list has the bullet that it states, in Arial or Segoe UI Symbol where the font of the text may lack it. The higher of the two fonts gives the line its height in Word, and only that of the text on a slide. | Within 0.7 point. |
| [item-pictures](probes/item-pictures.mote) | A picture in an item or a quotation stands on the baseline of a line of its own, below which lies only what the spacing of the text adds. | Within 0.2 point. |
| [beyond-edges](probes/beyond-edges.mote), [powerpoint-beyond-edges](probes/powerpoint-beyond-edges.mote) | An object may begin beyond the left and the upper edge of its page, which cuts it off. | Within 0.3 point. |
| [story-pages](probes/story-pages.mote), [story-page-blocks](probes/story-page-blocks.mote), [powerpoint-story-pages](probes/powerpoint-story-pages.mote) | The first page of a section and the pages with an even number have headers and footers of their own, below which the body of each page begins. A section that numbers its pages anew with the parity of the page before begins after an empty page. | Within 0.4 point. |
| [section-starts](probes/section-starts.mote) | A section that starts on an odd or an even page leaves the page before it empty where the numbers need it, or takes the next number where its numbering restarts. One that starts in the next column stays on the page if the columns are the same. | Within 0.2 point of Word. |
| [vertical-alignment](probes/vertical-alignment.mote) | Word divides the room that a page of an aligned section leaves free, the space after its last paragraph included, and leaves a page with footnotes as it is. The space before the first paragraph of a section loses the space after the empty paragraph that ends the section before. | Within 1.2 points of Word. |
| [powerpoint-box-shadows](probes/powerpoint-box-shadows.mote) | The shadow of a text box with a fill, with a border, and with a border alone, whose blur fades a thin line. The text of a box without a fill casts one too in PowerPoint alone. | Within the blur of a pixel, but for the shadow of the text. |
| [core-font-widths](probes/core-font-widths.mote), [powerpoint-core-fonts](probes/powerpoint-core-fonts.mote) | Office sets Times in Times New Roman and Courier in Courier New. Helvetica is the face of macOS, whose euro is wider than that of the standard font, and whose plus-minus, micro and division signs differ too. | Every width within 0.05 point, and every line within 0.5 point. |
| [powerpoint-line-spacing](probes/powerpoint-line-spacing.mote) | A spacing below single takes its space from above the text until a quarter of the line lies below the baseline, and a quarter of a higher line lies there, so that the first baseline rises where a spacing is slightly more than single. An exact height counts in whole points. | Within 0.2 point of PowerPoint, except where a baseline lies about halfway between two points, which moves it by one, for three fonts, eight spacings and ten sizes. |
| [powerpoint-scripts](probes/powerpoint-scripts.mote) | PowerPoint draws a script at two thirds of its size. It raises one by three tenths of the size and lowers one by a quarter less a point, in whole points. A script and small capitals count in their line at the size at which they are drawn, and the mark at the end of a line at the size that its last text states. | Within 0.2 point of PowerPoint, for four fonts, twenty-four sizes, shrunk text and lines of mixed sizes. |
| [powerpoint-highlights](probes/powerpoint-highlights.mote) | PowerPoint fills a band as high as a single line across the text, whatever the spacing. The letters and the band of a close line rise above the frame. | Within 0.2 point of PowerPoint, and the marks agree. |
| [pages-without-a-body](probes/pages-without-a-body.mote) | Word keeps an object that is anchored to a page at its place. An exact line has four fifths of its height above the baseline, where a slide has less, so that a box or its upper inset moves up by the difference. Word adds the lower margin of a cell to an exact row, takes the greater of the spaces between two paragraphs, and paints a shape behind the text of a page over its header and footer, so that the background of a page belongs to its header. | Within one point of Word, and the marks agree. |
| [powerpoint-pages-without-a-body](probes/powerpoint-pages-without-a-body.mote) | The stack of a page without a body keeps its places in PowerPoint: boxes as high as their text, rows as low as theirs, dividers and shapes without a place. | Within 0.2 point of PowerPoint, and the marks agree. |
| [drawing-layers](probes/drawing-layers.mote) | A drawing with a place covers all text of its page, also that which follows it in the source, or lies behind all of it, and covers the header and the footer in either case. | Within 0.3 point of Word, and the marks agree. |
| [page-backgrounds](probes/page-backgrounds.mote) | A shape of the size of the page, anchored in the header of a section behind the text, lies behind the pages of the section and beneath a drawing behind their text. A section without a background needs a header of its own where the one before it has one. | Within 0.5 point of Word, and the marks agree. |
