//! The formatter's one definition of "the same page": the HTML of each
//! top-level block, plus the letters of its source, compared block by block.
//!
//! Both sides go through two masks, for what the style changes on purpose:
//!
//! - the punctuation table, applied to every text node
//! - whitespace runs as one space, except inside tags, `<pre>`, raw text
//!   elements and math
//!
//! A mask must never be looser than a browser. That would let a real change
//! through. A stricter one leaves a block as written for nothing. Known gaps:
//!
//! - a reference such as `&#8212;` compares equal to the ASCII it stands for
//! - in HTML `<code>`, a line break compares equal to a space, and punctuation
//!   to its ASCII
//! - digits in a definition nothing uses do not count
//! - a line break between Chinese or Japanese characters compares equal to a
//!   space, though Firefox shows only the space
//! - GitHub does not use comrak, and a line break inside `[^...]` that is no
//!   footnote, or after an escaped alert marker, can change the page there
//!   alone

use comrak::nodes::{Node, NodeValue};
use comrak::{Arena, parse_document};

use super::normalize::normalize;
use super::options;
use super::source::Source;

/// HTML whitespace. Unicode spaces such as NBSP render, so they are content.
const SPACE: [char; 5] = [' ', '\t', '\n', '\x0c', '\r'];

/// Elements whose whitespace renders.
/// GitHub: gives math to TeX, which reads its line breaks. Math is found by
/// its `data-math-style` attribute instead.
const EXACT_TAGS: [&str; 4] = ["pre", "script", "style", "textarea"];

/// The page of each block of `text`, for blocks that start on `starts`.
/// Rendered twice: as passdown reads it, from the tree `root`, and as plain
/// GitHub Markdown, where a bare URL is a link, an alert is a quote, and math
/// and wiki links are text. The letters of the source count too, as a page
/// does not show everything.
///
/// This spoils `root` for any other use: its text nodes hold the masked text
/// afterwards. Sparing it would cost another parse.
pub(super) fn pages(text: &str, root: Node<'_>, starts: &[usize]) -> Vec<String> {
    let mut pages = vec![String::new(); starts.len()];
    if pages.is_empty() {
        return pages;
    }
    let block_at = |line| {
        let started = starts.partition_point(|&start| start <= line);
        started.saturating_sub(1)
    };

    let mut render = |root: Node<'_>| {
        let mut mask = WhitespaceMask::default();
        for block in root.children() {
            let line = block.data().sourcepos.start.line;
            mask_punctuation(block);
            mask.push(&html(block), &mut pages[block_at(line)]);
        }
    };
    render(root);
    // GitHub: links bare URLs. It shows some alerts, dollar signs and wiki
    // links as text where comrak does not.
    let mut github = options(text);
    github.extension.autolink = true;
    github.extension.alerts = false;
    github.extension.math_dollars = false;
    github.extension.wikilinks_title_before_pipe = false;
    render(parse_document(&Arena::new(), text, &github));

    let source = Source::new(text);
    for n in 1..=source.line_count() {
        let letters = source.line(n).chars().filter(|ch| ch.is_alphabetic());
        pages[block_at(n)].extend(letters);
    }
    pages
}

/// Put the text nodes in `block` through the punctuation table.
fn mask_punctuation(block: Node<'_>) {
    for node in block.descendants() {
        if let NodeValue::Text(literal) = &mut node.data_mut().value {
            let text = normalize(literal).0;
            // A wide space at the edge of a block becomes a plain one, and
            // those do not show there.
            let parent = node.parent();
            let in_block = parent.is_some_and(|parent| parent.data().value.block());
            let mut shown = text.as_str();
            if in_block && node.previous_sibling().is_none() {
                shown = shown.trim_start_matches(SPACE);
            }
            if in_block && node.next_sibling().is_none() {
                shown = shown.trim_end_matches(SPACE);
            }
            // With nothing else in it, the block would become an empty one.
            let shown = if shown.is_empty() { &text } else { shown };
            *literal = shown.to_string().into();
        }
    }
}

fn html(block: Node<'_>) -> String {
    let mut options = options("");
    // Otherwise raw HTML renders as a placeholder and is not compared.
    options.render.r#unsafe = true;
    let mut html = String::new();
    comrak::format_html(block, &options, &mut html).expect("writing to a String cannot fail");
    html
}

/// Turns whitespace runs in HTML into one space, outside the elements where
/// they render. One mask goes over all blocks of a document in order, as HTML
/// the author wrote can leave an element open past the end of a block.
#[derive(Default)]
struct WhitespaceMask {
    exact: Option<ExactElement>,
}

/// An open element whose whitespace renders.
struct ExactElement {
    name: String,
    /// How many of its own kind are open, itself included.
    depth: usize,
}

impl WhitespaceMask {
    /// Add `html` to `page`.
    fn push(&mut self, html: &str, page: &mut String) {
        let mut rest = html;
        while !rest.is_empty() {
            let (text, after) = rest.split_at(self.next_tag(rest));
            let (tag, after) = after.split_at(after.find('>').map_or(after.len(), |i| i + 1));
            match self.exact {
                Some(_) => page.push_str(text),
                None => push_collapsed(text, page),
            }
            page.push_str(tag);
            if let Some(tag) = tag.strip_prefix('<') {
                self.pass(&tag.to_ascii_lowercase());
            }
            rest = after;
        }
    }

    /// Where the next tag in `html` starts, or its end. In an exact element
    /// only its own tags count. A `<` in a script is none.
    fn next_tag(&self, html: &str) -> usize {
        let counts = |&(i, _): &(usize, &str)| {
            self.exact.as_ref().is_none_or(|exact| {
                let name = tag_name(html[i + 1..].trim_start_matches('/'));
                name.eq_ignore_ascii_case(&exact.name)
            })
        };
        let tag = html.match_indices('<').find(counts);
        tag.map_or(html.len(), |(i, _)| i)
    }

    /// Note that `tag`, in lower case and without its `<`, opens or closes an
    /// element.
    fn pass(&mut self, tag: &str) {
        match &mut self.exact {
            Some(exact) if !tag.starts_with('/') => exact.depth += 1,
            Some(exact) if exact.depth > 1 => exact.depth -= 1,
            Some(_) => self.exact = None,
            None => {
                // Empty for a closing tag.
                let name = tag_name(tag);
                if EXACT_TAGS.contains(&name) || tag.contains("data-math-style") {
                    self.exact = Some(ExactElement {
                        name: name.to_string(),
                        depth: 1,
                    });
                }
            }
        }
    }
}

fn push_collapsed(text: &str, page: &mut String) {
    for ch in text.chars() {
        if !SPACE.contains(&ch) {
            page.push(ch);
        } else if !page.ends_with(' ') {
            page.push(' ');
        }
    }
}

/// The name at the start of `tag`, a tag without its `<` or `</`. It ends
/// where it does in a browser, so `pre-commit` is not `pre`.
pub(super) fn tag_name(tag: &str) -> &str {
    let end = tag.find(|ch: char| ch.is_ascii_whitespace() || matches!(ch, '/' | '>'));
    &tag[..end.unwrap_or(tag.len())]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(text: &str) -> String {
        let arena = Arena::new();
        let root = parse_document(&arena, text, &options(text));
        pages(text, root, &[1]).remove(0)
    }

    #[test]
    fn whitespace_counts_where_it_shows() {
        assert_eq!(page("a  b\nc\n"), page("a b c\n"));
        assert_ne!(page("`a`b\n"), page("`a` b\n"));
        assert_ne!(page("<pre>a  b</pre>\n"), page("<pre>a b</pre>\n"));
        assert_ne!(page("$a\nb$\n"), page("$a b$\n"));
        for tag in ["script", "style", "textarea", "PRE"] {
            let html = |text| page(&format!("x <{tag}>{text}</{tag}>\n"));
            assert_ne!(html("a  b"), html("a b"), "{tag}");
        }
        let nested = |text| page(&format!("x <pre><pre></pre>{text}</pre>\n"));
        assert_ne!(nested("a  b"), nested("a b"));
    }

    #[test]
    fn only_its_own_tags_count_in_an_element() {
        let html = |code, after| page(&format!("<pre>{code}</pre>\n{after}\n"));
        assert_eq!(html("a < b", "c  d"), html("a < b", "c d"));
        assert_ne!(html("a <b>c</b>  d", "e"), html("a <b>c</b> d", "e"));
        for other in ["<prefix>", "<pre-commit>", "</prefix>", "</pre-commit>"] {
            assert_eq!(html(other, "c  d"), html(other, "c d"), "{other}");
            let inside = |text| page(&format!("<pre>{other}{text}</pre>\n"));
            assert_ne!(inside("a  b"), inside("a b"), "{other}");
        }
    }

    #[test]
    fn letters_the_page_does_not_show_count() {
        let unused = page("text\n\n[label]: url\n");
        assert_ne!(unused, page("text\n\n[label]: ur\n"));
    }
}
