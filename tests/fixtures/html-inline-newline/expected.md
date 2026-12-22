A paragraph with inline HTML that spans lines stays as written <span
class="x">here</span>, the text after it included.

> In a quote every line of it keeps the marker <span
> class="x">here</span>, and a lazy line gets it <a
> href="https://example.com">too</a>.

- In a list item the next line keeps its indent <!-- a comment
  that spans lines --> after it.
- A line inside it that would open a list stays too <span title="one
  2. two">here</span>.

> - > Nested containers <span
>   > class="x">stack</span> their prefixes.

A [link with <span
class="x">HTML</span> in its text](https://example.com) and an ![image <span
class="x">alt</span>](i.png).

A hard break after it <span
class="x">ends</span>\
the line.

Setext <span
class="x">heading</span>
========================

A level two <a
href="https://example.com">heading</a>
------------------------------------

> Setext in a <span
> class="x">quote</span>
> ---

- Setext in a <span
  class="x">list item</span>
  ===

A lazy line in a quote cannot underline it:

> a <span title="x
===
">z</span>

Nor in a list item:

- a <span title="x
===
">z</span>

Continuation lines indented past three columns cannot open a block <span title="x
    - y
    ===
    # y">z</span> and <!-- x
    1. y --> either.

A line of other whitespace inside it is not blank <b t="x
 
y">z</b> and the paragraph goes on.

The words after it are not filled <span title="x
1">here</span> so a line of them that goes past the eightieth column does not wrap.
