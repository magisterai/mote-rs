# Quotations, code and definitions

> Block quotations, literal code blocks, dividers and definition lists.

Four further kinds of block complete the text of a document: a quotation, a
block of literal text, a horizontal rule, and a list of terms with their
definitions.

## Quotations

A line beginning `>` is a block quotation. The `#blockquote` directive holds
several paragraphs, lists and other blocks in one quotation.

```mote
> The northern site flooded in March.

#blockquote[The survey resumed in April.

Two sites were re-mapped, and one was abandoned.]
```

Each `>` line is a quotation of its own. One `#blockquote` body groups several
paragraphs, and a quoted style name, as in `#blockquote "Pull"[...]`, formats
the quotation.

> [!NOTE]
> A quotation can hold a list or another block, and Word keeps it. The PDF and
> PNG output sets such a block as plain text within the quotation, with a
> warning.

## Literal text and code

A fence of three or more backticks or tildes opens a block of literal text. The
text is kept exactly, with its spaces and line endings, and directives inside it
are not evaluated.

```mote
~~~
#paragraph[This stays literal.]
    indented four spaces
~~~
```

The `#raw` directive writes the same block, and takes a quoted string:

```mote
#raw("mote --format pdf -o report.pdf report.mote", preserve_space = true)
```

A word after the opening fence, or the `language` argument of `#raw`, labels the
language of the block. The label is kept in the model and highlights nothing;
the PDF and PNG output reports it as without effect. Inline code is written with
single backticks, or as `#code[...]`.

## Dividers

A line of three or more hyphens between blank lines is a horizontal rule. The
`#divider` directive sets its color, width and the space around it.

```mote
Above the rule.

---

Between the rules.

#divider(color = "#c2581d", width = pt(2), spacing = { before = pt(6), after = pt(12) })

Below the rule.
```

A line of three plus signs, `+++`, begins a new page instead. In a deck that declares
`#presentation`, a `---` at the top level separates two slides.

## Definition lists

A `#definition_list` holds `#term` and `#definition` elements. A term is bold,
and a definition is indented below it.

```mote
#definition_list[
  #term[Template]
  #definition[A reusable source document.]
  #term[Directive]
  #definition[A named instruction with arguments and optional content.]
]
```

## Reference

- [Block quotes](../language/block-quotes.md) and
  [literal blocks, dividers and definitions](../language/block-content.md)
  in the language reference.

---

Previous: [Text and paragraphs](text.md) · Next: [Lists and tables](lists-and-tables.md) · Index of every page: [llms.txt](../llms.txt)
