# Documentation site

The documentation site is published from [docs/html](../html/index.html). Each
page is written there twice, as HTML for a reader and as Markdown for a language
model, at the same path; `llms.txt` lists every page and `llms-full.txt` holds
them all in one file.

The command `cargo site`, the alias of `cargo xtask site`, generates the site.
The sources are these:

- [navigation.json](navigation.json) gives the tabs, groups and pages in reading
  order, and the source of each page.
- The guides in this directory are written for the site. Each begins with
  frontmatter giving its `title` and `description`.
- The language reference is generated from [the specification](../specification/README.md),
  the agent pages from [the skill](../../skills/mote/SKILL.md), and the project
  pages from the documents of the repository. A page generated from another
  document takes its description from the navigation.
- The stylesheet, the script and the Tiempos faces in `docs/html/assets/` are
  authored there; the generator leaves them unchanged and writes every other
  file of `docs/html/`.

A link between sources is written as a relative link between the source files,
so that it works on GitHub as well. The generator rewrites a link to a page of
the site to that page, in HTML and in Markdown, a link to an image to a copy in
`assets/images/`, and a link to any other file of the repository to its address
on GitHub. A link without a target is reported.

A fenced block of the language `cards` draws a grid of cards, one to a line, as
`icon | title | target | description`. A GitHub alert, such as `> [!NOTE]`,
draws a callout.

Each `mote` example of a guide and of the skill is painted by the generator,
and its output is shown beneath it: a page cropped to its marks, or a page without
a body whole. The images are kept in `assets/examples/` with a manifest of the digest
of each source, and an unchanged example keeps its images; `cargo site
--repaint` paints them all again, as after a change to the renderer. Words
after `mote` on the opening fence direct an example: `lua` enables Lua,
`source` shows the source without output, and `docx` marks an example of the
Word output alone, which is neither painted nor held to the native pages.

Every `mote` example of a guide is compiled and rendered by
[the site test](../../tests/site.rs), against the fixtures of the agent skill,
and must produce no warning. The test of the `xtask` crate fails when
`docs/html/` differs from what `cargo site` would write, so that a change to a
guide, the specification or the skill regenerates the site in the same commit.
