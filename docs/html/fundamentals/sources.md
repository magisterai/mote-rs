# Writing a source

> How Markdown and directives combine in one source, and what a directive is made of.

A Mote **source** is UTF-8 text. Ordinary text and Markdown give the content,
and a **directive** gives anything that Markdown cannot say. This page introduces the parts of a directive in the order you write them.

## Markdown is already Mote

Mote accepts the Markdown that documents normally use, unchanged: headings, paragraphs separated by blank lines, `**strong**`, `_emphasis_`,
`~~struck~~`, `` `code` ``, bulleted and numbered lists, task lists,
`>` quotations, pipe tables, links, images and footnotes.

```mote
# Field notes

The survey covered **three sites** over _two seasons_.

> The northern site flooded in March.

1. Map the sites.
2. Sample the soil[^method].

[^method]: Three cores at each site.
```

A source written entirely in Markdown is a valid Mote document and produces a finished file without any changes. Each of these forms is shorthand for a directive, as
[Markdown and directives](markdown.md) shows.

## A directive

A **directive** begins with `#` immediately followed by its name. A **content
body** in square brackets holds content: text, Markdown and further directives.

```mote
#paragraph[Revenue increased by #strong[12%] in the second quarter.]
```

The brackets mark the body and are not part of the text. A directive can appear in the middle of a line, as `#strong[12%]` does above, and each nested body closes with its own bracket.

> [!NOTE]
> At the start of a line, `#` followed by a space is a Markdown heading, while
> `#` followed by a name is a directive. `# Results` is a heading and
> `#heading(level = 1)[Results]` is the same heading written as a directive.

## Arguments

An **argument** is a value given to a directive in parentheses, written
`name = value` and separated by commas. A trailing comma is allowed, and the
arguments can run over several lines.

```mote
#paragraph(
  alignment = "center",
  spacing = { before = pt(6), after = pt(12) },
)[Prepared for the board.]
```

The parentheses come immediately after the name, and the body immediately after
the parentheses. A directive can have arguments only, a body only, or both:

```text
#name(arguments)
#name[content]
#name(arguments)[content]
```

Each directive defines the arguments it accepts. An argument it does not know
is kept in the document model without effect, and a warning names it; an
argument with an invalid value, such as `alignment = "middle"`, is an error.

## Styles by name

A quoted name after a directive applies a named **style**. The name goes on the same line as the directive:

```mote
#style "Lead" extends "Normal" (run = { size = pt(14), italic = true })

#paragraph "Lead"[One clear signal. A planet worth weighing.]
```

Styles are introduced in [Styles and defaults](styles.md).

## Declarations

Some directives produce no content and instead configure what follows: `#document` sets the page, `#style` declares a style, `#set` gives
defaults, `#font` names a typeface, `#let` binds a value, and `#import` brings in
another source. A declaration is usually written at the top of a source, before
the text it governs.

```mote
#document(page = { size = "a4" })
#let(client = "Acme")

# Report for #client

The page is A4.
```

Text flows from page to page, and a line of `+++` begins a new one. A document can also
consist of pages that hold only what is put on them, as slides do; the guide to
[pages](../guides/pages.md#a-cover-and-other-pages-without-a-body) introduces them.

The form `#client` inserts the value bound to the name `client`. The [Values](values.md) page covers the kinds of value.

## Escapes

In content, a backslash makes the next character literal: `\#` for a hash,
`\*` for an asterisk, `\]` for a closing bracket and `\\` for a backslash.

```mote
#paragraph[Write \#strong[text\] to show the syntax.]
```

The paragraph reads “Write #strong[text] to show the syntax.”

## Errors

An unterminated body, an unknown directive or an invalid value stops
compilation. The error names the file, the line and the column, and no output is
written:

```text
report.mote:2:1: missing closing ']' for content body
```

The [language reference](../language/syntax-and-values.md) gives the
exact rules of the syntax.

---

Previous: [Quickstart](../quickstart.md) · Next: [Markdown and directives](markdown.md) · Index of every page: [llms.txt](../llms.txt)
