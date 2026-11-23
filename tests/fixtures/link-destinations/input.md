This file holds raw U+0001 and U+007F bytes. A destination with a control
character keeps the angle form: [ctrl](<ab>)
and ![image](<ab>).

A destination that starts with an angle bracket: [lt](<\<a>).

Backslashes before punctuation and at the end: [punct](a\\*), [end](<a\\>),
and a [title](u "a\\").

Entities stay what they decode to: [dest](a&amp;amp;b) and
[title](u "a&amp;amp;b").

A line ending becomes a reference: [dest](a&#10;b) and [title](u "a&#10;# b").

Text equal to a URL that no autolink can hold stays inline:
[http://ab](<http://ab>).

An autolink keeps text that looks like an entity: <http://x?a=1&b;c> and
[http://a&amp;amp;b](http://a&amp;amp;b).

A link with a title never becomes an autolink, or the title would be lost:
[https://example.com](https://example.com "Example site").

A title written across lines keeps its line ending as a reference: [multi](u "x
y").
