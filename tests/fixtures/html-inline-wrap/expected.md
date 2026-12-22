A block tag that would wrap to the start of a line stays in the
paragraph <div>*with emphasis*</div> after it.

A comment that would wrap to the start of a line stays in the paragraph
too <!-- note --> after it.

- In a list item, a block tag that would wrap to the start of a line
  stays <p>inline</p>.

> In a quote, a block tag that would wrap to the start of a line stays
> inline <hr> after it.

Tags that cannot open a block mid-paragraph still wrap as usual, like this one
<span>here</span>.

<img src="https://example.com/a/long/path/to/an/image/that/fills/the/line.png"> leads
the paragraph.

In a task item, a comment after the checkbox stays on its line:

- [ ] <!-- todo -->
  `cargo run --release -- --config path/to/a/long/config/file.toml check`
- [ ] <div>xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx</div>
  *w*
- [ ] <img src="x.png">
  [docs](https://example.com/a/very/long/path/to/some/documentation/page/x)
