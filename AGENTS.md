# AGENTS.md

## What this is

A really, really simple Markdown formatter with as few knobs as possible. Two
subcommands (`fix`, `check`), two config options (`ignore`, `use_gitignore` in
`passdown.toml`), and a fixed output style documented in
[README.md](./README.md).

The style is deliberate and settled. Do not add configuration options for it.

## How it formats

It copies the author's text and rewrites only what the style names. Then it
compares the page of each block before and after. A block whose page would
change is left as written, with a note.

- Prefer a block left as written over a special case. Add a case only for
  something real documents do.
- The comparison decides what is safe. Do not teach the writer what is dangerous
  in Markdown. Ask the parser.
- Mark code that is there only for GitHub with `// GitHub: <what GitHub does>`.
  Each case has a row with its reference in the README's table. It only leaves
  text as it is, and never rewrites it into something else.
- A rule that changes the page on purpose has to be declared in the comparison.

## Tests

`cargo test` covers fixtures, the examples of the Markdown specs, and random
documents from fixed seeds. All of them go past one judge: same page, stable, no
text lost. The judge shares no code with the comparison the formatter makes.
Keep it that way, or a bug in one hides in the other. These tests are in
`src/format/tests`. A test of one module's own parts stays in that module.

- `make bless` rewrites the expected files. Read the diff before you commit it.
- A test counts how many spec examples are left as written. A parser update that
  raises the number has broken something. Do not raise it to make the test pass.
- `make corpus` runs the judge on real documents. Run it after a change to the
  formatter. CI runs it when the parser changes.

## Commands

Common tasks live in the [Makefile](Makefile).

To run unit tests matching a name, use cargo directly: `cargo test escape`.

## Hooks

`make hooks` installs the git hooks defined in [prek.toml](prek.toml). On
commit, prek's builtin file checks. On push, those plus `cargo fmt --check`,
`make lint`, `cargo test`, and the self-check on this repo's own Markdown. CI
runs the same set.

## Releases

Bump the version in Cargo.toml, commit, then `make release`. It tags
`v<version>` and pushes the tag. CI runs goreleaser, which cross-compiles with
cargo-zigbuild and attaches the binaries to a GitHub release. The changelog is
the commit log since the last tag, so no CHANGELOG.md exists.

## Writing style

Applies to code comments, commit messages, and any prose you add (docs, READMEs,
this file).

- Aim for brutal simplicity. Say the thing in the fewest words that still carry
  it. Cut any sentence that does not change what the reader does.
- No em-dashes. Use a period, a comma, or parentheses.
- Plain ASCII only. No smart quotes, no arrows, no box-drawing or decorative
  characters. A hyphen is a hyphen.
- No ASCII section dividers in comments. Drop rules of dashes or equals signs
  (`// -----`, `// =====`) and `--- wrapped ---` headers. Start the text
  directly.
- Comment on why, not what. The code already says what it does. Skip comments
  that restate the next line.
- No filler. Drop "simply", "just", "basically", "of course", "note that", and
  similar throat-clearing.
- State facts flat. Skip hype words like "powerful", "seamless", "robust",
  "blazing fast".
- One idea per sentence. Short sentences over long ones joined by commas.
