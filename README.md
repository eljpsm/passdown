# passdown

A really, really simple Markdown formatter with as few knobs as possible.

## Install

```bash
# Straight from GitHub:
cargo install --git https://github.com/eljpsm/passdown

# With Nix:
nix run github:eljpsm/passdown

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
[[repos.hooks]]
id = "passdown"
name = "passdown check"
language = "system"
entry = "passdown check"
types = ["markdown"]
```

Explicitly named files bypass `ignore` and `.gitignore`, so exclude files in the
hook config instead.

## Configuration

There are exactly two options, read from a `passdown.toml` found by walking
upward from the current directory:

```toml
# Files or directories to skip, in gitignore glob syntax.
ignore = ["vendor/", "CHANGELOG.md"]

# Whether .gitignore and .git/info/exclude entries are used. Default: true.
use_gitignore = true
```

Global Git ignore files and other VCS ignore formats are not read. Directory
walks always skip `.git`, `.hg`, `.svn`, and `.jj` metadata directories.

## Disabling formatting

You can disable an entire file formatting using `passdown-disable-file`.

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

Footnote definitions are written before a disabled region that runs to the end
of the file or defines the same label, so the region does not hide or override
them.

## The style

The style is fixed. Every choice follows three rules:

- One way to write each thing. Where Markdown allows several, passdown picks
  one.
- The rendered page does not change, apart from the punctuation rule below.
- Definitions are written the way they render. Reference links become inline
  links, footnote definitions go at the end, and definitions nothing uses are
  removed.

| Element               | Rule                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| --------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Prose                 | Re-flowed to fill 80 columns (display width, CJK-aware). Long unbreakable tokens such as URLs get their own line and may exceed it.                                                                                                                                                                                                                                                                                                                                               |
| Headings              | ATX everywhere, `#` through `######`. Setext underlines are converted. A heading with a hard break, or with inline HTML or math written across lines, keeps its `===` or `---` underline, since one ATX line cannot hold it.                                                                                                                                                                                                                                                      |
| Unordered lists       | `-` marker at column 0, one space before content. Continuation lines indent two columns.                                                                                                                                                                                                                                                                                                                                                                                          |
| Ordered lists         | `1.` markers at column 0, renumbered sequentially from the first number in the source.                                                                                                                                                                                                                                                                                                                                                                                            |
| Code fences           | Backticks with the language attached: ```` ```rust ````. Minimum three, growing past any backtick run in the content. Tildes when the language contains a backtick.                                                                                                                                                                                                                                                                                                               |
| Code languages        | Required. A fence without one is an unfixable error: both subcommands report it and exit 1, and the block's content is kept verbatim. An indented code block can never carry a language, so it is always this error; convert it to a fence.                                                                                                                                                                                                                                       |
| Punctuation           | Typographic Unicode becomes ASCII in prose: curly quotes to straight quotes; ellipsis to `...`; em dash and horizontal bar to `--`; en dash, Unicode hyphens, and minus sign to `-`; non-breaking spaces and other Unicode whitespace to a space. Soft hyphens and zero-width spaces are removed. Text this would leave empty, such as an `&nbsp;` line or `*&nbsp;*`, keeps them as character references. Code, HTML, front matter, and link and alert titles are never touched. |
| Emphasis              | `*em*` and `**strong**`, or `_em_` as the whole content of either, where `*` would misparse: `**_a_**`.                                                                                                                                                                                                                                                                                                                                                                           |
| Thematic breaks       | `---`, or `***` inside a list item or as the first block, where `---` would misparse.                                                                                                                                                                                                                                                                                                                                                                                             |
| Hard breaks           | A trailing backslash.                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| Links                 | Reference links become inline links. Link definitions are removed.                                                                                                                                                                                                                                                                                                                                                                                                                |
| Footnotes             | Definitions at the end of the document, before an unclosed HTML block that runs to it, in order of first reference, counting references in the text before those in other definitions. Unused ones are removed, including all but the first definition of a repeated label.                                                                                                                                                                                                       |
| Tables                | Padded pipes aligned by display width. Exempt from the 80-column limit.                                                                                                                                                                                                                                                                                                                                                                                                           |
| Math                  | `$...$` and `$$...$$` pass through untouched: no escaping, no punctuation conversion, line breaks kept, indented like inline HTML. A `$$` block alone in a paragraph keeps its fences on their own lines.                                                                                                                                                                                                                                                                         |
| Front matter and HTML | Pass through unchanged. Front matter can be YAML (`---`) or TOML (`+++`). Inline HTML written across lines keeps its line breaks. A continuation line that starts with punctuation or a digit is indented four spaces, which the parser strips, so it cannot start a block.                                                                                                                                                                                                       |
| Blank lines           | Exactly one between blocks, one trailing newline, LF line endings.                                                                                                                                                                                                                                                                                                                                                                                                                |

Formatting is idempotent: `passdown fix` twice always equals `passdown fix`
once.

passdown checks every file it changes. It formats the result again and expects
no change. It renders the file before and after and expects the same page, apart
from the punctuation rule. A file that fails either check is left as written.
Both subcommands report it as an error and exit 1. Wrap the part passdown cannot
format in `passdown-disable` and `passdown-enable`.

## Acknowledgements

passdown is heavily inspired by [hongdown by Hong
Minhee](https://github.com/dahlia/hongdown).

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
