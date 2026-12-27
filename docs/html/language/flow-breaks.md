# Flow breaks

> Explicit page, column and block line breaks.

`break` is a block directive with named arguments and no body or positional
arguments. It interrupts block flow and creates a `break` element in the model.
Its `type` is `"page"`, `"column"`, or `"line"`; omission explicitly stores
`"page"`. A page break requests a new page. A column break requests the next
column in the configured column layout. A block line break creates an empty
paragraph, while the earlier `line_break` directive stays inside its
paragraph. Neither kind estimates where content would otherwise paginate. The
block that a page break sets at the head of a page lies there without the space
before it.

```mote
#paragraph[Before the page break.]
#break()
#paragraph[After the page break.]
```

A standalone run of at least three plus signs is the short form of a page break.
Trailing horizontal whitespace is allowed.

```mote
Before the page break.
+++
After the page break.
```

A page break that ends a section makes no empty page where the next section begins one
of its own. The rule is that of [pages](https://github.com/magisterai/mote-rs/blob/master/docs/specification/pages.md#page-breaks).

The `columns` configuration is defined in Document configuration. A break does not
create columns or change document geometry:

```mote
#document(columns = { count = 2, gap = pt(18) })

#paragraph[First column.]
#break(type = "column")
#paragraph[Next column.]
```

A block line break introduces an empty paragraph, which has the height and the
spacing of a paragraph without text:

```mote
#paragraph[Before.]
#break(type = "line")
#paragraph[After.]
```

Named metadata and the shared `properties` object follow the usual merge rules.
The outer `type` must be a string even when properties override it. The merged
value must be one of the three defined types. DOCX ignores an extra attribute
and reports a warning.

A break is invalid inside inline content:

```mote
#paragraph[Before#break()After]
```

A body is invalid:

```mote
#break()[Text]
```

DOCX supports top-level block breaks. Nested breaks can be represented in a
quote or list-item body, but their output is not yet supported and fails
explicitly. Section-related break types will be introduced with explicit
sections; they are not aliases for these three types.

---

Previous: [Document configuration](document-configuration.md) · Next: [Links](links.md) · Index of every page: [llms.txt](../llms.txt)
