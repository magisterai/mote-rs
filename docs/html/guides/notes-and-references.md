# Notes and references

> Footnotes, endnotes, links, and cross-references to the titles, numbers and pages of labelled places.

A **footnote** is numbered text at the foot of the page that cites it, and an
**endnote** is numbered text at the end of the document. A **link** leads to an
address, and a **reference** displays the title, number or page of a labelled
place in the document.

## Footnotes and endnotes

```mote
The result is provisional#footnote[The sample is small.], and the archive holds the
original records#endnote[Archive catalogue, volume 2.].

A measured result[^method].

[^method]: Three independent samples.
```

The directives place the note at the point of citation. The Markdown form
`[^name]` cites a note defined anywhere in the document on a line of its own.

Notes belong to flowing text. On a slide or a cover, which has no foot of a page, a note
is left out with a warning.

## Links

```mote
See [the survey site](https://example.com/survey "Survey results"), write to
<reader@example.com>, or visit #link("https://example.com")[#span(bold = true)[the archive]].
```

A Markdown link, an address in angle brackets and a bare `https://` address all
become links. The title becomes the tip shown when the pointer rests on the link.

## Labels and references

A `#label("name")` names the block that follows it, or the figure that holds it.
A `#ref("name")` displays what the label names, and can come before the label.

```mote
The results appear in #ref("results", kind = "number"), on page #ref("results", kind = "page").

#figure(kind = "table", numbering = { enabled = true })[
  #label("results")
  #table[
    #row[#cell[Region] #cell[Revenue]]
    #row[#cell[North] #cell[120]]
  ]
  #caption[Revenue by region]
]

See [the summary](#summary).

#label("summary")
# Summary
```

The `kind` of a reference is `title`, `number`, as in “Table 1”, `page`, or
`text`. The Markdown form `[text](#name)` shows its own text and leads to the
label.

## Reference

- [Notes, links and references](../agents/references/notes-and-references.md)
  in the agent skill.
- [Links](../language/links.md),
  [anchors and references](../language/anchors-and-references.md) and
  [footnotes and endnotes](../language/notes.md) in the language
  reference.

---

Previous: [Pages, headers and footers](pages.md) · Next: [Charts](charts.md) · Index of every page: [llms.txt](../llms.txt)
