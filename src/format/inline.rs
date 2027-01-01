//! Inline content as words copied from the source, and lines filled with
//! them. The only characters written here that the author did not type are
//! emphasis markers, the hard break backslash and ASCII punctuation.

use std::ops::Range;

use comrak::nodes::{Node, NodeValue};
use comrak::{Arena, parse_document};
use unicode_width::UnicodeWidthStr;

use crate::diagnostics::{DiagKind, Diagnostic};

use super::normalize::normalize;
use super::options;
use super::page::tag_name;
use super::source::{Container, Source};

/// Text no line break can go into.
pub(super) struct Word {
    text: String,
    /// A hard break follows.
    hard: bool,
}

impl Word {
    fn new(text: &str) -> Self {
        Word {
            text: text.to_string(),
            hard: false,
        }
    }
}

/// Collects the inline content of one block as words.
pub(super) struct Words<'a, 's> {
    source: &'a Source<'s>,
    inside: &'a [Container],
    diagnostics: &'a mut Vec<Diagnostic>,
    words: Vec<Word>,
    /// No whitespace since the last word, so the next piece belongs to it.
    glue: bool,
    /// In a `<code>` or `<kbd>` the author wrote as HTML.
    literal: bool,
}

impl<'a, 's> Words<'a, 's> {
    pub(super) fn new(
        source: &'a Source<'s>,
        inside: &'a [Container],
        diagnostics: &'a mut Vec<Diagnostic>,
    ) -> Self {
        Words {
            source,
            inside,
            diagnostics,
            words: Vec::new(),
            glue: false,
            literal: false,
        }
    }

    pub(super) fn of(mut self, block: Node<'_>) -> Vec<Word> {
        self.children(block);
        self.words
    }

    fn children(&mut self, parent: Node<'_>) {
        for node in parent.children() {
            self.inline(node);
        }
    }

    fn inline(&mut self, node: Node<'_>) {
        let range = self.source.range(node);
        match &node.data().value {
            NodeValue::Text(_) => self.prose(node, range),
            NodeValue::SoftBreak => self.glue = false,
            NodeValue::LineBreak => {
                self.attach("\\");
                self.glue = false;
                if let Some(word) = self.words.last_mut() {
                    word.hard = true;
                }
            }
            NodeValue::Emph(_) if touches_emphasis(node) => self.emphasis(node, "_"),
            NodeValue::Emph(_) => self.emphasis(node, "*"),
            NodeValue::Strong(_) => self.emphasis(node, "**"),
            // GitHub: shows a wiki link split over two lines as text.
            NodeValue::WikiLink(_) => self.push(&self.source.joined(range, self.inside)),
            NodeValue::Escaped => self.push(self.source.slice(range)),
            NodeValue::HtmlInline(tag) => {
                let name = tag_name(tag.trim_start_matches(['<', '/']));
                if matches!(name.to_ascii_lowercase().as_str(), "code" | "kbd") {
                    self.literal = !tag.starts_with("</");
                }
                let tag = self.source.slice(range);
                // GitHub: opens an HTML block with it at the start of a line.
                if name.eq_ignore_ascii_case("source") {
                    self.attach(tag);
                } else {
                    self.push(tag);
                }
            }
            // The rest is copied, but links and the like hold prose.
            _ => match (node.first_child(), node.last_child()) {
                (Some(first), Some(last)) => {
                    let first = self.source.range(first).start;
                    let last = self.source.range(last).end;
                    let before = self.source.joined(range.start..first, self.inside);
                    let after = self.source.joined(last..range.end, self.inside);
                    self.enclose(node, &before, &after);
                }
                _ => self.push(&self.source.joined(range, self.inside)),
            },
        }
    }

    /// In a bare URL the markers are part of the address, and stay. The URL
    /// of a link or a tag before them has ended with its `)` or `>`.
    fn emphasis(&mut self, node: Node<'_>, marker: &str) {
        let start = self.source.range(node).start;
        let typed = self.source.slice(start..start + marker.len());
        let in_url = self.glue
            && self
                .words
                .last()
                .and_then(|word| word.text.rsplit(['>', ')']).next())
                .is_some_and(|text| text.contains("://"));
        let marker = if in_url { typed } else { marker };
        self.enclose(node, marker, marker);
    }

    /// Add what is in `node` between two markers.
    fn enclose(&mut self, node: Node<'_>, before: &str, after: &str) {
        self.push(before);
        self.children(node);
        self.attach(after);
    }

    fn prose(&mut self, node: Node<'_>, range: Range<usize>) {
        let start = node.data().sourcepos.start;
        let typed = self.source.slice(range);
        if self.literal {
            return self.push(typed);
        }
        let (text, replaced) = normalize(typed);
        if !replaced.is_empty() {
            // comrak counts columns in bytes.
            let before = self
                .source
                .line(start.line)
                .get(..start.column.saturating_sub(1));
            let column = before.unwrap_or_default().chars().count() + 1;
            let notes = replaced.into_iter().map(|occurrence| Diagnostic {
                line: start.line,
                col: column + occurrence.char_offset,
                kind: DiagKind::NonAsciiPunct {
                    ch: occurrence.ch,
                    replacement: occurrence.replacement,
                },
            });
            self.diagnostics.extend(notes);
        }
        for (i, word) in text.split([' ', '\t']).enumerate() {
            self.glue &= i == 0;
            if starts_with_emoji(word) {
                self.attach(word);
            } else if !word.is_empty() {
                self.push(word);
            }
        }
    }

    /// Add a piece that should not start a line. A space before it stays, and
    /// no line break goes there.
    fn attach(&mut self, piece: &str) {
        if let Some(word) = self.words.last_mut()
            && !self.glue
            && !word.hard
        {
            word.text.push(' ');
            self.glue = true;
        }
        self.push(piece);
    }

    fn push(&mut self, piece: &str) {
        match self.words.last_mut() {
            Some(word) if self.glue => word.text.push_str(piece),
            _ => self.words.push(Word::new(piece)),
        }
        self.glue = true;
    }
}

/// True for emphasis next to the marker of another, or of what it is in. A
/// `*` would join it.
fn touches_emphasis(node: Node<'_>) -> bool {
    let sides = [node.previous_sibling(), node.next_sibling()];
    sides.iter().any(|side| {
        side.or(node.parent()).is_some_and(|near| {
            matches!(near.data().value, NodeValue::Emph(_) | NodeValue::Strong(_))
        })
    })
}

/// True for `:tada:`.
/// GitHub: shows it as text after a line break.
fn starts_with_emoji(word: &str) -> bool {
    let name = word.strip_prefix(':').and_then(|rest| rest.split_once(':'));
    name.is_some_and(|(name, _)| {
        let in_name = |ch: char| ch.is_ascii_alphanumeric() || "_+-".contains(ch);
        !name.is_empty() && name.chars().all(in_name)
    })
}

pub(super) fn join(words: &[Word]) -> String {
    let words: Vec<&str> = words.iter().map(|word| word.text.as_str()).collect();
    words.join(" ")
}

/// How many places to try for one line break. A line of 80 columns has at
/// most 40, so this goes well past its end before giving up.
const TRIES: usize = 100;

/// Fill lines of at most `width` columns, the first one after `lead`: a
/// checkbox or the label of a footnote. A line break never changes what the
/// text is: where the next line would open a block, the break moves to an
/// earlier word, or to a later one when no earlier one will do. A word that
/// ends in a backslash is left to the page comparison.
pub(super) fn fill(lead: &str, words: &[Word], width: usize) -> Vec<String> {
    let is_label = lead.starts_with("[^");
    // GitHub: needs text on the line of a checkbox, so no break goes here.
    let lead = match lead {
        "" => String::new(),
        _ => format!("{lead} "),
    };
    // A label stands where the other lines have their indent.
    let first_width = if is_label { width + 4 } else { width };
    let first_room = first_width.saturating_sub(lead.width());

    let mut lines = Vec::new();
    let mut rest = words;
    while !rest.is_empty() {
        let is_first = lines.is_empty();
        let (lead, room) = if is_first {
            (lead.as_str(), first_room)
        } else {
            ("", width)
        };
        // Only the first line can open a block with its own start, so the
        // others are checked as text. So is one with a label, which opens a
        // footnote on purpose.
        let start = if is_first && !is_label { lead } else { "x " };

        let fitting = count_fitting(rest, room);
        let counts = (1..=fitting).rev().chain(fitting + 1..=rest.len());
        let count = counts
            .take(TRIES)
            .find(|&count| {
                let (line, after) = rest.split_at(count);
                can_break(start, line, after, width)
            })
            .unwrap_or(rest.len());
        let (line, after) = rest.split_at(count);
        lines.push(format!("{lead}{}", join(line)));
        rest = after;
    }
    lines
}

/// How many of `words` fit on a line of `width` columns, at least one.
fn count_fitting(words: &[Word], width: usize) -> usize {
    let mut used = words[0].text.width();
    let mut count = 1;
    while count < words.len() && !words[count - 1].hard {
        used += 1 + words[count].text.width();
        if used > width {
            break;
        }
        count += 1;
    }
    count
}

/// True when a line that begins with `start` can end between `line` and
/// `rest`.
fn can_break(start: &str, line: &[Word], rest: &[Word], width: usize) -> bool {
    if rest.is_empty() || line.last().is_some_and(|word| word.hard) {
        return true;
    }
    let next = &rest[..count_fitting(rest, width)];
    is_one_paragraph(&format!("{start}{}", join(line)), &join(next))
}

/// True when the parser reads the two lines as one paragraph.
fn is_one_paragraph(line: &str, next: &str) -> bool {
    let arena = Arena::new();
    let root = parse_document(&arena, &format!("{line}\n{next}\n"), &options(""));
    let is_paragraph = |block: Node<'_>| matches!(block.data().value, NodeValue::Paragraph);
    root.children().count() == 1 && root.first_child().is_some_and(is_paragraph)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str, width: usize) -> Vec<String> {
        let words: Vec<Word> = text.split(' ').map(Word::new).collect();
        fill("", &words, width)
    }

    #[test]
    fn fills_by_display_width() {
        assert_eq!(lines("aa bb cc", 5), ["aa bb", "cc"]);
        assert_eq!(
            lines("\u{4e2d}\u{6587} \u{5b57}", 6),
            ["\u{4e2d}\u{6587}", "\u{5b57}"]
        );
        assert_eq!(lines("a toolongword b", 4), ["a", "toolongword", "b"]);
    }

    #[test]
    fn a_line_never_opens_a_block() {
        assert_eq!(lines("aa bb - cc", 5), ["aa", "bb -", "cc"]);
        assert_eq!(lines("aa bb # cc", 5), ["aa", "bb #", "cc"]);
        assert_eq!(lines("aa bb 1. cc", 5), ["aa", "bb 1.", "cc"]);
        assert_eq!(lines("aa bb === cc", 6), ["aa bb", "=== cc"]);
        assert_eq!(lines("aa bb ===", 5), ["aa", "bb ==="]);
    }

    #[test]
    fn a_break_can_move_later() {
        assert_eq!(lines("aa - - bb", 4), ["aa - -", "bb"]);
        assert_eq!(lines("<b> aa bb", 4), ["<b> aa", "bb"]);
    }
}
