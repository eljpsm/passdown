//! The one definition of "renders the same": the HTML of a tree, with the
//! punctuation rule applied to its text and whitespace a browser ignores
//! collapsed.

use comrak::nodes::{AstNode, NodeValue};

use crate::diagnostics::DiagKind;

use super::comrak_options;
use super::normalize;

/// HTML whitespace. Unicode spaces such as NBSP render, so they are content.
const SPACE: [char; 5] = [' ', '\t', '\n', '\x0c', '\r'];

/// Tags a browser lays out as blocks, so whitespace next to them is not
/// shown. Inline tags such as `<a>`, `<em>` and `<br />` keep it.
#[rustfmt::skip]
const BLOCK_TAGS: &[&str] = &[
    "blockquote", "div", "h1", "h2", "h3", "h4", "h5", "h6", "hr", "li", "ol", "p", "pre",
    "section", "table", "tbody", "td", "th", "thead", "tr", "ul",
];

/// The normalized HTML of `root`, parsed from `text`. The punctuation rule
/// is applied to the tree's text first, so its intended changes compare
/// equal. Applying it to the HTML instead would also reach code and raw HTML,
/// and comrak escapes a straight `"` but not a curly one. This rewrites the
/// tree's text, so it runs after the tree is serialized.
pub(super) fn html<'a>(root: &'a AstNode<'a>, text: &str) -> String {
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

/// Why `output`, formatted from a file that renders as `before`, must not
/// be written, if it must not.
pub(super) fn check(before: &str, output: &str) -> Option<DiagKind> {
    let arena = comrak::Arena::new();
    let (root, again) = super::format_tree(&arena, output);
    if html(root, output) != before {
        Some(DiagKind::ChangesRendering)
    } else if again.output != output {
        Some(DiagKind::Unstable)
    } else {
        None
    }
}

/// The normalized HTML of `text`, for tests.
#[cfg(test)]
pub(super) fn html_of(text: &str) -> String {
    let arena = comrak::Arena::new();
    let (root, _) = super::format_tree(&arena, text);
    html(root, text)
}

/// Strip the formatter's `<!-- -->` separators and collapse whitespace
/// outside `<pre>`, where it is significant.
fn normalize_html(html: &str) -> String {
    let html = html.replace("<!-- -->", "");
    let mut out = String::with_capacity(html.len());
    let mut rest = html.as_str();
    while let Some(start) = find_pre(rest) {
        collapse_into(&mut out, &rest[..start]);
        let end = find_pre_end(&rest[start..]).map_or(rest.len(), |end| start + end);
        out.push_str(&rest[start..end]);
        rest = &rest[end..];
    }
    collapse_into(&mut out, rest);
    out.trim_matches(SPACE).to_string()
}

/// The byte offset of the first `<pre` open tag.
fn find_pre(html: &str) -> Option<usize> {
    html.match_indices('<')
        .map(|(i, _)| i)
        .find(|&i| tag_name(&html[i + 1..]).is_some_and(|name| name.eq_ignore_ascii_case("pre")))
}

/// The byte offset just past the first `</pre>`.
fn find_pre_end(html: &str) -> Option<usize> {
    html.match_indices("</")
        .map(|(i, _)| i)
        .find(|&i| tag_name(&html[i + 2..]).is_some_and(|name| name.eq_ignore_ascii_case("pre")))
        .map(|i| html[i..].find('>').map_or(html.len(), |end| i + end + 1))
}

/// The tag name at the start of `rest`, the text after `<` or `</`, when a
/// whole name ends there.
fn tag_name(rest: &str) -> Option<&str> {
    let len = rest.bytes().take_while(u8::is_ascii_alphanumeric).count();
    let after = rest[len..].chars().next();
    (len > 0 && after.is_some_and(|c| c == '>' || c == '/' || SPACE.contains(&c)))
        .then(|| &rest[..len])
}

fn is_block(name: &str) -> bool {
    BLOCK_TAGS.iter().any(|tag| tag.eq_ignore_ascii_case(name))
}

/// True when `html` ends with a block open or close tag.
fn ends_with_block_tag(html: &str) -> bool {
    html.ends_with('>')
        && html.rfind('<').is_some_and(|i| {
            let tag = &html[i + 1..];
            tag_name(tag.strip_prefix('/').unwrap_or(tag)).is_some_and(is_block)
        })
}

/// True when `html` starts with a block open or close tag.
fn starts_with_block_tag(html: &str) -> bool {
    html.strip_prefix('<')
        .is_some_and(|tag| tag_name(tag.strip_prefix('/').unwrap_or(tag)).is_some_and(is_block))
}

/// Append `segment` with each whitespace run as one space, dropped next to a
/// block tag. The segment ends at `<pre>` or the end, both block edges.
fn collapse_into(out: &mut String, segment: &str) {
    let mut rest = segment;
    while let Some(start) = rest.find(SPACE) {
        out.push_str(&rest[..start]);
        rest = rest[start..].trim_start_matches(SPACE);
        if !rest.is_empty() && !ends_with_block_tag(out) && !starts_with_block_tag(rest) {
            out.push(' ');
        }
    }
    out.push_str(rest);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(a: &str, b: &str) -> bool {
        html_of(a) == html_of(b)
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
    }

    #[test]
    fn check_names_the_failure() {
        assert_eq!(check(&html_of("a b\n"), "a  b\n"), Some(DiagKind::Unstable));
        assert_eq!(
            check(&html_of("a\n"), "*a*\n"),
            Some(DiagKind::ChangesRendering)
        );
        assert_eq!(check(&html_of("a  b\n"), "a b\n"), None);
    }

    #[test]
    fn only_pre_keeps_its_whitespace() {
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
    }
}
