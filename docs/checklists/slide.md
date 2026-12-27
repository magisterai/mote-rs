# Page without a body

[Directive index](README.md) · [Presentation properties](attributes/presentations.md) ·
[Presentation extensions](attributes/presentation-extensions.md)

- [x] `body = false` on a [document](document.md) or a [section](section.md); an empty
  page is a slide.
- [x] `title` of a section: the title of its first page. Otherwise the first heading, or
  the slot `title`. PPTX writes it as a placeholder, above the edge where the page does
  not show it.
- [x] `background`: color or `color`, `src`, `fit` property table; that of a section
  replaces that of a layout, and that of a layout the one of the document.
- [x] `layout`: trimmed name, built-in/custom resolution and typed slots; see
  the [layout checklist](layout.md).
- [x] `duration`: a number of seconds, not negative, which `--frames` takes as
  an end. It writes nothing to PPTX.
- [x] `advance_after`: a number of seconds, not negative. PPTX writes it as the
  time after which the slide advances by itself.
- [x] The [header](header.md) and the [footer](footer.md) of the section. PPTX writes
  the footer as a placeholder with a live page number.
- [x] [Notes](notes.md).
- [x] Loose content is stacked within the margins, and placed objects stand where they
  are put. Margins that leave no room are disregarded.
- [x] PPTX divides a source of text alone at its headings of the first level and its
  page breaks.
- [ ] The date field of PowerPoint, hidden slides, masters, themes and transition
  effects.

The [language definition](../specification/pages.md) and
[model tests](../../tests/presentations.rs) cover checked contracts.

## Animation

The objects of a slide are animated on one clock, which starts when the slide
is first shown. The [language definition](../specification/presentations.md#animation)
is covered by [model tests](../../tests/presentations.rs), and the output by
[slide rendering tests](../../tests/presentation_rendering.rs) and
[command-line tests](../../tests/cli.rs). The [wipe tests](../../tests/wipe_effects.rs)
cover the model and the output of `wipe_in` and `wipe_out`.

- [x] `animate` on a [box](box.md), a [shape](shape.md), a [line](line.md) and
  a [group](group.md): one effect, or a list of effects.
- [x] `effect`: fade_in, fade_out, wipe_in, wipe_out, appear, disappear, move,
  scale, rotate.
- [x] `from` of `wipe_in` and `wipe_out`: left, right, top, bottom; left where
  omitted.
- [x] `start`, `duration`: seconds, not negative; a start of zero and a
  duration of half a second where omitted. `appear` and `disappear` take no
  duration.
- [x] `easing`: linear, ease_in, ease_out, ease_in_out.
- [x] `by` of `move`: a displacement of signed `x` and `y` lengths. `by` of
  `rotate`: clockwise degrees. `to` of `scale`: a positive factor.
- [x] The binding `time`: the time of rendering in seconds, in Mote and in Lua.
- [x] The `--time` option of the command line.
- [x] `--frames RATE`, with `--from` and `--to`: numbered PNG frames.
- [ ] Effects started by a click, repetition, reversal, triggers, curved paths,
  colour changes, builds by paragraph and sound have no Mote argument. The
  filters of an effect other than fade and wipe have none.
- [ ] Transition effects between slides have no Mote argument.

A slide rendered without a time is the slide as authored, with every effect
disregarded. At a time, native PDF and PNG draw each object as it stands then:
an object is out of view before its first `fade_in`, `wipe_in` or `appear`, a
`move` is exact, and a faint, enlarged or turned object is drawn as one layer,
so that the parts of a group do not show through one another. An object under
a wipe is clipped at the advancing side of the wipe, within its layer and
after its displacement. PNG resamples an
enlarged or turned layer; PDF keeps its vectors.

PPTX writes the effects as a timing tree in the form PowerPoint itself writes:
every effect starts with the slide after a delay equal to its `start`. A wipe
is the Wipe entrance or exit of PowerPoint from the edge `from`. Easing
is the PowerPoint model of speed gathered and lost over half the duration, and
native output follows the same curve. PowerPoint opens the tree and reports
each effect with its kind, target, duration and path. A value computed from
`time` is fixed when the package is written; PowerPoint does not play it.

PowerPoint opens the [animation case](../../tests/cases/powerpoint-34-animation.mote),
which holds effects and a displaced group, and its export is recorded among the
[Office references](../../tests/office/README.md).

DOCX has no animation; a document shape is written as authored.

Backgrounds have [editable and native captures](../../tests/fixtures/presentation-backgrounds/README.md):
source-relative loading, color fallback, contain/cover/stretch placement, clipping and
foreground layering. A missing source retains the background color and warns.

[Footers and notes](../../tests/fixtures/presentation-fields/README.md), the
[stacking of loose content](../../tests/fixtures/presentation-automatic/README.md) and the
[division of Markdown](../../tests/fixtures/presentation-markdown/README.md) have
captures of their own.
