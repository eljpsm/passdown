Inline HTML that spans lines keeps its line breaks <span
class="x">here</span> and the text after it fills the rest of the line as usual.

> In a quote every line of it keeps the marker <span
> class="x">here</span>, and a lazy line gets it <a
href="https://example.com">too</a>.

- In a list item the next line keeps its indent <!-- a comment
  that spans lines --> after it.
- A line inside it that would open a list is not escaped <span title="one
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

The indent counts against the width <span title="x
1">here</span> so the words after it wrap before the eightieth column as usual.
