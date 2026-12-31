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
definitions, HTML, math, front matter) stays as and where you wrote it.

passdown reads GitHub's Markdown, [directives](#directives) and [definition
lists](#definition-lists). Other syntax, such as `!!!` admonitions, is plain
text to it and gets filled.

| Element          | Rule                                                                                                                                                                                                  |
| ---------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Prose            | Filled to 80 display columns, in footnotes too. A longer word gets its own line. Alert marker lines, and paragraphs with HTML or math across lines, stay as written.                                  |
| Headings         | `#` through `######`.                                                                                                                                                                                 |
| Lists            | `-` and `1.` at the left edge, one space after the marker. Numbers count up from the first.                                                                                                           |
| Emphasis         | `*em*` and `**strong**`, with `_` beside other emphasis or at its inside edge: `**_both_**`. `***both***` stays.                                                                                      |
| Block quotes     | `>` and one space on every line.                                                                                                                                                                      |
| Code             | Backtick fences with the language attached: ```` ```rust ````. Code without a language, so all indented code, stays as written and is an error. For plain text, use `text`.                           |
| Directives       | `:::` blocks stay as written, with everything in them.                                                                                                                                                |
| Definition lists | A term and the `:` lines under it stay as written, with everything in them.                                                                                                                           |
| Tables           | Padded and aligned by display width. May exceed 80 columns.                                                                                                                                           |
| Thematic breaks  | `---`                                                                                                                                                                                                 |
| Hard breaks      | A trailing backslash.                                                                                                                                                                                 |
| Punctuation      | In prose, curly quotes, ellipsis (`...`), em dash and bar (`--`), en dash, hyphens and minus (`-`), wide and non-breaking spaces become ASCII. Soft hyphens and zero-width spaces go. `&nbsp;` stays. |
| Blank lines      | One between blocks, one newline at the end, LF line endings. Tight lists stay tight. Definitions may stay together.                                                                                   |

For every file:

- The page does not change, apart from punctuation. A block that would change
  it, or lose text, is left as written, with a note that does not fail the run.
  A heading's anchor can change with its spacing or punctuation.
- A second run changes nothing.

### Directives

```markdown
:::note
This block stays as written.
:::
```

A block between `:::` lines stays as written. Without a closing line, it runs to
the end of what it is in, which can be the rest of the page. Code in it still
needs a language.

Directives are not in CommonMark or in GitHub's Markdown, where they are text.
passdown leaves them alone because so many tools read them, and filling one
breaks it:

- [Starlight](https://starlight.astro.build/guides/authoring-content/#asides):
  asides
- [Docusaurus](https://docusaurus.io/docs/markdown-features/admonitions):
  admonitions
- [VitePress](https://vitepress.dev/guide/markdown#custom-containers): custom
  containers
- [Pandoc](https://pandoc.org/MANUAL.html#extension-fenced_divs): fenced divs
- [MyST](https://mystmd.org/guide/syntax-overview#syntax-directives): directives
- [remark-directive](https://github.com/remarkjs/remark-directive) and
  [markdown-it-container](https://github.com/markdown-it/markdown-it-container):
  plugins for two common parsers

[A proposal to add them to
CommonMark](https://talk.commonmark.org/t/generic-directives-plugins-syntax/444)
has been open since 2014.

### Definition lists

```markdown
Term
: This list stays as written.
```

A term and its meanings stay as written, with or without a blank line between
them. Code in them still needs a language.

These are not in CommonMark or in GitHub's Markdown either. They come from [PHP
Markdown Extra](https://michelf.ca/projects/php-markdown/extra/#def-list).

On by default:

- [Hugo](https://gohugo.io/configuration/markup/#definitionlist)
- [mdBook](https://rust-lang.github.io/mdBook/format/markdown.html#definition-lists)
- [kramdown](https://kramdown.gettalong.org/syntax.html#definition-lists), and
  so Jekyll
- [Pandoc](https://pandoc.org/MANUAL.html#extension-definition_lists)
- [Quarto](https://quarto.org/docs/authoring/markdown-basics.html#definition-lists)
- [GitLab](https://docs.gitlab.com/user/markdown/#description-lists)

As an extension:

- [Python-Markdown](https://python-markdown.github.io/extensions/definition_lists/),
  and so MkDocs
- [MyST-Parser](https://myst-parser.readthedocs.io/en/latest/syntax/optional.html#definition-lists)

## Acknowledgements

passdown is heavily inspired by [hongdown by Hong
Minhee](https://github.com/dahlia/hongdown).

## License

GPL-3.0-or-later. See [LICENSE](LICENSE). The spec examples in
[tests/spec](tests/spec/README.md) are [CC BY-SA
4.0](https://creativecommons.org/licenses/by-sa/4.0/).
