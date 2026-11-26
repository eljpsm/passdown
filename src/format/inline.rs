use comrak::nodes::{AstNode, NodeValue};

use crate::diagnostics::{DiagKind, Diagnostic};

use super::escape::{escape_entities, escape_info, escape_text_into};
use super::normalize;

/// An unbreakable unit of wrapped output. Breaks are only allowed between
/// chunks; `break_after` forces one (hard line break). The text holds a
/// newline only where inline HTML or math spans lines.
#[derive(Debug, Clone)]
pub struct Chunk {
    pub text: String,
    pub break_after: bool,
}

/// Accumulates chunks while walking inlines. `glue == true` means the next
/// piece of text attaches to the last chunk instead of starting a new one;
/// spaces (and soft breaks) reset it. `join == true` means the next chunk
/// joins the last one after a space, so no line break falls between them.
/// `spaced == true` means whitespace came after the last piece. `glue` alone
/// cannot say so, since a hard break also resets it.
pub struct ChunkBuilder {
    chunks: Vec<Chunk>,
    glue: bool,
    join: bool,
    spaced: bool,
}

impl ChunkBuilder {
    pub fn new() -> Self {
        ChunkBuilder {
            chunks: Vec::new(),
            glue: false,
            join: false,
            spaced: false,
        }
    }

    fn piece(&mut self, text: &str) {
        self.piece_with(|buf| buf.push_str(text));
    }

    /// Write a piece straight into the chunk it lands in.
    fn piece_with(&mut self, write: impl FnOnce(&mut String)) {
        if (self.glue || self.join)
            && let Some(last) = self.chunks.last_mut()
            && !last.break_after
        {
            if !self.glue {
                last.text.push(' ');
            }
            write(&mut last.text);
        } else {
            let mut text = String::new();
            write(&mut text);
            self.chunks.push(Chunk {
                text,
                break_after: false,
            });
        }
        self.glue = true;
        self.join = false;
        self.spaced = false;
    }

    fn space(&mut self) {
        self.glue = false;
        self.spaced = true;
    }

    /// True when whitespace follows the last chunk on the same line.
    fn spaced_after_last(&self) -> bool {
        self.spaced && self.chunks.last().is_some_and(|last| !last.break_after)
    }

    /// Opening delimiter: attaches to the first word that follows.
    fn open(&mut self, delim: &str) {
        self.piece(delim);
    }

    /// Closing delimiter: always attaches to the last chunk.
    fn close(&mut self, delim: &str) {
        self.glue = true;
        self.piece(delim);
    }

    /// Closing `](...)`. Link text can end in a space, which renders, so it
    /// is kept. It is not a wrap point, so `](` never starts a line.
    /// Emphasis cannot end in whitespace, so `close` has no such case.
    fn close_link(&mut self, delim: &str) {
        if self.spaced_after_last() {
            self.close(&format!(" {delim}"));
        } else {
            self.close(delim);
        }
    }

    /// Inline HTML. A line that starts with it can open an HTML block on
    /// reparse, and escaping the `<` would change what renders, so the line
    /// must not break there. Mid-paragraph only block tags, comments and the
    /// like open one (types 1 to 6), so those join the chunk before. A
    /// paragraph's first line also opens one when it is a lone tag (type 7),
    /// so HTML that starts a paragraph joins the chunk after.
    fn html(&mut self, literal: &str) {
        let first = self.chunks.is_empty();
        self.join |= opens_html_block(literal);
        self.piece(literal);
        self.join = first;
    }

    /// The space before a hard break renders, so it is kept.
    fn hard_break(&mut self) {
        let delim = if self.spaced_after_last() {
            " \\"
        } else {
            "\\"
        };
        self.glue = true;
        self.piece(delim);
        if let Some(last) = self.chunks.last_mut() {
            last.break_after = true;
        }
        self.glue = false;
    }

    pub fn finish(self) -> Vec<Chunk> {
        self.chunks
    }
}

/// Flatten the inline children of a block node into wrap-ready chunks.
/// Prose text passes through ASCII punctuation normalization, reporting each
/// converted character as a Note diagnostic. A line that normalization would
/// leave empty is written as character references instead (see
/// `walk_inlines`).
pub fn collect_chunks<'a>(node: &'a AstNode<'a>, diags: &mut Vec<Diagnostic>) -> Vec<Chunk> {
    collect_chunks_after("", node, diags)
}

/// Like `collect_chunks`, with `lead` (a task checkbox) as the first chunk,
/// so the paragraph's first piece knows it does not start the line.
pub fn collect_chunks_after<'a>(
    lead: &str,
    node: &'a AstNode<'a>,
    diags: &mut Vec<Diagnostic>,
) -> Vec<Chunk> {
    let mut builder = ChunkBuilder::new();
    if !lead.is_empty() {
        builder.piece(lead);
        builder.space();
    }
    let children: Vec<_> = node.children().collect();
    let lines = children.split(|n| matches!(n.data.borrow().value, NodeValue::LineBreak));
    for (i, line) in lines.enumerate() {
        if i > 0 {
            builder.hard_break();
        }
        walk_inlines(&mut builder, line, diags);
    }
    builder.finish()
}

/// Walk sibling inlines. Normalization and whitespace splitting can leave
/// text that renders, such as an `&nbsp;` line or `*&nbsp;*`, with nothing
/// in it, which drops it or changes it on reparse. Such text keeps its
/// characters as references, and so is not normalized.
fn walk_inlines<'a>(b: &mut ChunkBuilder, nodes: &[&'a AstNode<'a>], diags: &mut Vec<Diagnostic>) {
    if is_blank(nodes) {
        references(b, nodes);
    } else {
        for &node in nodes {
            walk(b, node, diags);
        }
    }
}

/// True when the nodes are text that normalization and whitespace splitting
/// leave empty. A soft break counts as such text, so link text that is only
/// a line break is kept too. Any other inline, a nested emphasis included,
/// renders on its own and makes them not blank.
fn is_blank<'a>(nodes: &[&'a AstNode<'a>]) -> bool {
    let mut any_text = false;
    for node in nodes.iter().flat_map(|n| n.descendants()) {
        match &node.data.borrow().value {
            NodeValue::Text(literal) => {
                if normalize::normalize(literal)
                    .0
                    .split_whitespace()
                    .next()
                    .is_some()
                {
                    return false;
                }
                any_text = true;
            }
            NodeValue::SoftBreak => any_text = true,
            NodeValue::LineBreak => {}
            _ => return false,
        }
    }
    any_text
}

/// Write the nodes' text as character references. Whitespace and soft
/// breaks become references too: a literal space would merge with the text
/// around it on reparse and read differently.
fn references<'a>(b: &mut ChunkBuilder, nodes: &[&'a AstNode<'a>]) {
    for node in nodes.iter().flat_map(|n| n.descendants()) {
        match &node.data.borrow().value {
            NodeValue::Text(literal) => {
                b.piece(&literal.chars().map(reference).collect::<String>());
            }
            NodeValue::SoftBreak => b.piece(&reference('\n')),
            NodeValue::LineBreak => b.hard_break(),
            _ => {}
        }
    }
}

/// A character reference for `ch`.
fn reference(ch: char) -> String {
    if ch == '\u{a0}' {
        "&nbsp;".to_string()
    } else {
        format!("&#x{:X};", u32::from(ch))
    }
}

/// Inline content on one line, for table cells.
pub fn collect_text<'a>(node: &'a AstNode<'a>, diags: &mut Vec<Diagnostic>) -> String {
    join_chunks(&collect_chunks(node, diags))
}

/// Chunks joined on single spaces, for contexts that never wrap.
pub fn join_chunks(chunks: &[Chunk]) -> String {
    chunks
        .iter()
        .map(|c| c.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

fn walk<'a>(b: &mut ChunkBuilder, node: &'a AstNode<'a>, diags: &mut Vec<Diagnostic>) {
    match &node.data.borrow().value {
        NodeValue::Text(literal) => {
            let sourcepos = node.data.borrow().sourcepos;
            let (normalized, occurrences) = normalize::normalize(literal);
            for occ in occurrences {
                diags.push(Diagnostic {
                    line: sourcepos.start.line,
                    col: sourcepos.start.column + occ.char_offset,
                    kind: DiagKind::NonAsciiPunct {
                        ch: occ.ch,
                        replacement: occ.replacement,
                    },
                });
            }
            // `[^a](x)` would read as a link.
            if normalized.starts_with('(')
                && node.previous_sibling().is_some_and(|prev| {
                    matches!(prev.data.borrow().value, NodeValue::FootnoteReference(_))
                })
            {
                b.piece("\\");
            }
            text(b, &normalized);
        }
        NodeValue::SoftBreak => b.space(),
        NodeValue::LineBreak => b.hard_break(),
        NodeValue::Code(code) => b.piece(&code_span(&code.literal)),
        NodeValue::Emph(_) => {
            let delim = emph_delim(node);
            b.open(delim);
            walk_inlines(b, &node.children().collect::<Vec<_>>(), diags);
            b.close(delim);
        }
        NodeValue::Strong(_) => {
            b.open("**");
            walk_inlines(b, &node.children().collect::<Vec<_>>(), diags);
            b.close("**");
        }
        NodeValue::Strikethrough(_) => {
            b.open("~~");
            walk_inlines(b, &node.children().collect::<Vec<_>>(), diags);
            b.close("~~");
        }
        NodeValue::Link(link) => {
            if let Some(auto) = autolink(node, &link.url, &link.title) {
                b.piece(&auto);
            } else {
                b.open("[");
                walk_inlines(b, &node.children().collect::<Vec<_>>(), diags);
                b.close_link(&format!("]({})", destination(&link.url, &link.title)));
            }
        }
        NodeValue::Image(link) => {
            b.open("![");
            walk_inlines(b, &node.children().collect::<Vec<_>>(), diags);
            b.close_link(&format!("]({})", destination(&link.url, &link.title)));
        }
        NodeValue::Math(math) => b.piece(&math_span(&math.literal, math.display_math)),
        NodeValue::FootnoteReference(footnote) => {
            b.piece(&format!("[^{}]", footnote.name));
        }
        NodeValue::HtmlInline(literal) => b.html(literal),
        // Anything unexpected: recurse so no content is silently dropped.
        _ => {
            walk_inlines(b, &node.children().collect::<Vec<_>>(), diags);
        }
    }
}

/// True when a line starting with `html` opens an HTML block that can
/// interrupt a paragraph: types 1 to 6 in CommonMark 4.6, matched the way
/// comrak's scanner matches them (case-insensitive).
fn opens_html_block(html: &str) -> bool {
    #[rustfmt::skip]
    const BLOCK_TAGS: &[&str] = &[
        "address", "article", "aside", "base", "basefont", "blockquote", "body", "caption",
        "center", "col", "colgroup", "dd", "details", "dialog", "dir", "div", "dl", "dt",
        "fieldset", "figcaption", "figure", "footer", "form", "frame", "frameset", "h1", "h2",
        "h3", "h4", "h5", "h6", "head", "header", "hr", "html", "iframe", "legend", "li", "link",
        "main", "menu", "menuitem", "nav", "noframes", "ol", "optgroup", "option", "p", "param",
        "search", "section", "summary", "table", "tbody", "td", "tfoot", "th", "thead", "title",
        "tr", "track", "ul",
    ];
    const RAW_TAGS: &[&str] = &["pre", "script", "style", "textarea"];
    let Some(rest) = html.strip_prefix('<') else {
        return false;
    };
    if let Some(decl) = rest.strip_prefix('!') {
        return decl.starts_with("--")
            || decl
                .get(..7)
                .is_some_and(|d| d.eq_ignore_ascii_case("[cdata["))
            || decl.starts_with(|c: char| c.is_ascii_alphabetic());
    }
    if rest.starts_with('?') {
        return true;
    }
    let (closing, tag) = match rest.strip_prefix('/') {
        Some(tag) => (true, tag),
        None => (false, rest),
    };
    let (name, after) = tag.split_at(tag.bytes().take_while(u8::is_ascii_alphanumeric).count());
    let is = |tags: &[&str]| tags.iter().any(|t| t.eq_ignore_ascii_case(name));
    let ends = after.is_empty() || after.starts_with([' ', '\t', '\n', '\r', '\x0b', '\x0c', '>']);
    (ends && !closing && is(RAW_TAGS)) || ((ends || after.starts_with("/>")) && is(BLOCK_TAGS))
}

/// `*`, or `_` when the emphasis is all of a parent written with `*`. Its
/// runs would merge with the parent's: `***a***` reads as emphasis around
/// strong, and `**a**` as strong.
///
/// `_` is punctuation, so the parent's delimiters then border punctuation on
/// their inner side. Where they also border it outside, under another `*`
/// run, they could pair with that run's. Those keep `*`, as does emphasis
/// with a strong at its edge, whose `**` would sit between `_` and the text.
fn emph_delim<'a>(node: &'a AstNode<'a>) -> &'static str {
    let Some(parent) = node.parent() else {
        return "*";
    };
    let sole = node.previous_sibling().is_none() && node.next_sibling().is_none();
    let is_strong = |n: Option<&'a AstNode<'a>>| {
        n.is_some_and(|n| matches!(n.data.borrow().value, NodeValue::Strong(_)))
    };
    let edge_strong = is_strong(node.first_child()) || is_strong(node.last_child());
    let exposed = parent.ancestors().skip(1).any(star_run)
        && !(bare_side(parent, true) && bare_side(parent, false));
    if sole && star_run(parent) && !edge_strong && !exposed {
        "_"
    } else {
        "*"
    }
}

/// True for a node written with `*` delimiters.
fn star_run<'a>(node: &'a AstNode<'a>) -> bool {
    match node.data.borrow().value {
        NodeValue::Strong(_) => true,
        NodeValue::Emph(_) => emph_delim(node) == "*",
        _ => false,
    }
}

/// True when the output next to `node`, before or after it, is not
/// punctuation from another construct. A block edge or the same `*` run
/// counts as bare.
fn bare_side<'a>(node: &'a AstNode<'a>, before: bool) -> bool {
    let sibling = if before {
        node.previous_sibling()
    } else {
        node.next_sibling()
    };
    let Some(sibling) = sibling else {
        return node
            .parent()
            .is_some_and(|parent| star_run(parent) || parent.data.borrow().value.block());
    };
    match &sibling.data.borrow().value {
        NodeValue::Text(text) => {
            let edge = if before {
                text.chars().next_back()
            } else {
                text.chars().next()
            };
            edge.is_some_and(|c| !c.is_ascii_punctuation())
        }
        NodeValue::SoftBreak | NodeValue::LineBreak => true,
        _ => false,
    }
}

/// Split a text run into word chunks. Edge whitespace matters: it breaks the
/// glue that would otherwise attach the first/last word to a neighboring
/// inline's delimiter (`*em* word` vs `*em*word`).
fn text(b: &mut ChunkBuilder, literal: &str) {
    if literal.chars().next().is_some_and(char::is_whitespace) {
        b.space();
    }
    for (i, word) in literal.split_whitespace().enumerate() {
        if i > 0 {
            b.space();
        }
        b.piece_with(|buf| escape_text_into(buf, word));
    }
    if literal.chars().last().is_some_and(char::is_whitespace) {
        b.space();
    }
}

/// A CommonMark autolink round-trips as a Link whose only child is a Text
/// equal to the URL (or the URL minus a `mailto:` prefix). The URL must
/// carry a real URI scheme: `<...>` around a bare relative path is raw HTML
/// on reparse, not a link. An autolink has no title and holds no spaces,
/// control characters, or angle brackets. It decodes entities but not
/// backslash escapes.
fn autolink<'a>(node: &'a AstNode<'a>, url: &str, title: &str) -> Option<String> {
    if !title.is_empty() {
        return None;
    }
    let first = node.first_child()?;
    if first.next_sibling().is_some() {
        return None;
    }
    let data = first.data.borrow();
    let NodeValue::Text(literal) = &data.value else {
        return None;
    };
    if literal
        .chars()
        .any(|c| c.is_ascii_control() || matches!(c, ' ' | '<' | '>'))
    {
        return None;
    }
    if (literal == url && has_uri_scheme(url)) || url.strip_prefix("mailto:") == Some(literal) {
        Some(format!("<{}>", escape_entities(literal)))
    } else {
        None
    }
}

/// CommonMark autolink scheme: 2-32 chars, a letter followed by letters,
/// digits, `+`, `-`, or `.`, terminated by `:`.
fn has_uri_scheme(url: &str) -> bool {
    let Some(colon) = url.find(':') else {
        return false;
    };
    let scheme = &url[..colon];
    (2..=32).contains(&scheme.len())
        && scheme
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// Minimal-but-sufficient backtick delimiters and padding for a code span.
pub fn code_span(literal: &str) -> String {
    let literal = literal.replace('\n', " ");
    let longest_run = literal.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let delim = "`".repeat(longest_run + 1);
    let needs_pad = literal.starts_with('`')
        || literal.ends_with('`')
        || ((literal.starts_with(' ') || literal.ends_with(' '))
            && literal.chars().any(|c| c != ' '));
    if needs_pad {
        format!("{delim} {literal} {delim}")
    } else {
        format!("{delim}{literal}{delim}")
    }
}

/// A math span, verbatim inside its dollar delimiters. Math is never
/// escaped or punctuation-normalized. It keeps its line breaks, as inline
/// HTML does (see `wrap`): a TeX `%` comment runs to the end of its line.
pub fn math_span(literal: &str, display: bool) -> String {
    let delim = if display { "$$" } else { "$" };
    format!("{delim}{literal}{delim}")
}

/// Link/image destination plus optional title, ready to sit inside `(...)`.
/// The bare form cannot hold whitespace or control characters or start with
/// `<`, so those take the angle form.
fn destination(url: &str, title: &str) -> String {
    let escaped = escape_link_part(url);
    let dest = if url.is_empty() {
        "<>".to_string()
    } else if url.starts_with('<')
        || url
            .chars()
            .any(|c| c.is_whitespace() || c.is_ascii_control())
    {
        format!("<{}>", escaped.replace('<', "\\<").replace('>', "\\>"))
    } else {
        escaped.replace('(', "\\(").replace(')', "\\)")
    };
    if title.is_empty() {
        dest
    } else {
        let escaped = escape_link_part(title).replace('"', "\\\"");
        format!("{dest} \"{escaped}\"")
    }
}

/// The parser decodes a destination or title like a fence info string. A
/// closing delimiter follows it here, so a final backslash is doubled too.
fn escape_link_part(text: &str) -> String {
    let mut out = escape_info(text);
    if text.ends_with('\\') {
        out.push('\\');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_span_delimiters_grow_past_content() {
        assert_eq!(code_span("plain"), "`plain`");
        assert_eq!(code_span("a`b"), "``a`b``");
        assert_eq!(code_span("a``b"), "```a``b```");
    }

    #[test]
    fn code_span_padding_rules() {
        assert_eq!(code_span("`lead"), "`` `lead ``");
        assert_eq!(code_span("trail`"), "`` trail` ``");
        assert_eq!(code_span(" spaced "), "`  spaced  `");
        assert_eq!(code_span(" "), "` `");
        assert_eq!(code_span("multi\nline"), "`multi line`");
    }

    #[test]
    fn math_span_forms() {
        assert_eq!(math_span("x_i + y", false), "$x_i + y$");
        assert_eq!(math_span("a + b", true), "$$a + b$$");
        assert_eq!(math_span("a %c\n+ b", false), "$a %c\n+ b$");
    }

    #[test]
    fn html_block_starts() {
        for html in [
            "<div>",
            "<DIV class=\"x\">",
            "</p>",
            "<hr/>",
            "<pre>",
            "<script src=x>",
            "<!-- c -->",
            "<?php ?>",
            "<!DOCTYPE html>",
            "<![CDATA[x]]>",
            "<![cdata[x]]>",
        ] {
            assert!(opens_html_block(html), "{html}");
        }
        for html in [
            "<span>",
            "<pre/>",
            "</pre>",
            "<p-x>",
            "<details-x>",
            "<br>",
            "<a href=x>",
        ] {
            assert!(!opens_html_block(html), "{html}");
        }
    }

    #[test]
    fn destination_forms() {
        assert_eq!(destination("http://x", ""), "http://x");
        assert_eq!(destination("a b", ""), "<a b>");
        assert_eq!(destination("", ""), "<>");
        assert_eq!(destination("x(1)", ""), "x\\(1\\)");
        assert_eq!(destination("u", "a \"b\""), "u \"a \\\"b\\\"\"");
        assert_eq!(destination("a\u{1}b", ""), "<a\u{1}b>");
        assert_eq!(destination("<a", ""), "<\\<a>");
        assert_eq!(destination("a\\", ""), "a\\\\");
        assert_eq!(destination("a\\(", ""), "a\\\\\\(");
        assert_eq!(destination("a\\b", ""), "a\\b");
        assert_eq!(destination("&amp;", ""), "&amp;amp;");
        assert_eq!(destination("a\nb", ""), "<a&#xA;b>");
        assert_eq!(destination("u", "a\\"), "u \"a\\\\\"");
        assert_eq!(destination("u", "a\n# b"), "u \"a&#xA;# b\"");
    }
}
