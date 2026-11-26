use unicode_width::UnicodeWidthStr;

use super::escape::escape_line_start;
use super::inline::Chunk;

/// Greedy-fill chunks into lines of at most `budget` display columns. A chunk
/// that alone exceeds the budget gets its own overlong line, never broken.
/// Line starts that would open a block construct on reparse are escaped
/// (the escape may push a line one character past the budget; that is
/// accepted).
///
/// Inline HTML and math can span lines. Their line breaks are kept, so each
/// of their lines gets the container prefix. A line that starts inside one
/// was a continuation line in the source. A backslash there would be content,
/// so a line that starts with ASCII punctuation or a digit, as every block
/// opener does, is indented four columns instead. The parser strips that
/// indent from a continuation line, and an indented line cannot interrupt a
/// paragraph. The indent counts against the budget.
pub fn wrap(chunks: &[Chunk], budget: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_width = 0usize;
    // Whether `current` starts inside inline HTML or math.
    let mut in_span = false;

    for chunk in chunks {
        let (head, rest) = match chunk.text.split_once('\n') {
            Some((head, rest)) => (head, Some(rest)),
            None => (chunk.text.as_str(), None),
        };
        let width = head.width();
        if current.is_empty() {
            current_width = width;
        } else if current_width + 1 + width <= budget {
            current.push(' ');
            current_width += 1 + width;
        } else {
            lines.push(finish(std::mem::take(&mut current), in_span));
            in_span = false;
            current_width = width;
        }
        current.push_str(head);
        if let Some(rest) = rest {
            for part in rest.split('\n') {
                let next =
                    if part.starts_with(|c: char| c.is_ascii_punctuation() || c.is_ascii_digit()) {
                        format!("    {part}")
                    } else {
                        part.to_string()
                    };
                current_width = next.width();
                lines.push(finish(std::mem::replace(&mut current, next), in_span));
                in_span = true;
            }
        }
        if chunk.break_after {
            lines.push(finish(std::mem::take(&mut current), in_span));
            in_span = false;
            current_width = 0;
        }
    }
    if !current.is_empty() {
        lines.push(finish(current, in_span));
    }
    lines
}

fn finish(line: String, in_span: bool) -> String {
    if in_span {
        line
    } else {
        escape_line_start(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunks(words: &[&str]) -> Vec<Chunk> {
        words
            .iter()
            .map(|w| Chunk {
                text: w.to_string(),
                break_after: false,
            })
            .collect()
    }

    #[test]
    fn fills_greedily() {
        let out = wrap(&chunks(&["aaa", "bbb", "ccc"]), 7);
        assert_eq!(out, ["aaa bbb", "ccc"]);
    }

    #[test]
    fn overlong_chunk_gets_own_line() {
        let out = wrap(&chunks(&["short", "averyveryverylongtoken", "end"]), 10);
        assert_eq!(out, ["short", "averyveryverylongtoken", "end"]);
    }

    #[test]
    fn hard_break_forces_newline() {
        let mut c = chunks(&["one\\", "two"]);
        c[0].break_after = true;
        let out = wrap(&c, 80);
        assert_eq!(out, ["one\\", "two"]);
    }

    #[test]
    fn wrapped_line_starts_are_escaped() {
        let out = wrap(&chunks(&["xxxxxx", "-", "yyy"]), 6);
        assert_eq!(out, ["xxxxxx", "\\- yyy"]);
    }

    #[test]
    fn html_line_breaks_are_kept() {
        let out = wrap(&chunks(&["aaa", "<b\nc=d>e</b>", "fff", "gg"]), 9);
        assert_eq!(out, ["aaa <b", "c=d>e</b>", "fff gg"]);
        let out = wrap(&chunks(&["aaa", "<b\nc>", "ddd", "eee"]), 9);
        assert_eq!(out, ["aaa <b", "c> ddd", "eee"]);
    }

    #[test]
    fn html_continuation_lines_are_indented_not_escaped() {
        let out = wrap(&chunks(&["a", "<b t=\"x\n2. y\">", "-", "z"]), 80);
        assert_eq!(out, ["a <b t=\"x", "    2. y\"> - z"]);
        let out = wrap(&chunks(&["a", "<b t=\"x\n===\">"]), 80);
        assert_eq!(out, ["a <b t=\"x", "    ===\">"]);
        let out = wrap(&chunks(&["a", "<b t=\"x\n1\">", "bb", "cc"]), 9);
        assert_eq!(out, ["a <b t=\"x", "    1\">", "bb cc"]);
    }
}
