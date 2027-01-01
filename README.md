# passdown

A really, really simple Markdown formatter with as few knobs as possible.

## Install

```bash
# Straight from GitHub:
cargo install --locked --git https://github.com/eljpsm/passdown

# With Nix:
nix profile add github:eljpsm/passdown

# From a clone (installs to ~/.cargo/bin):
make install
```

Prebuilt Linux binaries are on the [releases
page](https://github.com/eljpsm/passdown/releases).

## Usage

```bash
# Format the directories in place. Prints "fixed: <path>" for each
# file it rewrites.
passdown fix
passdown fix docs README.md
# Check the directories for issues, exit 1 on issues.
passdown check
```

Directories are searched for `.md` and `.markdown` files. A file you name is
always formatted, whatever its type and even if ignored.

| Exit code | Description                                            |
| --------- | ------------------------------------------------------ |
| `0`       | Clean, no issues found.                                |
| `1`       | Issues found (unformatted files or unfixable errors).  |
| `2`       | Operational failure (unreadable file, invalid config). |

### Staged files only

```bash
git diff --cached --name-only --diff-filter=ACMR -z -- '*.md' '*.markdown' \
  | xargs -0 -r passdown check
```

Keep `-r`: with nothing staged, xargs would otherwise run `passdown check` with
no arguments and walk the whole tree. xargs reports any failure as exit 123, so
use a hook runner when the exit code matters. With
[prek](https://github.com/j178/prek):

```toml
[[repos]]
repo = "local"

[[repos.hooks]]
id = "passdown"
name = "passdown check"
language = "system"
entry = "passdown check"
types = ["markdown"]
```

The hook names every file, so exclude files in the hook config.

## Configuration

There are exactly two options, read from a `passdown.toml` found by walking
upward from the current directory:

```toml
# Files or directories to skip, in gitignore glob syntax, without `!`.
ignore = ["vendor/", "CHANGELOG.md"]

# Whether .gitignore and .git/info/exclude entries are used. Default: true.
use_gitignore = true
```

GitHub shows every line break in issues and pull requests, so add their
templates to `ignore`.

Global Git ignore files and other VCS ignore formats are not read. Directory
walks always skip `.git`, `.hg`, `.svn`, and `.jj` metadata directories.

## Only GitHub's Markdown

passdown reads GitHub's Markdown and nothing else, on purpose. There are no
options for others. The one extra is `+++` front matter, which GitHub shows as
text.

These are the features it knows beyond standard Markdown:

| Feature            | passdown                               | GitHub's description                                                                 |
| ------------------ | -------------------------------------- | ------------------------------------------------------------------------------------ |
| Tables             | Aligns them                            | [GFM spec][tables]                                                                   |
| Task lists         | Keeps text on the line of the checkbox | [GFM spec][tasks]                                                                    |
| Strikethrough      | Leaves the markers as written          | [GFM spec][strikethrough]                                                            |
| Bare links         | Leaves them as written                 | [GFM spec][bare-links]                                                               |
| Footnotes          | Fills them                             | [GitHub Docs][footnotes]                                                             |
| Alerts             | Leaves the marker line as written      | [GitHub Docs][alerts]                                                                |
| Emoji codes        | No line break before one               | [GitHub Docs][emoji]                                                                 |
| `<picture>`        | No line break before `<source>`        | [GitHub Docs][picture], [GFM spec][html-blocks]                                      |
| Math               | Leaves it as written                   | [GitHub Docs][math]                                                                  |
| Wiki links         | Keeps them on one line                 | [GitHub Docs][wiki-links], for MediaWiki pages only. They work in Markdown ones too. |
| `---` front matter | Leaves it as written                   | [GitHub Blog][front-matter]                                                          |

passdown does not promise to follow what GitHub does beyond these pages.

[tables]: https://github.github.com/gfm/#tables-extension-
[tasks]: https://github.github.com/gfm/#task-list-items-extension-
[strikethrough]: https://github.github.com/gfm/#strikethrough-extension-
[bare-links]: https://github.github.com/gfm/#autolinks-extension-
[html-blocks]: https://github.github.com/gfm/#html-blocks
[footnotes]: https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax#footnotes
[alerts]: https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax#alerts
[emoji]: https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax#using-emojis
[picture]: https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax#the-picture-element
[math]: https://docs.github.com/en/get-started/writing-on-github/working-with-advanced-formatting/writing-mathematical-expressions
[wiki-links]: https://docs.github.com/en/communities/documenting-your-project-with-wikis/editing-wiki-content#adding-links
[front-matter]: https://github.blog/news-insights/viewing-yaml-metadata-in-your-documents/

Syntax of other tools is plain text to it: directives (`:::note`), admonitions
(`!!!`), definition lists, template tags (`{% %}`, `{{< >}}`). It gets filled
without a warning, which can break it on your site. Put
[`passdown-disable`](#disabling-formatting) around it, or
[`ignore`](#configuration) the whole file:

```markdown
<!-- passdown-disable -->

:::note
This block stays as written.
:::

<!-- passdown-enable -->
```

## Disabling formatting

`passdown-disable-file` leaves everything after it as written. Put it first to
disable a whole file. Line endings still become LF, and blank lines at the end
go.

```markdown
<!-- passdown-disable-file -->
```

You can disable formatting for a region of a file using `passdown-disable` and
`passdown-enable`.

```markdown
<!-- passdown-disable -->

anything     here keeps
its exact formatting

<!-- passdown-enable -->
```

These comments work only outside lists and block quotes.

## The style

This is all passdown rewrites. Everything else (escapes, links and their
definitions, HTML, math, front matter between `---` or `+++` lines) stays as and
where you wrote it.

| Element         | Rule                                                                                                                                                                                                  |
| --------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Prose           | Filled to 80 display columns. A longer word gets its own line. Paragraphs with a tag, comment or formula across lines stay as written.                                                                |
| Headings        | `#` through `######`.                                                                                                                                                                                 |
| Lists           | `-` and `1.` at the left edge, one space after the marker. Numbers count up from the first.                                                                                                           |
| Emphasis        | `*em*` and `**strong**`, with `_` beside other emphasis or at its inside edge: `**_both_**`. `***both***` stays.                                                                                      |
| Block quotes    | `>` and one space on every line.                                                                                                                                                                      |
| Code            | Backtick fences with the language attached: ```` ```rust ````. Code without a language, so all indented code, stays as written and is an error. For plain text, use `text`.                           |
| Tables          | Padded and aligned by display width. May exceed 80 columns.                                                                                                                                           |
| Thematic breaks | `---`                                                                                                                                                                                                 |
| Hard breaks     | A trailing backslash.                                                                                                                                                                                 |
| Punctuation     | In prose, curly quotes, ellipsis (`...`), em dash and bar (`--`), en dash, hyphens and minus (`-`), wide and non-breaking spaces become ASCII. Soft hyphens and zero-width spaces go. `&nbsp;` stays. |
| Blank lines     | One between blocks, one newline at the end, LF line endings. A byte order mark at the start goes. Tight lists stay tight. Definitions may stay together.                                              |

For every file:

- The page does not change, apart from punctuation. A block that would change
  it, or lose text, is left as written, with a note that does not fail the run.
  A heading's anchor can change with its spacing or punctuation.
- A second run changes nothing.

### Why

The goal is text without surprises. People who work on it together know what to
expect, and can type it again.

- **Code needs a language.** It is easy to forget, and then the block is plain
  grey on GitHub, [without
  highlighting](https://docs.github.com/en/get-started/writing-on-github/working-with-advanced-formatting/creating-and-highlighting-code-blocks#syntax-highlighting).
  `text` says that you meant it to be plain.
- **Punctuation is ASCII.** Apple devices and AI agents often put in curly
  quotes, em dashes and ellipsis characters. Many keyboards have no key for
  them, so the next person cannot easily type them. Letters with accents, other
  scripts and emoji stay.

## Acknowledgements

passdown is heavily inspired by [hongdown by Hong
Minhee](https://github.com/dahlia/hongdown).

## License

GPL-3.0-or-later. See [LICENSE](LICENSE). The spec examples in
[tests/spec](tests/spec/README.md) are [CC BY-SA
4.0](https://creativecommons.org/licenses/by-sa/4.0/).
