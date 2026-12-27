# Named presentation layouts

> Typed slots, built-in geometry, custom declarations, inheritance and property overrides.

A named layout supplies reusable geometry for a slide. A **slot** is a named
rectangle with a content type and default box properties. The slide supplies
content using `box(slot="name")[...]`, without repeating its position.

## Built-in layouts

Built-ins adapt to the size of the page, and end 60 points above its lower edge, where
the footer stands. Their slots use shrinking text
fit by default. All built-in slots are optional: an omitted slot emits no object.

| Layout | Slots in output order |
| --- | --- |
| `blank` | None |
| `title_slide` | `title` (text), `subtitle` (text) |
| `title_and_content` | `title` (text), `content` (content) |
| `section_header` | `title` (text), `subtitle` (text) |
| `two_column` | `title` (text), `left` (content), `right` (content) |
| `comparison` | `title` (text), `left_title` (text), `left` (content), `right_title` (text), `right` (content) |
| `image_and_caption` | `title` (text), `image` (image), `caption` (text) |
| `chart_and_caption` | `title` (text), `chart` (chart), `caption` (text) |

A text slot accepts the text flow already defined for boxes. An image, table or
chart slot accepts exactly one element of that type. A content slot accepts any
valid box body, and alone accepts a box of several pieces. An empty text or
content assignment is valid; an empty typed-media assignment is not.

```mote
#document(body=false,page={size="16:9"})
#section(layout="two_column")[
  #box(slot="title")[#heading(level=1)[Quarterly review]]
  #box(slot="left")[Revenue increased by 12%.]
  #box(slot="right")[Customer retention improved.]
]
```

## Assignment and overrides

The `layout` of a [section without a body](https://github.com/magisterai/mote-rs/blob/master/docs/specification/pages.md#arguments-of-a-page), or of the
document, is a trimmed text name. A slot name is nonempty trimmed text or a
number converted to text. Slot boxes must be direct children of a slide using a
named layout. Unknown layouts or slots, duplicate assignments and content-type
mismatches are errors. Named-layout slides cannot contain loose content.

An assignment inherits the slot's box properties. Its authored properties replace
matching values; nested property tables merge recursively. Supplying a position
uses the usual position contract, including required width/height and zero x/y
defaults. Slot assignments may omit their body to supply an empty text/content
slot. They may also use `properties` or the Lua constructor `document.box`.

```mote
#section(body=false,layout="title_and_content")[
  #box(slot="content", fill="#eff6ff", text={size=pt(22)})[
    A styled content frame.
  ]
  #box(slot="title")[#heading(level=1)[Summary]]
]
```

The title renders before content even though its assignment occurs later in the
source. Supplied slots follow layout order; ordinary positioned boxes, shapes and
lines then follow in their authored order. The evaluated JSON retains the authored
assignments and order. Resolution creates concrete geometry without mutating that
model.

Mote layouts are authoring constructs. Output materializes editable PPTX objects
and shares their resolved geometry with native PDF/PNG. This does not establish
slide-master inheritance. The following sections define custom declarations.

## Custom declarations and inheritance

`layout` declares a reusable layout and emits no visible content. `name` is
required text or a number converted to text; whitespace is trimmed and the result
must be nonempty. Built-in names are reserved. An optional `based_on` text name
inherits a built-in or custom layout. Forward references are allowed; unknown
parents and cycles are errors. A later declaration with the same name replaces
it in its original declaration position.

The optional body contains only empty `box` slot declarations. Each needs a
nonempty `slot` name, unique within that declaration. A new slot needs a complete
`position`. An inherited slot may omit its position and other properties.

`kind` declares the accepted content: `text`, `image`, `table`, `chart`, or
`content` (also `any`). Omission inherits the parent's kind; a new slot defaults
to content. `required=true` requires the slide to supply that slot. Omission
inherits its required state; a new slot is optional. Explicit `required=false`
makes an inherited required slot optional. These fields belong only to layout
slot declarations, not slide assignments or ordinary boxes.

```mote
#document(body=false,page={size="4:3"})
#layout(name="report", based_on="title_and_content")[
  #box(slot="title", kind="text", required=true,
       fill="#eff6ff", text={color="#2563eb"})
  #box(slot="content", text={size=pt(22)})
]
#section(layout="report")[
  #box(slot="title")[#heading(level=1)[Quarterly report]]
  #box(slot="content")[Revenue increased by 12%.]
]
```

Inheritance merges property tables recursively. Replacing an existing slot
retains its order; new slots append in declaration order. `remove=true` removes
an inherited slot. A removal may contain only `slot` and `remove`: no kind,
required flag, geometry, styling or content. Removing an unknown slot is an error.

```mote
#layout(name="opening", based_on="title_slide")[
  #box(slot="subtitle", remove=true)
  #box(slot="title", text={alignment="center"})
]
#section(body=false,layout="opening")[#box(slot="title")[#heading(level=1)[Annual review]]]
```

A layout may declare a `background`, and inheritance merges its fields. The
background of a section replaces that of the layout as a whole, so that a color alone
suppresses an inherited image, and the background of the layout replaces that of the
document. Image and font resources use the caller's asset resolver and the authoring
source, including values supplied through JSON.

The first heading in a slot, or the content of a slot named `title`, is the title of
the slide in PPTX. Each object of a slide is listed there under the name of its slot.

`properties` overrides the layout's ordinary property arguments after outer type
checks. Its `name` and `based_on` entries do not replace the declaration identity
or parent; those come from their direct arguments.

## Lua and inspection boundaries

Typed JSON values can supply layout names, slot positions and formatting through
the same directive arguments. `document.layout` creates a declaration and returns
nil; it can derive a layout and set metadata. The following opt-in Lua example
inherits all slots from a built-in layout:

```mote
#let(configured=document.layout({name="summary",based_on="title_and_content",background="#f8fafc"}))
#section(body=false,layout="summary")[
  #box(slot="title")[#heading(level=1)[Summary]]
  #box(slot="content")[A reusable layout declared through Lua.]
]
```

Empty `document.box` values retain empty children through Lua and can declare
slots in `document.layout`, including when an empty string body is supplied.

The library model retains ordered layout declarations, slots and optional
required flags. JSON inspection currently retains slide assignments but omits
layout declarations. It is therefore not a complete layout-definition export.

Mote's `based_on` is resolved before output. It does not represent a PresentationML
layout-to-layout property: PPTX retains the established slide/layout/master package
relationships and materializes the resolved objects.

The following examples are intentionally invalid. A required slot must be supplied:

```mote
#layout(name="report",based_on="title_slide")[#box(slot="title",required=true)]
#section(body=false,layout="report")[]
```

Inheritance cannot contain a cycle:

```mote
#layout(name="first",based_on="second")
#layout(name="second",based_on="first")
```

---

Previous: [Presentations and positioned boxes](presentations.md) · Next: [Semantic text formatting](semantic-formatting.md) · Index of every page: [llms.txt](../llms.txt)
