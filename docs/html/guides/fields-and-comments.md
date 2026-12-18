# Metadata, fields and comments

> Document properties, checkboxes, Word fields and review comments.

A document carries more than its visible text: properties such as its title and
author, controls that a reader can tick, fields that Word computes, and comments
for a reviewer. These features mainly apply to the editable Word output.

## Metadata

The `#metadata` declaration sets document-wide properties. Word receives the
`title` and the `author`, and PowerPoint the `title`.

```mote
#metadata(title = "Quarterly review", author = "Ada Lovelace", subject = "Finance")

# Quarterly review

The properties of the file name its title and its author.
```

## Checkboxes

A `#checkbox` is an inline control that the reader of a Word document can tick.

```mote docx
Approved #checkbox(checked = true, name = "approval").
Archived #checkbox(name = "archive").
```

In PDF and PNG output a checkbox is drawn as `[x]` or `[ ]`, with a warning. A
task list, written `- [x] item`, draws its boxes in every output.

## Fields

A `#field` inserts a Word field by name, which Word evaluates when the document
is opened. Page numbers have their own directive, `#page_number()`, which every
output evaluates.

```mote docx
Saved on #field("SAVEDATE"), in the file #field("FILENAME").
```

## Comments

A `#comment` attaches a review comment to its body. The body stays in the text,
and Word shows the comment in the margin.

```mote docx
The margin rose to #comment(author = "Ada", initials = "AL")[41%] in the quarter.
```

## Reference

- [Controls, fields, comments and metadata](../language/annotations.md)
  in the language reference.

---

Previous: [Mathematics](mathematics.md) · Next: [Command line](../tools/cli.md) · Index of every page: [llms.txt](../llms.txt)
