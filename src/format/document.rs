//! A document as its top-level blocks, each with the lines the author wrote
//! and the lines they become. Regions with formatting disabled count as one
//! block.

use comrak::nodes::{Node, NodeValue};

use crate::diagnostics::{DiagKind, Diagnostic};

use super::block::{self, needs_blank_line};
use super::source::Source;

/// A top-level block, or a disabled region.
pub(super) struct Block {
    /// Its first source line.
    pub(super) line: usize,
    /// The source lines up to the next block.
    written: Vec<String>,
    /// The output lines up to the next block.
    pub(super) formatted: Vec<String>,
    pub(super) diagnostics: Vec<Diagnostic>,
}

impl Block {
    pub(super) fn changed(&self) -> bool {
        self.formatted != self.written
    }

    pub(super) fn leave_as_written(&mut self) {
        self.formatted.clone_from(&self.written);
        self.diagnostics
            .retain(|diagnostic| !matches!(diagnostic.kind, DiagKind::NonAsciiPunct { .. }));
        self.diagnostics.insert(
            0,
            Diagnostic {
                line: self.line,
                col: 1,
                kind: DiagKind::LeftAsWritten,
            },
        );
    }
}

/// The blocks of `text`, formatted. `root` is its parsed tree.
pub(super) fn write_blocks(text: &str, root: Node<'_>) -> Vec<Block> {
    let source = Source::new(text);
    let nodes: Vec<Node<'_>> = root.children().collect();
    let first_line = |node: Node<'_>| node.data().sourcepos.start.line;
    let last_line = |node: Node<'_>| node.data().sourcepos.end.line;
    let mut blocks: Vec<Block> = Vec::new();
    let mut rest = &nodes[..];
    while let Some(&first) = rest.first() {
        let disabled = disabled_region(rest);
        let (region, after) = rest.split_at(disabled.unwrap_or(1));
        let last = region[region.len() - 1];
        let (mut formatted, diagnostics) = if disabled.is_some() {
            let lines = first_line(first)..=last_line(last);
            (source.lines(lines, &[]), Vec::new())
        } else {
            block::write(&source, first)
        };
        if let Some(next) = after.first()
            && needs_blank_line(last, next, false)
        {
            formatted.push(String::new());
        }
        // With the blank lines before the first block: `---` on line 1 would
        // open front matter.
        let from = if blocks.is_empty() {
            1
        } else {
            first_line(first)
        };
        let to = after.first().map_or(source.line_count(), |next| {
            first_line(next).saturating_sub(1)
        });
        blocks.push(Block {
            line: first_line(first),
            written: source.lines(from..=to, &[]),
            formatted,
            diagnostics,
        });
        rest = after;
    }
    blocks
}

/// How many of `nodes` are in the disabled region that opens with the first
/// one, if one does. A region that nothing closes runs to the end.
fn disabled_region(nodes: &[Node<'_>]) -> Option<usize> {
    if has_comment(nodes[0], "passdown-disable-file") {
        Some(nodes.len())
    } else if has_comment(nodes[0], "passdown-disable") {
        let enable = nodes
            .iter()
            .position(|node| has_comment(node, "passdown-enable"));
        Some(enable.map_or(nodes.len(), |i| i + 1))
    } else {
        None
    }
}

/// True for an HTML block with the comment `<!-- name -->` on a line of its
/// own. Without a blank line between them, a tag and the comment are one
/// block.
fn has_comment(node: Node<'_>, name: &str) -> bool {
    let NodeValue::HtmlBlock(html) = &node.data().value else {
        return false;
    };
    html.literal.lines().any(|line| {
        line.trim()
            .strip_prefix("<!--")
            .and_then(|rest| rest.strip_suffix("-->"))
            .is_some_and(|text| text.trim() == name)
    })
}

/// The output, and the line each block starts on in it.
pub(super) fn join(blocks: &[Block]) -> (String, Vec<usize>) {
    let mut output = String::new();
    let mut starts = Vec::new();
    let mut line = 1;
    for block in blocks {
        starts.push(line);
        line += block.formatted.len();
        for text in &block.formatted {
            output.push_str(text);
            output.push('\n');
        }
    }
    (output, starts)
}
