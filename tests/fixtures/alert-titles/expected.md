An alert title keeps its escapes and references, so it reads the same next time:

> [!NOTE] a \\* b
> body

> [!NOTE] a &amp;amp; b &amp;lt;c&amp;gt;
> body

Line breaks stay references, so the title stays on its line:

> [!NOTE] x&#xA;&#xA;# heading
> body

> [!TIP] a&#xD;b
> body

Trailing non-ASCII whitespace stays part of the title, so it is not dropped:

> [!WARNING]  
> body

> [!CAUTION] x 
> body

A plain title is unchanged, typographic punctuation included:

> [!IMPORTANT] Q&A, path\to *not em* “quoted” — x
> body
