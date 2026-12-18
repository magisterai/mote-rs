# Mote for agents

> How a language model writes Mote, checks its own output, and reads this documentation.

Mote is designed to be written by language models. A model already writes
Markdown well; Mote asks it to add a directive only where Markdown is not enough, and lets it see the result without an office suite.

## Why a model writes Mote well

- **The source is short.** A report is a few dozen lines of Markdown and
  directives rather than a program of hundreds.
- **An edit is a patch.** The source is plain text, so a model revises it with
  the tools it already uses on code: a search, and the replacement of a few
  lines. A changed figure, a new row or a moved slide costs only the tokens of that change. A generated program would have to be rewritten, and an Office file unpacked.
- **Nothing runs but the compiler.** There is no environment to prepare, no
  library to install and no program that fails at run time.
- **A mistake is located.** An invalid source produces one error with its file,
  line and column, and no partial output.
- **The result can be seen.** Mote paints PNG pages itself, in a fraction of a
  second and without an office suite, laid out as Word and PowerPoint lay them
  out. After every change, a model with vision can look at the same pages the recipient will open.

## The loop

An agent that produces a document works in a loop:

1. Write the source.
2. Compile it to PNG: `mote --format png -o pages/report report.mote`.
3. Read every warning printed to standard error, and resolve each one.
4. Look at every page for overflow, overlap, empty space and wrong breaks.
5. Correct the source and repeat; then compile the requested format.

```sh
mote --format png --dpi 96 -o review/page report.mote && ls review/
mote --format docx -o report.docx report.mote
```

> [!IMPORTANT]
> An attribute that Mote does not know is kept without effect, and the only sign
> is a warning. So read the warnings after every change to attributes. A source is finished
> only when it compiles without any.

## The agent skill

The repository holds an agent skill at `skills/mote`, in the open Agent Skills
layout that Claude Code, Codex and other agents read: a short entry page and a
flat set of reference pages, each self-contained. Every example in the skill is
compiled and rendered by the test suite, and must produce no warning.

To make the skill available to Claude Code in every project, link it into the
skills directory of the user:

```sh
ln -s "$PWD/skills/mote" ~/.claude/skills/mote
```

The skill is published on this site as well, beginning with
[the Mote skill](skill.md).

## Reading this site

Every page of this site exists twice, at the same path: as HTML for a person and
as Markdown for a model. The Markdown of a page is reached by replacing `.html`
with `.md`, and its links lead to the Markdown of other pages.

| File | Contents |
| --- | --- |
| `llms.txt` | An index of every page, with a one-line description of each. |
| `llms-full.txt` | Every page in one file. |
| `PAGE.md` | One page as Markdown. |

A model that needs one feature reads `llms.txt`, then the Markdown of the guide
or reference page that covers it. The **Copy page** button at the top of each
page copies its Markdown, to paste into a conversation.

## Inspecting the model

When the output is not what was meant, the document model shows how the source
was understood: which style a paragraph received, which defaults applied, and
what a loop produced.

```sh
mote report.mote > model.json
```

---

Previous: [Rust library](../tools/library.md) · Next: [The Mote skill](skill.md) · Index of every page: [llms.txt](../llms.txt)
