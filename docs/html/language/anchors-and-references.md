# Anchors and references

> Named ranges, invisible labels, internal links, forward references and displayed page references.

[Specification](index.md) · [Bookmarks](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/bookmark.md) ·
[Labels](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/label.md) · [References](https://github.com/magisterai/mote-rs/blob/master/docs/checklists/ref.md)

An anchor names a document location. `#bookmark("name")[inline content]` preserves
its content and names its range; the inline body is optional. `name` may instead
be named. Optional `kind` and `title` strings provide metadata. An empty bookmark
name is invalid.

`#label("name")` declares an invisible anchor with no body. Its name must be a
nonempty string, supplied positionally or by name. Optional `kind` and `title`
are strings; `number` is a string or number. Label names must be unique across the document, including running stories.
References require an exact declared label name; bookmarks do not satisfy this
requirement. Inherited running stories count as one declaration. Output metadata
uses trimmed names, so avoid names that differ only in surrounding whitespace.
A standalone label attaches to the following block without adding a visible
paragraph. Its title is inferred from that block's text if no title was supplied.
A bookmark's default title is its enclosed text.

`#ref("target")` refers to a label. It has no body. The named `target` form also
accepts an object with `label` or its alias `name`; `label` takes precedence.
Targets may appear later in the document. `kind` selects `title`, `number`, `page`,
or `text`. `display` accepts those values plus `auto`; a non-auto display overrides
kind. The default is auto, which selects the target title when available.

A numbered reference uses number metadata first. Otherwise an explicit `fallback`
string takes precedence over title metadata. If no applicable text is available,
the normalized target name remains visible. Page references resolve the displayed
page number after layout, using the fallback or `?` while the page is unknown.

Markdown `[visible text](#target)` produces an internal reference with its authored
inline text and formatting. That text takes precedence over inferred title metadata.
The explicit `#link` directive retains its external-URL meaning.

All three directives accept a `properties` object using the ordinary flattened
override rules. Positional names/targets override the corresponding property entry;
a primary argument cannot be supplied both positionally and directly by name.
Unknown retained metadata does not imply a rendering effect.

```mote
#paragraph[Continue to #ref("details") on page #ref("details", kind = "page").]
#label("details", title = "Detailed results")
#heading(1)[Results]
#paragraph[A #bookmark("term")[named term] remains ordinary visible text.]
```

The model contains a paragraph with two inline references, a paragraph containing
an invisible label, a heading, and a paragraph with an inline bookmark. References
and labels stay explicit in the model; page numbers are not evaluated there.
Editable reference targets use labels; authored Word bookmarks occupy a separate
namespace. Output behavior and remaining limits are recorded in the checklists.

## Table of contents

`#contents()` has no body and no positional arguments. In its place stands one
paragraph for each heading of the document, before or after it, down to the level
`levels`, a positive integer that is 3 if omitted. It adds no title of its own.

A paragraph has the number of the heading where it has one, the text of the heading
with its formatting but without its notes and its links, and the displayed number of
its page, at a right tab stop at the end of the line to which dots lead. It has the
style `TOC` with the level, `TOC1` for the first. A document may declare these
styles. If one has a right tab stop, the `leader` of that leads to the number, or
nothing if it states none. Otherwise each further level is indented by 11 points and 5 points follow
each paragraph.

`keep_together = true` keeps each entry of the first level on one page with the deeper
entries below it, as if all of them but the last had `keep_with_next`. A group that is
longer than a page is divided. It is off if omitted, as in Word, and has no effect on a
slide.

`contents = false` on a heading leaves it out. A heading that is left out still
counts among numbered headings.

`contents` stands among the paragraphs of a page, a section, a box or a shape, and
nowhere else. On a slide it lists the headings of the slides, without dots.

```mote
#heading(level = 1, contents = false)[Contents]

#contents(levels = 2)

# Results

## Revenue
```

---

Previous: [Sections, headers and footers](sections-and-stories.md) · Next: [Figures and captions](figures-and-captions.md) · Index of every page: [llms.txt](../llms.txt)
