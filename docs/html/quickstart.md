# Quickstart

> Build the executable, write a first source, render it to Word, PDF and PNG, and give it a house style.

This quickstart turns a plain Markdown file into an editable Word document in five steps, then adds typography without changing the Markdown.

## 1. Build Mote

Mote is a single Rust executable with nothing else to install. With Rust and
Cargo available, the repository builds it:

```sh
git clone https://github.com/magisterai/mote-rs.git
cd mote-rs
cargo install --path .
```

The command places `mote` on the `PATH`. The command `cargo build --release`
instead leaves it at `target/release/mote`.

## 2. Write a source

A Mote source is a text file, usually with the extension `.mote`; a `.md` file works just as well. Save the following as `summary.mote`:

```mote
# Observing run summary

The southern array recorded **118 clear nights**, with nine transits of
MTS-0412 b.

- Schedule radial-velocity follow-up for spring 2027.
- Extend monitoring to the shallower 4.07-day signal.

| Target | Period | Status |
| :--- | :--- | :--- |
| MTS-0412 b | 11.82 days | Candidate |
| MTS-1187 b | 3.51 days | Confirmed |
```

The file contains no directives at all. Headings, emphasis, lists and tables are
written as in any Markdown document.

## 3. Render it

```sh
mote --format docx -o summary.docx summary.mote   # an editable Word document
mote --format pdf -o summary.pdf summary.mote     # PDF pages laid out by Mote
mote --format png -o summary summary.mote         # summary-1.png, summary-2.png, ...
```

The Word document has a real heading style, a real bulleted list and a real
table. The PDF and PNG pages are laid out and painted by Mote itself, without
Word or LibreOffice, as Word would lay them out.

![The unchanged Markdown rendered by Mote as a document page.](assets/images/plain-1.png)

> [!NOTE]
> Without `--format`, Mote prints the **document model** as JSON: the evaluated
> structure of the source, before any layout. The model shows how a source was
> understood, which is useful when the output is not what was meant.

## 4. Look, and correct

Writing in Mote is a loop: render PNG pages, look at them, and change the source. An invalid source stops compilation with one error, the exit status is
1, and no output file is written:

```text
summary.mote:9:31: alignment must be one of left, center, right, justify
```

A **warning** reports something that rendered other than as written: an
attribute without effect, a substituted font, or text cut off at the edge of a
box. A warning does not stop the output and is easy to miss, so read each one. A misspelt attribute name produces a warning like this:

```text
summary.mote: warning: DOCX ignores span.colour; the name has no Word mapping (summary.mote:3:1)
```

## 5. Give it a house style

Typography is best kept separate from the text. Save the following declarations as
`defaults.mote`:

```mote
#document(page = { size = "a4" }, margin = { top = cm(2.5), bottom = cm(2.5), left = cm(2.2), right = cm(2.2) })
#style "Normal" (run = { font = "Helvetica", size = pt(11), color = "#1f2633" })
#style "Heading1" extends "Normal" (run = { size = pt(26), bold = true, color = "#14213d" }, paragraph = { spacing = { after = pt(12) } })
#set paragraph(spacing = { after = pt(8) })
#set table(
  width = cm(16.6),
  cell = { margin = { vertical = pt(6), horizontal = pt(9) } },
  borders = { all = { style = "none" }, inside_h = { width = pt(0.5), color = "#d5dbe8" } }
)
```

To apply the defaults, put them before the text. The text file itself is not changed:

```sh
cat defaults.mote summary.mote | mote --format docx -o summary.docx -
```

The name `-` reads the source from standard input. A source can also begin with `#import("defaults")`, which applies the declarations of `defaults.mote`
beside it.

![The same Markdown with typography and table defaults.](assets/images/defaults-1.png)

## Next steps

- [Writing a source](fundamentals/sources.md): How Markdown and directives combine, and what a directive is made of.
- [Styles and defaults](fundamentals/styles.md): Named styles, inheritance, and defaults for every element of a kind.
- [Slide decks](guides/slides.md): The same language, laid out as slides and saved as PowerPoint.
- [Command line](tools/cli.md): Every option of the mote command.

---

Previous: [Introduction](index.md) · Next: [Writing a source](fundamentals/sources.md) · Index of every page: [llms.txt](llms.txt)
