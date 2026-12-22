//! The author's text, addressed by comrak's source positions. Everything
//! the formatter copies comes from here.

use std::ops::{Range, RangeInclusive};

use comrak::nodes::{Node, NodeValue};

/// A container block, as far as the prefix it puts on its lines goes.
#[derive(Clone, Copy)]
pub(super) enum Container {
    Quote,
    /// A list item that starts on `line`. Its content starts `width` columns
    /// in. The marker takes up some of them on the first line, and
    /// whitespace all of them on the others.
    Item {
        line: usize,
        width: usize,
    },
    /// A footnote definition whose label is on `line`.
    Footnote {
        line: usize,
    },
}

pub(super) struct Source<'s> {
    text: &'s str,
    /// Byte offset of the start of each line.
    starts: Vec<usize>,
}

impl<'s> Source<'s> {
    pub(super) fn new(text: &'s str) -> Self {
        let starts = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .filter(|&start| start < text.len())
            .collect();
        Source { text, starts }
    }

    pub(super) fn line_count(&self) -> usize {
        self.starts.len()
    }

    /// The offset of the start of line `n`, counted from 1. Past the last
    /// line it is the end of the text.
    fn start(&self, n: usize) -> usize {
        let start = self.starts.get(n.saturating_sub(1));
        start.copied().unwrap_or(self.text.len())
    }

    /// Line `n` without its line ending.
    pub(super) fn line(&self, n: usize) -> &'s str {
        let line = self.slice(self.start(n)..self.start(n + 1));
        line.strip_suffix('\n').unwrap_or(line)
    }

    /// Empty for a range that is not one. Should the parser get a position
    /// wrong, the page differs and the block is left as written.
    pub(super) fn slice(&self, range: Range<usize>) -> &'s str {
        self.text.get(range).unwrap_or_default()
    }

    /// The bytes `node` covers.
    pub(super) fn range(&self, node: Node<'_>) -> Range<usize> {
        let span = node.data().sourcepos;
        let start = (self.start(span.start.line) + span.start.column).saturating_sub(1);
        let end = self.start(span.end.line) + span.end.column;
        // In a table cell, comrak starts a text that opens with `\|` at the
        // pipe. The backslash is the byte before it.
        let is_text = matches!(node.data().value, NodeValue::Text(_));
        let in_cell = |up: Node<'_>| matches!(up.data().value, NodeValue::TableCell);
        if is_text && self.slice(start..end).starts_with('|') && node.ancestors().any(in_cell) {
            return start.saturating_sub(1)..end;
        }
        start..end
    }

    /// Whole lines as written, without the prefixes of the containers
    /// around them.
    pub(super) fn lines(&self, lines: RangeInclusive<usize>, inside: &[Container]) -> Vec<String> {
        lines.map(|n| self.content_line(n, inside)).collect()
    }

    /// Line `n` as written, without the prefixes of the containers around it.
    pub(super) fn content_line(&self, n: usize, inside: &[Container]) -> String {
        let cursor = self.content(n, inside);
        format!("{}{}", " ".repeat(cursor.tab), cursor.rest)
    }

    /// What stands before `node` on its first line: a checkbox, the label of
    /// a footnote, or nothing.
    pub(super) fn lead(&self, node: Node<'_>, inside: &[Container]) -> String {
        let line = node.data().sourcepos.start.line;
        let lead = self.start(line)..self.range(node).start;
        self.joined(lead, inside).trim_end().to_string()
    }

    /// The text in `range` on one line. A line ending, with the whitespace
    /// and the container prefixes after it, becomes a space.
    pub(super) fn joined(&self, range: Range<usize>, inside: &[Container]) -> String {
        let line_of = |offset| self.starts.partition_point(|&start| start <= offset);
        if range.is_empty() {
            return String::new();
        }
        (line_of(range.start)..=line_of(range.end - 1))
            .map(|n| {
                let end = self.start(n) + self.line(n).len();
                let content = self.content(n, inside).rest.trim_start_matches([' ', '\t']);
                let start = range.start.max(end - content.len());
                self.slice(start..range.end.min(end))
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// What follows the container prefixes on line `n`. A paragraph may
    /// leave prefixes out, and what is there is then all content.
    fn content(&self, n: usize, inside: &[Container]) -> Cursor<'s> {
        let mut cursor = Cursor {
            rest: self.line(n),
            column: 0,
            tab: 0,
        };
        for container in inside {
            let indent = cursor.indent();
            let after = cursor.rest.trim_start_matches([' ', '\t']);
            match *container {
                Container::Quote if indent <= 3 && after.starts_with('>') => {
                    cursor.skip(indent + 1);
                    cursor.skip(cursor.indent().min(1));
                }
                Container::Item { line, width }
                    if line == n || indent >= width || after.is_empty() =>
                {
                    cursor.skip(width);
                }
                Container::Footnote { line } if line == n => {}
                Container::Footnote { .. } if indent >= 4 || after.is_empty() => {
                    cursor.skip(4);
                }
                _ => break,
            }
        }
        cursor
    }
}

/// A place in a line, by column. A tab can end inside what a prefix takes.
struct Cursor<'s> {
    rest: &'s str,
    column: usize,
    /// Columns left of a tab that is partly used up.
    tab: usize,
}

impl Cursor<'_> {
    fn indent(&self) -> usize {
        let mut column = self.column + self.tab;
        for ch in self.rest.chars() {
            match ch {
                ' ' => column += 1,
                '\t' => column += 4 - column % 4,
                _ => break,
            }
        }
        column - self.column
    }

    fn skip(&mut self, columns: usize) {
        for _ in 0..columns {
            let mut rest = self.rest.chars();
            if self.tab > 0 {
                self.tab -= 1;
            } else if let Some(ch) = rest.next() {
                self.rest = rest.as_str();
                if ch == '\t' {
                    self.tab = 3 - self.column % 4;
                }
            }
            self.column += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEM: Container = Container::Item { line: 1, width: 2 };

    #[test]
    fn prefixes_are_removed() {
        let source = Source::new("- > a\n  >  b\nlazy\n\n>\tc\n");
        assert_eq!(
            source.lines(1..=5, &[ITEM, Container::Quote]),
            ["a", " b", "lazy", "", ">\tc"]
        );
    }

    #[test]
    fn a_tab_can_cover_a_prefix_and_content() {
        let source = Source::new("- a\n\n\t\tcode\n");
        assert_eq!(source.lines(3..=3, &[ITEM]), ["  \tcode"]);
    }

    #[test]
    fn joined_drops_prefixes() {
        let source = Source::new("> `a\n>   b`\n");
        assert_eq!(source.joined(2..11, &[Container::Quote]), "`a b`");
    }
}
