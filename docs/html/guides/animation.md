# Animation and video

> Effects on slide objects that play in PowerPoint, stills at a given time, and frames for a video.

The objects of a slide can be animated on one clock. An **effect** changes one
object over an interval of seconds from the moment the slide is shown. The same
source plays in PowerPoint, renders as a still at any moment, and renders as the
frames of a video.

## Effects

```mote
#document(body = false, page = { size = "16:9" })
#section(duration = 4)[
  #box(position = { x = inch(0.7), y = inch(0.5), width = inch(12), height = inch(1) },
       animate = { effect = "fade_in", duration = 1 })[
    # Results
  ]
  #line(from = { x = inch(0.7), y = inch(1.6) }, to = { x = inch(12.7), y = inch(1.6) },
        animate = { effect = "wipe_in", from = "left", start = 0.5, duration = 1 })
  #shape(position = { x = inch(0.7), y = inch(2), width = inch(2), height = inch(1) }, fill = "#2563eb",
         animate = { effect = "move", by = { x = inch(8) }, start = 1, duration = 2, easing = "ease_in_out" })
]
```

- `animate` belongs to a box, a shape, a line and a group, and holds one effect
  or a list of them.
- The `effect` is `fade_in`, `fade_out`, `wipe_in`, `wipe_out`, `appear`,
  `disappear`, `move`, `scale` or `rotate`.
- `start` and `duration` are seconds, and `easing` is `linear`, `ease_in`,
  `ease_out` or `ease_in_out`.
- The `duration` of a section, or of a `#slide`, is the length of the animation of
  each of its slides.

## Stills and frames

```sh
mote deck.mote --format pptx -o deck.pptx              # the effects play in PowerPoint
mote deck.mote --format png --time 2.5 -o still        # the slide at 2.5 seconds
mote deck.mote --format png --frames 30 -o frame       # frame-0001.png, frame-0002.png, ...
ffmpeg -framerate 30 -i frame-%04d.png -pix_fmt yuv420p out.mp4
```

A render without `--time` shows every object as authored, which is the proper
check of a layout. A render with `--time` checks one moment.

## Values computed from the time

The binding `time` holds the time of the render, so that any value can depend on
it. A text, a size, a position or a color computed from `time` moves in the
frames of a video, though PowerPoint receives it as fixed.

The older declaration of a deck, `#presentation`, takes a `render_at`: the moment that
a still without `--time` shows.

```mote lua
#presentation(size = "wide", render_at = 2)
#let(height = math.min(time / 2, 1) * 3)

#slide(duration = 2)[
  #shape(position = { x = inch(1), y = inch(6.5 - height), width = inch(1.6), height = inch(height + 0.05) }, fill = "#38bdf8")
]
```

## Reference

- [Animation](../agents/references/animation.md) in the agent skill.
- [Presentations](../language/presentations.md) in the language
  reference.

---

Previous: [Shapes and diagrams](shapes.md) · Next: [Mathematics](mathematics.md) · Index of every page: [llms.txt](../llms.txt)
