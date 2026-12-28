# Pages with and without a body

[Specification index](README.md) · Previous: [Named presentation layouts](presentation-layouts.md)

A source is a sequence of pages. They differ in what makes them:

- text with a **body** flows from page to page, and makes as many as it needs;
- a page **without a body** is made by its author. What is put on it stays there,
  and what exceeds it does not run on to another page.

A document is therefore text with a body, a presentation is a sequence of pages
without one, and a diagram is a single such page. `body` is a boolean argument of
[`document`](document-configuration.md#body) and of
[`section`](sections-and-stories.md), and is true where neither states it. A
section without a statement inherits that of the document.

```mote
#document(body = false, page = { width = inch(7), height = inch(3) })

#shape(name = "file", position = { x = inch(1), y = inch(1), width = inch(2), height = inch(1) })[Mote file]
#shape(name = "page", position = { x = inch(4), y = inch(1), width = inch(2), height = inch(1) })[Page]
#line(from = { shape = "file", side = "right" }, to = { shape = "page", side = "left" })
```

## Page breaks

A standalone run of at least three plus signs begins a new page, as
[`break`](flow-breaks.md) does without arguments. It does so on pages of either
kind, and is the only thing that begins another page without a body, beside a
section. A heading begins no page, and a divider is a line across the page.

```mote
#document(body = false, page = { size = "16:9" })

First text
+++
Second text
```

A page without a body may be empty, so that a break at the end of a source is
followed by an empty page. A break that ends a section adds none, whether a directive
ends the section or the next section does, since that section begins a page itself.
A break after a section does add one.

## Places

The place of an object is measured from the corner of its page, whatever the
margins are. An object that states one stays there. Everything else is
**stacked** within the margins of the page, from the top and in its order, and the
stack disregards what has a place. A page smaller than its margins, as that of a small
diagram may be, has none. On a page without a body, the stack consists of
**pieces**, seven and a fifth points apart:

- a run of text and lists is a text box of the width between the margins, as high
  as its lines, and continues past an object that has a place;
- a divider is a line of that width;
- a table has that width, or its own if it is less, and rows as high as their text;
- a picture and a chart have the size they have in a document, reduced where it
  exceeds the margins;
- a shape or a group whose position states no place has its own size.

A stack that is higher than the area within the margins leaves it at the bottom.
Its text is neither reduced nor cut off, and output reports a warning.

## Text

The styles of the document reach all text of a page without a body. The font, the
size and the color of `Normal`, or else `default_font` and `default_size`, are those
of its paragraphs and lists, of the labels of its charts and of the text of its
boxes and shapes; its headings take the font of `Heading1`. PPTX states them as the
fonts and the text color of its theme. Text without a stated size has 18 points, and
the headings of the first three levels have 36, 28 and 24. In the stack, a heading
stands as far above the text below it as one piece above another, unless the heading or
its style states a spacing.

Where no style states a font or a color, a source that also has text with a body gives
its other pages the look of that text, Helvetica in black, so that a cover matches its
report. A source without such text has Aptos in a dark grey.

## Outputs

PDF and PNG show all pages in their order, each at its size. DOCX holds a page
without a body as a section of one page, on which each object is anchored at its
place. Its text states its fonts and sizes itself, with lines as high as those of a
slide.

PPTX holds the pages without a body. If a source has such pages and text with a
body, the text is left out, and a warning says so. All slides have the size of the
first, and a warning reports a page of another size.

A source that is text alone has no such page, and PPTX divides it: each heading of the
first level and each page break begins a slide of the size `16:9`, on which the content
is stacked as on any page without a body. This is the only case in which a heading
begins a page.

The header, the footer and the page numbers of a section appear on its pages in
every output. PPTX writes the footer as the footer placeholder of its slide, and a page
number in it as a field.

```mote
#footer[Page #page_number()]

#section(body = false, background = "#1f3a5f", margin = { top = inch(3) })[
  # #span(color = "#ffffff")[Annual report]
]

This text has a body, and begins on the second page.
```

## What needs a text

Some content has a meaning only where text flows. On a page without a body it is
simplified, and a warning names it:

- a footnote and an endnote are left out;
- a reference shows its text and is no link, and one to a page number is left out;
- a label is no target, and a bookmark is the text that it holds;
- a figure is what it holds, and its caption a paragraph without a number;
- a line break between blocks is an empty line, and a column break has no effect.

## Backgrounds

`background` is a color, a [gradient](drawings.md#gradients), or an object with the `src` of a picture and its `fit`, on a
document or on a section. That of a section replaces that of the document. It fills
each page of the section to its edges and lies behind all that stands there, on pages
of either kind. DOCX places it in the header of the section, behind the text.

```mote
#document(background = "#fdf6e3")

This text stands on tinted paper.

#section(background = "#1f3a5f")[
  #span(color = "#ffffff")[This section is dark.]
]
```

## Title

The title of a page names it, for the outline of a presentation and for a screen
reader. It is the first heading of the page, unless the section states a `title`, which
is text or a number and names the first of its pages. PPTX marks the box of the
heading as the title of the slide. A stated title that no heading shows is written
above the edge of the slide, where it is not seen. Other outputs write no title.

```mote
#section(body = false, title = "Results by region")[
  #image("map.png", alt = "The regions")
]
```

## Notes

`notes` has one block body and no arguments. What it holds is noted and never printed,
and takes no room. Notes belong to what encloses them:

- on a page without a body, they are what a speaker says while the page is shown, and
  PPTX writes them as the notes of the slide, a paragraph for each block. Several on
  one page follow each other;
- in a section through which text flows, they belong to the section;
- outside of every section, they belong to the document.

The notes of a text have a place in the evaluated model alone, in which a section and
the document state them as `notes`.

```mote
#document(body = false, page = { size = "16:9" })

# Results

#notes[Begin with the headline number, and pause.]
```

## Arguments of a page

A section without a body takes the following arguments, which hold for all its pages
except the title. The document takes them too, without `title`, for the pages of
sections that state none.

- `title` is the [title](#title) of the first page.
- `background` is described [above](#backgrounds).
- `layout` names a [layout](presentation-layouts.md) whose slots the page fills.
- `duration` is a number of seconds, not negative: the length of the
  [animation](presentations.md#animation) of a page, at which `--frames` ends. It does
  not move a presentation on.
- `advance_after` is a number of seconds, not negative, after which a presentation
  leaves the page for the next without the act of a speaker.
