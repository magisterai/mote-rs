# Footers and notes of slides

These slides cover the footer of the document and those of sections, an empty footer,
page numbers, XML escaping, fractional canvas sizes, a footer of several lines, plain
multiline notes, slides without notes and Lua construction. The mixed case combines
image backgrounds, foreground pictures, tables, shapes, connectors, a chart, a footer
and notes to exercise layering, shape identifiers and package relationships.

Each source retains a model, source/font/image hashes, every canonical PPTX part
(including a nested chart workbook), ordered native geometry and independent PNG
captures. Geometry matches within 1e-8. Notes retain text in notes-slide parts with a
shared notes master; a test verifies that removing notes does not change native slide
geometry. Empty notes create no package parts.
