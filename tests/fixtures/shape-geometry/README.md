# Native shape geometry captures

The `kinds` source covers the thirty-eight further presets and the kinds that
an argument adjusts; its pictures were written by the native painter and
inspected, and Word draws the same shapes in the shape-kinds Office probe.
Three more frozen sources cover ten presets, cloud outline and decoration paths,
rotations, flips, opacity, solid/dashed/dotted/borderless outlines, layered and
unblurred shadows, page anchoring, labels, pending paragraph spacing, page breaks,
and zero dimensions. These cases intentionally contain no shape text: text layout
is a separate capability. Source and PNG hashes guard each capture.

All path coordinates match within 1e-8 points (observed maximum 2.3e-13), with
matching fills, alpha, stroke widths and patterns. All four native PDF pages were
inspected at 144 DPI. Three were pixel-exact; `effects`, before its shadows took the
measures of Office, differed at three pixels, by at most 4/255. The PDF painter retains five-decimal polygon fill coordinates,
two-decimal stroke coordinates, and three-decimal color/opacity values.

The independent 72-DPI PNG comparison allows rasterizer edge differences. Preset
joins observed a maximum channel difference of 107 and foreground mean 0.427,
with 79 pixels exceeding 64; tests cap these at 112, 1.0 and 90 respectively.
Other cases stay below maximum 56 and foreground mean 12 with no pixels exceeding
64. Every page was also visually inspected. PDF/PNG painting remains independent.

In both painters the dashes of an outline run on round its corners and end with
the cap of its stroke. Matching these captures does not establish Word
conformance by itself. Word's own export of `effects`, painted at 144 DPI,
differed from the native PDF at four of its pixels and from the native PNG at
nine; the other cases remain unreviewed there.
