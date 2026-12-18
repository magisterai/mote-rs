# Mathematics

> Inline and display equations in a bounded LaTeX grammar, editable in Word and PowerPoint.

An equation is written in LaTeX notation. Word and PowerPoint receive it as an
editable Office equation, and the PDF and PNG output typesets it with a
mathematical font.

## Inline and display equations

An equation between single dollar signs, or between `\(` and `\)`, is set inline with the text. An equation between `\[` and `\]` is displayed on a line of its own.

```mote
The identity $x^2 + y^2 = r^2$ holds on the circle.

\[ \frac{a + b}{c} = \sum_{i=1}^{n} x_i \]
```

A dollar sign before a digit or a space is ordinary text, so `$25` is a price.

## The directive

The `#math` directive takes the equation as a string, in which each backslash is
doubled, and accepts `display` and `size`.

```mote
#math("\\int_0^1 x^2 \\, dx = \\frac{1}{3}", display = true, size = pt(14))
```

## The grammar

The grammar is bounded, and is not a full TeX language. It covers:

- Groups, subscripts and superscripts: `x_{i}^{2}`.
- Fractions and roots: `\frac`, `\binom`, `\sqrt[3]{x}`.
- Large operators with limits: `\sum`, `\prod`, `\int`, `\oint`, `\lim`.
- Greek letters, relations, arrows and set symbols.
- Named functions such as `\sin`, `\log` and `\operatorname`.
- Delimiters that grow, `\left( ... \right)`, and accents such as `\hat` and
  `\vec`.
- The environments `matrix`, `pmatrix`, `bmatrix`, `cases`, `aligned` and their
  relatives.

```mote
\[ A = \begin{pmatrix} a & b \\ c & d \end{pmatrix}, \qquad
   |x| = \begin{cases} x & x \ge 0 \\ -x & x < 0 \end{cases} \]
```

An unknown command is shown by its name, with a warning.

> [!NOTE]
> The PDF and PNG output typesets equations with Cambria Math, the font of Word
> and PowerPoint, or else STIX Two Math. Where neither is available, the
> equation appears as its source text, with a warning.

## Reference

- [Mathematics](../language/mathematics.md) in the language reference.

---

Previous: [Animation and video](animation.md) · Next: [Metadata, fields and comments](fields-and-comments.md) · Index of every page: [llms.txt](../llms.txt)
