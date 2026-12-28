# Command line

> Every option of the mote command, with examples of each output.

A single invocation of `mote` compiles one source:

```text
mote [--format json|docx|pptx|pdf|png] [-o OUTPUT] [OPTIONS] [SOURCE|-]
```

Mote reads the source from the named file, or from standard input when the name
is `-` or absent. Imports, data files, images and font files resolve relative to
the source file.

## Options

| Option | Effect |
| --- | --- |
| `--format FORMAT` | `json`, the default, `docx`, `pptx`, `pdf` or `png`. |
| `-o`, `--output PATH` | The output file. Required for every format except JSON, which is written to standard output when no path is given. |
| `--dpi N` | The PNG resolution, from 1 to 9600; the default is 72. |
| `--embed-fonts` | Embeds the fonts of the text, for readers who lack them. A DOCX or PPTX then holds every face of each font whose TrueType file permits it, which adds about half a megabyte a font. A PDF always holds its fonts except Helvetica, Times and Courier, and with the option it holds these too. A font that cannot be embedded gives a warning. |
| `--lua` | Enables Lua expressions and `#function` definitions, which are otherwise rejected. |
| `--lua-timeout DURATION` | The time that all Lua of one run can take, such as `500ms`, `10s` or `2m`. The default is `10s`; a negative value removes the limit. |
| `--today DATE` | The date that the binding `today` holds, as `YYYY-MM-DD`. Without it, the local date. |
| `--time SECONDS` | Renders at a time: the binding `time` holds it, and the effects of slide objects are drawn as they stand then. |
| `--frames RATE` | Writes PNG frames at `RATE` frames a second. PNG only, and not with `--time`. |
| `--from SECONDS`, `--to SECONDS` | The first and last times of `--frames`. |
| `--import-path DIRECTORY` | A directory searched for an import not found beside its source. The option can be repeated. |
| `--` | Treats every later argument as a file name. |
| `-h`, `--help` | Prints the usage summary. |

## Examples

```sh
mote report.mote                                          # the document model as JSON
mote --format docx -o report.docx report.mote             # an editable Word document
mote --format pptx -o deck.pptx deck.mote                 # an editable PowerPoint deck
mote --format pdf -o report.pdf report.mote               # PDF laid out by Mote
mote --format png --dpi 144 -o pages/deck deck.mote       # pages/deck-1.png, ...
cat defaults.mote notes.md | mote --format docx -o notes.docx -
mote --lua --lua-timeout 2s --format docx -o summary.docx summary.mote
```

## PNG file names

PNG output writes one image for each page, and a slide is a page. The path `-o pages/note`
produces `pages/note-1.png`, `pages/note-2.png` and so on, and a directory path
produces `page-1.png` within it. With `--frames`, the number of the frame comes
first: `frame-0001.png`, or `frame-0001-2.png` for the second slide of a deck.

## Exit status and messages

An error is written to standard error as `file:line:column: message`; Mote then
exits with status 1 and writes no output file. A warning is written as
`file:line:column: warning: message`, and the output is still written.

> [!WARNING]
> The command trusts its source: a path in the source, relative or absolute, is
> read wherever it leads. A service that compiles a source it does not trust
> uses the [library](library.md), whose file resolver is confined to a root
> directory.

---

Previous: [Metadata, fields and comments](../guides/fields-and-comments.md) · Next: [Rust library](library.md) · Index of every page: [llms.txt](../llms.txt)
