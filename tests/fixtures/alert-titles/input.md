An alert title keeps its escapes and references, so it reads the same next time:

> [!NOTE] a \\* b
> body

> [!NOTE] a &amp;amp; b &amp;lt;c&amp;gt;
> body

Line breaks stay references, so the title stays on its line:

> [!NOTE] x&#10;&#10;# heading
> body

> [!TIP] a&#13;b
> body

Trailing non-ASCII whitespace stays part of the title, so it is not dropped:

> [!WARNING] &nbsp;
> body

> [!CAUTION] x&nbsp;
> body

A plain title is unchanged, typographic punctuation included:

> [!IMPORTANT] Q&A, path\to *not em* “quoted” — x
> body

