//! The formatter. It copies the author's text and rewrites only what the
//! style names: whitespace, markers, and typed punctuation.
//!
//! `document` cuts a document into its top-level blocks. `block` and `inline`
//! write each one, with the text that `source` finds. `page` says what a
//! block looks like. A block that would look different once formatted is left
//! as written, which is also what happens to every case the rules do not
//! think of.

mod block;
mod document;
mod inline;
mod normalize;
mod page;
mod source;
mod table;

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use comrak::{Arena, Options, parse_document};

use crate::diagnostics::{DiagKind, Diagnostic, Severity};
use document::{Block, join, write_blocks};
use page::pages;

/// Formatted output plus diagnostics located against the input.
pub(crate) struct FormatResult {
    pub(crate) output: String,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

/// Format one Markdown document. The output renders the same as the input,
/// apart from the punctuation rule, and formats to itself.
pub(crate) fn format_document(input: &str) -> FormatResult {
    let text = clean_input(input);
    let result = format_blocks(&text);
    // `format_blocks` settles the blocks it changed. A block left as written
    // has to be left as written the next time too, which can hang on its
    // neighbors.
    let any_left = result
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.kind == DiagKind::LeftAsWritten);
    if any_left && format_blocks(&result.output).output != result.output {
        return file_left_as_written(text, result.diagnostics);
    }
    result
}

/// Strip leading BOMs and normalize line endings to LF, so no line holds
/// a `\r`. A missing last line ending stays missing: with one, an unclosed
/// fence can gain a line.
fn clean_input(input: &str) -> String {
    let input = input.trim_start_matches('\u{feff}');
    input.replace("\r\n", "\n").replace('\r', "\n")
}

/// How often to go back to the source of blocks that come out wrong before
/// giving up on the document.
const ROUNDS: usize = 16;

/// Write every block, then compare the page and go back to the source of
/// each block that changed it, until none does.
fn format_blocks(text: &str) -> FormatResult {
    let arena = Arena::new();
    let root = parse_document(&arena, text, &options(text));
    let mut blocks = write_blocks(text, root);
    let (output, _) = join(&blocks);
    if output == text {
        return finished(output, blocks);
    }

    let starts: Vec<usize> = blocks.iter().map(|block| block.line).collect();
    let before = pages(text, root, &starts);
    for round in 0..ROUNDS {
        let (output, starts) = join(&blocks);
        let bad = bad_blocks(&blocks, &before, &output, &starts);
        if !bad.contains(&true) {
            return finished(output, blocks);
        }
        let blamed = blame(&blocks, &bad, 1 << round);
        if blamed.is_empty() {
            break;
        }
        for i in blamed {
            blocks[i].leave_as_written();
        }
    }
    file_left_as_written(text.to_string(), all_diagnostics(blocks))
}

/// Tells for each block whether it came out wrong: its page is not the one it
/// had `before`, or a second run would change it again. In `output` the
/// blocks start on `starts`.
fn bad_blocks(blocks: &[Block], before: &[String], output: &str, starts: &[usize]) -> Vec<bool> {
    let arena = Arena::new();
    let root = parse_document(&arena, output, &options(output));
    let second_run = write_blocks(output, root);
    let after = pages(output, root, starts);
    let settled = |i: usize| {
        second_run
            .binary_search_by_key(&starts[i], |block| block.line)
            .is_ok_and(|found| second_run[found].formatted == blocks[i].formatted)
    };
    (0..blocks.len())
        .map(|i| before[i] != after[i] || blocks[i].changed() && !settled(i))
        .collect()
}

/// Which blocks to go back on.
///
/// One block can turn others bad: the ones after it, or any that use a
/// definition in it. So blame goes to the first `limit` changed blocks of the
/// first `limit` runs of bad ones, and the caller starts with a limit of one.
/// A run without changes waits for the others. If all are like that, the
/// cause is a neighbor: the last changed block before the run, or else the
/// first one after it.
fn blame(blocks: &[Block], bad: &[bool], limit: usize) -> BTreeSet<usize> {
    let changed = |&i: &usize| blocks[i].changed();
    let all: Vec<usize> = (0..blocks.len()).collect();
    let (with_changes, without): (Vec<&[usize]>, Vec<&[usize]>) = all
        .chunk_by(|&a, &b| bad[a] == bad[b])
        .filter(|run| bad[run[0]])
        .partition(|run| run.iter().any(changed));

    if with_changes.is_empty() {
        let neighbor = |run: &&[usize]| {
            let before = (0..run[0]).rev();
            let after = run[0] + run.len()..blocks.len();
            before.chain(after).find(changed)
        };
        return without.iter().take(limit).filter_map(neighbor).collect();
    }
    with_changes
        .iter()
        .take(limit)
        .flat_map(|run| run.iter().copied().filter(changed).take(limit))
        .collect()
}

fn finished(output: String, blocks: Vec<Block>) -> FormatResult {
    FormatResult {
        output,
        diagnostics: all_diagnostics(blocks),
    }
}

fn all_diagnostics(blocks: Vec<Block>) -> Vec<Diagnostic> {
    blocks
        .into_iter()
        .flat_map(|block| block.diagnostics)
        .collect()
}

/// The whole document as written, for when no single block is to blame.
fn file_left_as_written(text: String, mut diagnostics: Vec<Diagnostic>) -> FormatResult {
    diagnostics.retain(|diagnostic| diagnostic.severity() == Severity::Error);
    diagnostics.insert(
        0,
        Diagnostic {
            line: 1,
            col: 1,
            kind: DiagKind::FileLeftAsWritten,
        },
    );
    FormatResult {
        output: text,
        diagnostics,
    }
}

/// The parser configuration is part of passdown's output contract: only the
/// extensions the fixed style supports, autolink off (bare URLs stay text),
/// smart punctuation off (we enforce the exact reverse). The front matter
/// delimiter comes from the document itself: `+++` (TOML) when the first
/// line is exactly that, `---` (YAML) otherwise. comrak takes only one.
///
/// The parse options keep definitions and escapes in the tree, where the
/// author wrote them. Without them source positions have gaps.
fn options(input: &str) -> Options<'static> {
    let mut options = Options::default();
    // GitHub: adds these to CommonMark. Its wikis add the last one.
    options.extension.table = true;
    options.extension.footnotes = true;
    options.extension.tasklist = true;
    options.extension.strikethrough = true;
    options.extension.alerts = true;
    options.extension.math_dollars = true;
    options.extension.wikilinks_title_before_pipe = true;
    // GitHub: takes `---` front matter out of the text. It shows `+++` as a
    // paragraph. Reading that too is our extra, so that it stays as written.
    let delimiter = if input.starts_with("+++\n") {
        "+++"
    } else {
        "---"
    };
    options.extension.front_matter_delimiter = Some(delimiter.to_string());
    options.parse.leave_link_reference_definitions = true;
    options.parse.leave_footnote_definitions = true;
    options.parse.escaped_char_spans = true;
    options
}
