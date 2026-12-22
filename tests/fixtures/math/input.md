# Heading with $E = mc^2$ math

Inline math $x_i + y_2$ keeps its underscores, $a*b*c$ keeps its stars, and
$\frac{1}{2}$ keeps its backslashes.

Punctuation in it stays too: “the value $x_{“quoted”}$” — but not around it.

It costs $5 and $10 today, so dollar_amounts stay prose.

$$
\sum_{i=0}^n x_i \cdot \binom{n}{i}
$$

$$a + b$$

Display math mid-paragraph like $$e^{i\pi} + 1 = 0$$ stays inline.

- a list item with $n_1 + n_2$ math
- another item

> a quote with $\alpha_1$ math

| Formula   | Value |
| --------- | ----- |
| $x_i^2$   | four  |

Math written across lines keeps its line breaks, since a TeX comment runs to
the end of its line: $$
a % c
b
$$ and $x +
y$.
