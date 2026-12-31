//! What every test holds a formatted document to: the page is the same, a
//! second run changes nothing, and no letter or digit is lost.
//!
//! This shares no code with `page`, the comparison the formatter makes when
//! it runs. A hole in one would otherwise hide in the other. So the parser
//! options and the punctuation table are spelled out here again, and the page
//! is the whole document as a reader gets it.

use std::panic::catch_unwind;

use comrak::Options;

use crate::format::format_document;

/// Elements a browser starts on a new line, so the whitespace around their
/// tags does not show.
const BLOCKS: [&str; 26] = [
    "blockquote",
    "br",
    "dd",
    "details",
    "div",
    "dl",
    "dt",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "li",
    "ol",
    "p",
    "pre",
    "section",
    "summary",
    "table",
    "tbody",
    "td",
    "th",
    "tr",
    "ul",
];

/// What is wrong with the way `input` gets formatted, if anything.
pub(super) fn judge(input: &str) -> Result<(), String> {
    let format = |text: &str| {
        let text = text.to_string();
        catch_unwind(move || format_document(&text).output).map_err(|_| "it panics".to_string())
    };
    let output = format(input)?;
    let again = format(&output)?;
    compare(input, &output, &again)
}

fn compare(input: &str, output: &str, again: &str) -> Result<(), String> {
    if again != output {
        return Err(format!(
            "a second run changes it\n--- first ---\n{output}\n--- second ---\n{again}"
        ));
    }
    for github in [false, true] {
        let (before, after) = (page(input, github), page(output, github));
        if before != after {
            let mut lines = before.lines().zip(after.lines());
            let (before, after) = lines.find(|(a, b)| a != b).unwrap_or_default();
            return Err(format!(
                "the page changes, as on GitHub: {github}\n- {before}\n+ {after}\n--- output ---\n{output}"
            ));
        }
    }
    if letters(input) != letters(output) || digits(&ascii(input)) != digits(&ascii(output)) {
        return Err(format!("text is lost\n--- output ---\n{output}"));
    }
    Ok(())
}

fn letters(text: &str) -> String {
    text.chars().filter(|ch| ch.is_alphabetic()).collect()
}

/// The digits of `text`, without what could be the number of a list item, as
/// the style counts those anew.
fn digits(text: &str) -> String {
    let mut digits = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(|ch: char| ch.is_ascii_digit()) {
        let run = &rest[start..];
        let len = run.bytes().take_while(u8::is_ascii_digit).count();
        rest = &run[len..];
        let after = rest.strip_prefix(['.', ')']);
        let ends =
            |after: &str| after.is_empty() || after.starts_with([' ', '\t', '\n', '\r', '\\', '|']);
        if !after.is_some_and(ends) {
            digits.push_str(&run[..len]);
        }
    }
    digits
}

/// The page as HTML, without what a browser does not show.
fn page(text: &str, github: bool) -> String {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let text = text.replace('\r', "\n");
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.footnotes = true;
    options.extension.tasklist = true;
    options.extension.strikethrough = true;
    options.extension.math_dollars = true;
    options.extension.alerts = !github;
    options.extension.block_directive = !github;
    options.extension.description_lists = !github;
    options.extension.autolink = github;
    let toml = text.lines().next() == Some("+++");
    options.extension.front_matter_delimiter = Some(if toml { "+++" } else { "---" }.to_string());
    options.render.r#unsafe = true;
    let html = comrak::markdown_to_html(&text, &options);

    let mut out = String::new();
    let mut rest = html.as_str();
    // In the author's own `<code>`, punctuation stays as typed.
    let mut literal = false;
    while !rest.is_empty() {
        let start = rest.find('<').unwrap_or(rest.len());
        let text = if literal {
            rest[..start].to_string()
        } else {
            ascii(&rest[..start])
        };
        push_text(&mut out, &text);
        rest = &rest[start..];

        let end = rest.find('>').map_or(rest.len(), |end| end + 1);
        let name = rest.trim_start_matches(['<', '/']);
        let name = name.split(|ch: char| !ch.is_ascii_alphanumeric()).next();
        let name = name.unwrap_or_default().to_ascii_lowercase();
        let opens = !rest.starts_with("</");
        let block = BLOCKS.contains(&name.as_str());
        if block {
            out.truncate(out.trim_end_matches(' ').len());
        }
        let exact = ["pre", "script", "style", "textarea"].contains(&name.as_str())
            || rest[..end].contains("data-math-style");
        // Whitespace shows in these, so they are taken whole.
        let end = if opens && exact {
            let close = format!("</{name}");
            let mut after = rest.match_indices(&close).map(|(i, _)| i + close.len());
            // Not `</prefix>` for `<pre>`.
            let after = after.find(|&i| rest[i..].starts_with(['>', ' ', '\n']));
            let end = after.and_then(|i| rest[i..].find('>').map(|end| i + end + 1));
            end.unwrap_or(rest.len())
        } else {
            end
        };
        if name == "code" || name == "kbd" {
            literal = opens;
        }
        match rest[..end].split_once(" alt=\"") {
            Some((before, alt)) if name == "img" => {
                let (alt, after) = alt.split_once('"').unwrap_or((alt, ""));
                out.push_str(&format!("{before} alt=\""));
                push_text(&mut out, &ascii(alt));
                out.push_str(&format!("\"{after}"));
            }
            _ => out.push_str(&rest[..end]),
        }
        if block {
            literal = false;
            // Stands for the edge of the block until the text after it.
            out.push('\n');
        }
        rest = &rest[end..];
    }
    out.trim_end().to_string()
}

fn push_text(out: &mut String, text: &str) {
    for ch in text.chars() {
        if !matches!(ch, ' ' | '\t' | '\n' | '\x0c' | '\r') {
            out.push(ch);
        } else if !out.ends_with([' ', '\n']) {
            out.push(' ');
        }
    }
}

/// The punctuation the README says becomes ASCII, as it reads in HTML.
fn ascii(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '\u{201C}'..='\u{201F}' => out.push_str("&quot;"),
            '\u{2018}'..='\u{201B}' => out.push('\''),
            '\u{2026}' => out.push_str("..."),
            '\u{2014}' | '\u{2015}' => out.push_str("--"),
            '\u{2010}' | '\u{2011}' | '\u{2013}' | '\u{2212}' => out.push('-'),
            '\u{A0}' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{3000}' => out.push(' '),
            '\u{AD}' | '\u{200B}' | '\u{FEFF}' => {}
            _ => out.push(ch),
        }
    }
    out
}

/// The judge has to see what it is there for.
#[test]
fn judge_sees_changes() {
    let same = |a, b| page(a, false) == page(b, false) && page(a, true) == page(b, true);
    assert!(same("* a\n  b\n", "- a b\n"));
    assert!(same("\u{201C}a\u{201D}\u{2026}\n", "\"a\"...\n"));
    assert!(!same("a b\n", "ab\n"));
    assert!(!same("a <input> b\n", "a<input>b\n"));
    assert!(!same("*a*\n", "**a**\n"));
    assert!(!same("- a\n- b\n", "- a\n\n- b\n"));
    assert!(!same("<code>a\u{2014}b</code>\n", "<code>a--b</code>\n"));
    assert!(!same("https://e.x/__a__\n", "https://e.x/**a**\n"));
    assert!(!same("`a`\n\n[b]: /c\n\n[b]\n", "`a`\n\n[b]\n"));
    assert_eq!(
        digits("1. a 2 b3 4.5\n10) c\n"),
        digits("7. a 2 b3 4.5\n8. c\n")
    );
    assert_ne!(digits("a 2\n"), digits("a\n"));
    assert!(!same("<pre>a  b</pre>\n", "<pre>a b</pre>\n"));
    assert!(!same(
        "<pre></pre-x>a  b</pre>\n",
        "<pre></pre-x>a b</pre>\n"
    ));
    assert!(!same("$a\nb$\n", "$a b$\n"));
    assert!(!same(":::note\na\n:::\n", ":::note a :::\n"));
    assert!(!same("a\n:::note\nb\n:::\n", "a\n\n:::note\nb\n:::\n"));
    assert!(!same("a\n: b\n", "a : b\n"));

    let problem = |input, output, again| compare(input, output, again).unwrap_err();
    assert_eq!(compare("a  b\n", "a b\n", "a b\n"), Ok(()));
    assert!(problem("a\n", "a\n", "b\n").starts_with("a second run"));
    assert!(problem("*a*\n", "a\n", "a\n").starts_with("the page"));
    let url = ("https://e.x/__a__\n", "https://e.x/**a**\n");
    assert!(problem(url.0, url.1, url.1).ends_with(url.1));
    // No link uses these, so the page does not show them.
    assert!(problem("[a]: /b\n", "[a]: /\n", "[a]: /\n").starts_with("text is lost"));
    assert!(problem("[a]: /1\n", "[a]: /\n", "[a]: /\n").starts_with("text is lost"));
}
