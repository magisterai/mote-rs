# Bindings and property access

> Typed values, lexical scopes, content references and object and array paths.

[Specification](index.md) · [Checklist](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/let.md)

`#let(name=value, ...)` evaluates named values in source order. It produces no
content and accepts no body. An empty argument list is allowed. Each value is
available to later bindings, including later arguments in the same declaration.
Repeating a name replaces its value in the current scope. A forward reference to
an unknown name is an error.

Values keep their types: strings, numbers, booleans, nil, lengths, colors,
property objects, and arrays. A number is written in decimal digits with an
optional sign and an optional fraction; the digits before the point may be
omitted, so that `.5` is one half. They can supply directive attributes or helper
arguments. `#name` inserts a value as text. Nil inserts no content; at block level,
a declaration or nil value also consumes the next whitespace-only source node.
Objects and arrays use their value text representation; use a property path when
only a particular field should be displayed.

The binding `time` exists in every source. It holds the time in seconds at
which the source is rendered, as [animation](presentations.md#animation)
defines it, and is zero where no time is given. A later `let` may replace it.

The binding `today` exists in every source. It holds a date: the one that the
caller states, with `--today` on the command line, or else the local calendar
date of the compilation, and the date in UTC where the local time zone cannot
be determined. A later `let` may replace it, which fixes the date in the source
itself. A source that reads `today` without a stated date compiles differently
on different days.

```mote
#let(title="Quarterly report", size=pt(12), shade=color("#123456"))
#heading[#title]
#paragraph[#span(size=size, color=shade)[Revenue]]
```

A **scope** is the set of bindings visible at a position. An explicit directive
body creates a child scope: it can read outer values, but declarations within it
remain local. After the body, the outer value is visible again. Attribute values
are evaluated in the surrounding scope before the body begins. Declarations
such as `document`, `font`, and `style` still affect document state; lexical value
scope does not turn them into local formatting defaults.

```mote
#let(name="Outer")
#paragraph[#let(name="Inner")#name]
#paragraph[#name]
```

Markdown headings, emphasis, strong text, lists, quotes, and table cells share
the surrounding scope. Their syntax does not create an explicit directive body.
A Markdown note definition has a child scope and resolves its values at its first
reference; subsequent references reuse that evaluated note content.

A dotted **property path** selects nested object fields. In an expression,
an array segment is a zero-based index: `rows.0.name` selects the first row's
`name`. Missing names, missing properties, out-of-range indices, and traversal
through a scalar value are errors with source locations.

```mote
#let(report={client={name="Acme"}, totals={10,20}}, second=report.totals.1)
#paragraph[#report.client.name: #second.]
```

Content references consume identifier segments only. The final period in
`#report.client.name.` is sentence punctuation. A numeric segment is not consumed
in content: `#rows.0` inserts `rows` followed by literal `.0`. Bind the indexed
value in an expression first, then insert its name as above. Bracket indexing,
operators, and arbitrary expression interpolation are not part of this static
expression subset. A value followed by a bracketed body, as in `#rows[1]`, is an
error, since a value takes no body. The path rules of this section hold
unchanged when [Lua expressions](lua-expressions.md) are enabled.

Helper names and value names occupy separate namespaces. A binding named `upper`
does not replace the `upper(...)` helper. Prefer descriptive names over `true`,
`false`, and `nil`: a direct reference can resolve bindings with those names,
while those tokens remain literals within a compound static expression.

Bindings are evaluation state. They do not appear as declarations in the emitted
document model; only the resulting values and content do.

---

Previous: [Footnotes and endnotes](notes.md) · Next: [JSON data](json-data.md) · Index of every page: [llms.txt](../llms.txt)
