//! The one definition of "renders the same", used by `verify` and the
//! fixture harness. It parses its own tree and never runs the serializer.
//!
//! Both sides go through the same masks, so the changes the style intends
//! compare equal:
//!
//! - the punctuation table, applied to every text node
//! - the `<!-- -->` separators the formatter adds, dropped
//! - whitespace collapsed to one space, dropped next to a block tag, and
//!   moved out of the edges of `<em>`, `<strong>` and `<del>`, except in
//!   elements that render it: `<pre>`, raw text elements and math
//! - the final newline of a code block, which closing a fence left open at
//!   the end of a file adds
//!
//! A new style rule that changes the HTML adds its mask here. A mask may be
//! stricter than a browser, which leaves a file unchanged for nothing. It
//! must never be looser, which lets a real change through. Known gaps: the
//! punctuation mask also reaches disabled regions, a `<!-- -->` the user
//! wrote is dropped too, a `white-space: pre` style is not seen, and a
//! space moved out of `<del>` loses its strike line.
//!
//! Prior art: Prettier masks its trees with `massageAST`
//! (<https://github.com/prettier/prettier/blob/main/src/main/massage-ast.js>),
//! and mdformat compares normalized HTML in `is_md_equal`
//! (<https://github.com/hukkin/mdformat/blob/master/src/mdformat/_util.py>).

use std::borrow::Cow;

use comrak::Arena;
use comrak::nodes::NodeValue;

use super::{comrak_options, normalize, parse};

/// HTML whitespace. Unicode spaces such as NBSP render, so they are content.
const SPACE: [char; 5] = [' ', '\t', '\n', '\x0c', '\r'];

/// Tags a browser lays out as blocks, so whitespace next to them is not
/// shown. Inline tags such as `<a>`, `<em>` and `<br />` keep it.
#[rustfmt::skip]
const BLOCK_TAGS: &[&str] = &[
    "blockquote", "div", "h1", "h2", "h3", "h4", "h5", "h6", "hr", "li", "ol", "p", "pre",
    "section", "table", "tbody", "td", "th", "thead", "tr", "ul",
];

/// Elements whose whitespace renders. Math is found by its
/// `data-math-style` attribute instead: TeX reads its line breaks.
const EXACT_TAGS: &[&str] = &["pre", "script", "style", "textarea"];

/// Tags drawn no differently at their edges than the text beside them, so
/// whitespace just inside one renders as whitespace just outside it.
const EDGE_TAGS: &[&str] = &["del", "em", "strong"];

/// The normalized HTML of cleaned `text`. The punctuation rule is applied
/// to the tree's text first, so its intended changes compare equal.
/// Applying it to the HTML instead would also reach code and raw HTML, and
/// comrak escapes a straight `"` but not a curly one.
pub(super) fn html(text: &str) -> String {
    let arena = Arena::new();
    let root = parse(&arena, text);
    for node in root.descendants() {
        if let NodeValue::Text(literal) = &mut node.data.borrow_mut().value
            && !literal.is_ascii()
        {
            *literal = normalize::normalize(literal).0.into();
        }
    }
    let mut options = comrak_options(text);
    // Otherwise raw HTML renders as a placeholder and drops out of the
    // comparison.
    options.render.r#unsafe = true;
    let mut out = String::new();
    comrak::format_html(root, &options, &mut out).expect("writing to a String cannot fail");
    normalize_html(&out)
}

/// Apply the HTML masks in one pass over `html`.
fn normalize_html(html: &str) -> String {
    let mut n = Normalizer::new(html.len());
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        n.text(&rest[..start]);
        rest = &rest[start..];
        let tag_end = rest.find('>').map_or(rest.len(), |i| i + 1);
        let tag = &rest[..tag_end];
        let closing = tag.starts_with("</");
        let name = tag_name(&tag[if closing { 2 } else { 1 }..]).unwrap_or("");
        let end = if !closing && (is(EXACT_TAGS, name) || tag.contains("data-math-style")) {
            let end = find_close(&rest[tag_end..], name).map_or(rest.len(), |i| tag_end + i);
            n.exact(&rest[..end], is(BLOCK_TAGS, name));
            end
        } else {
            // The formatter's separator renders nothing.
            if tag != "<!-- -->" {
                n.tag(&collapsed(tag), name, closing);
            }
            tag_end
        };
        rest = &rest[end..];
    }
    n.text(rest);
    n.finish()
}

/// Writes HTML with whitespace collapsed as a browser shows it.
struct Normalizer {
    out: String,
    /// Whitespace seen since the last content and not yet written.
    space: bool,
    /// At the start or next to a block tag, where whitespace is not shown.
    at_block: bool,
    /// Edge tags opened since the last content. Whitespace that follows
    /// them is written before them.
    held: String,
}

impl Normalizer {
    fn new(capacity: usize) -> Self {
        Normalizer {
            out: String::with_capacity(capacity),
            space: false,
            at_block: true,
            held: String::new(),
        }
    }

    fn text(&mut self, text: &str) {
        for (i, word) in text.split(SPACE).enumerate() {
            self.space |= i > 0;
            if !word.is_empty() {
                self.content(word);
            }
        }
    }

    fn content(&mut self, content: &str) {
        if self.space && !self.at_block {
            self.out.push(' ');
        }
        self.out.push_str(&self.held);
        self.held.clear();
        self.out.push_str(content);
        self.space = false;
        self.at_block = false;
    }

    fn tag(&mut self, tag: &str, name: &str, closing: bool) {
        if is(BLOCK_TAGS, name) {
            self.block(tag);
        } else if is(EDGE_TAGS, name) {
            self.edge(tag, closing);
        } else {
            self.content(tag);
        }
    }

    fn block(&mut self, tag: &str) {
        self.out.push_str(&self.held);
        self.held.clear();
        self.out.push_str(tag);
        self.space = false;
        self.at_block = true;
    }

    /// An edge tag. Pending whitespace stays pending, so it lands after a
    /// closing tag, and before an opening one, which waits in `held`.
    fn edge(&mut self, tag: &str, closing: bool) {
        if closing {
            self.out.push_str(&self.held);
            self.held.clear();
            self.out.push_str(tag);
        } else {
            self.held.push_str(tag);
        }
    }

    /// An element kept exactly. Closing a fence at the end of a file adds
    /// a final newline to its code, which a browser does not show.
    fn exact(&mut self, element: &str, block: bool) {
        const CODE_END: &str = "</code></pre>";
        let element = element
            .strip_suffix(CODE_END)
            .and_then(|body| body.strip_suffix('\n'))
            .map_or(Cow::Borrowed(element), |body| {
                Cow::Owned(format!("{body}{CODE_END}"))
            });
        if block {
            self.block(&element);
        } else {
            self.content(&element);
        }
    }

    fn finish(mut self) -> String {
        self.out.push_str(&self.held);
        self.out
    }
}

/// The tag name at the start of `rest`, the text after `<` or `</`, when a
/// whole name ends there.
fn tag_name(rest: &str) -> Option<&str> {
    let len = rest.bytes().take_while(u8::is_ascii_alphanumeric).count();
    let after = rest[len..].chars().next();
    (len > 0 && after.is_some_and(|c| c == '>' || c == '/' || SPACE.contains(&c)))
        .then(|| &rest[..len])
}

fn is(tags: &[&str], name: &str) -> bool {
    tags.iter().any(|tag| tag.eq_ignore_ascii_case(name))
}

/// The byte offset just past the first closing tag named `name`.
fn find_close(html: &str, name: &str) -> Option<usize> {
    html.match_indices("</")
        .map(|(i, _)| i)
        .find(|&i| tag_name(&html[i + 2..]).is_some_and(|n| n.eq_ignore_ascii_case(name)))
        .map(|i| html[i..].find('>').map_or(html.len(), |end| i + end + 1))
}

/// `tag` with each whitespace run inside it as one space.
fn collapsed(tag: &str) -> Cow<'_, str> {
    if !tag.contains(['\t', '\n', '\x0c', '\r']) && !tag.contains("  ") {
        return Cow::Borrowed(tag);
    }
    Cow::Owned(
        tag.split(SPACE)
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(a: &str, b: &str) -> bool {
        html(a) == html(b)
    }

    #[test]
    fn intended_changes_compare_equal() {
        assert!(same("a  b\n", "a b\n"));
        assert!(same(
            "\u{201c}a\u{201d} \u{2014} b\u{2026}\u{a0}c\n",
            "\"a\" -- b... c\n"
        ));
        assert!(same("&nbsp;&nbsp;a\n", "a\n"));
        assert!(same("* a\n\n+ b\n", "- a\n\n<!-- -->\n\n- b\n"));
        assert!(same("a\nb\n", "a b\n"));
        assert!(same("x **a&nbsp;** y\n", "x **a** y\n"));
        assert!(same("x *&nbsp;a* y\n", "x *a* y\n"));
        assert!(same("a\n\n```sh\nx", "a\n\n```sh\nx\n```\n"));
    }

    #[test]
    fn rendering_changes_compare_unequal() {
        assert!(!same("`\u{201c}a\u{201d}`\n", "`\"a\"`\n"));
        assert!(!same("x \\~a~ y\n", "x ~a~ y\n"));
        assert!(!same("[a ](u)\n", "[a](u)\n"));
        assert!(!same("a \\\nb\n", "a\\\nb\n"));
        assert!(!same("<pre>a  b</pre>\n", "<pre>a b</pre>\n"));
        assert!(!same("<pre>a\u{a0}b</pre>\n", "<pre>a b</pre>\n"));
        assert!(!same("`a\u{a0}b`\n", "`a b`\n"));
        assert!(!same("x **a&nbsp;**y\n", "x **a**y\n"));
        assert!(!same("x <a>b </a>c\n", "x <a>b</a>c\n"));
        assert!(!same("```sh\nx\n\n```\n", "```sh\nx\n```\n"));
        assert!(!same("See:\n$$\na % c\nb\n$$\n", "See: $$ a % c b $$\n"));
        assert!(!same(
            "x <textarea>a\nb</textarea>\n",
            "x <textarea>a b</textarea>\n"
        ));
        assert!(!same(
            "x <script>// a\nb</script>\n",
            "x <script>// a b</script>\n"
        ));
    }

    #[test]
    fn exact_elements_keep_their_whitespace() {
        assert_eq!(
            normalize_html("<preview>a  b</preview>"),
            "<preview>a b</preview>"
        );
        assert_eq!(normalize_html("<PRE>a  b</PRE>"), "<PRE>a  b</PRE>");
        assert_eq!(normalize_html("<pre>a  b"), "<pre>a  b");
        assert_eq!(
            normalize_html("<p> a </p>\n<pre>x </pre>\n<p>b</p>"),
            "<p>a</p><pre>x </pre><p>b</p>"
        );
        assert_eq!(
            normalize_html("a <span data-math-style=\"inline\">x  y</span> b"),
            "a <span data-math-style=\"inline\">x  y</span> b"
        );
        assert_eq!(normalize_html("<!-- <pre> --> a  b"), "<!-- <pre> --> a b");
    }

    #[test]
    fn edge_whitespace_moves_out() {
        assert_eq!(normalize_html("x<em> a </em>y"), "x <em>a</em> y");
        assert_eq!(
            normalize_html("<p><strong> a</strong></p>"),
            "<p><strong>a</strong></p>"
        );
        assert_eq!(normalize_html("x<em> </em>y"), "x<em></em> y");
    }

    #[test]
    fn many_angle_brackets_stay_linear() {
        let html = "x> ".repeat(200_000);
        assert_eq!(normalize_html(&html).len(), html.len() - 1);
    }
}
