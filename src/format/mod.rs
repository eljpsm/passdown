//! The formatter: comrak as parser only, plus a hand-written serializer.
//! The serializer keeps the original source lines alongside the AST so
//! disable directives can be reproduced verbatim via sourcepos. See
//! `state::Serializer` for the prefix stack and `inline::Chunk` with
//! `wrap::wrap` for wrapping, the two invariants everything else hangs on.
//! `format` is the serializer alone. `format_document` verifies its output:
//! it must render the same (`render::html`) and format to itself.

mod block;
mod code;
mod directives;
mod escape;
mod inline;
mod list;
mod normalize;
mod render;
mod state;
mod table;
mod wrap;

#[cfg(test)]
mod fixture_tests;

use std::borrow::Cow;
use std::collections::HashMap;

use comrak::nodes::{AstNode, NodeValue};
use comrak::{Arena, Options, parse_document};

use crate::diagnostics::{DiagKind, Diagnostic, Severity};
use state::Serializer;

/// Formatted output plus diagnostics located against the input.
pub(crate) struct FormatResult {
    pub(crate) output: String,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

/// The parser configuration is part of passdown's output contract: only the
/// extensions the fixed style supports, autolink off (bare URLs stay text),
/// smart punctuation off (we enforce the exact reverse). The front matter
/// delimiter comes from the document itself: `+++` (TOML) when the first
/// line is exactly that, `---` (YAML) otherwise. comrak takes only one.
fn comrak_options(input: &str) -> Options<'static> {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.footnotes = true;
    options.extension.tasklist = true;
    options.extension.strikethrough = true;
    options.extension.alerts = true;
    options.extension.math_dollars = true;
    let delimiter = if input.starts_with("+++\n") || input == "+++" {
        "+++"
    } else {
        "---"
    };
    options.extension.front_matter_delimiter = Some(delimiter.to_string());
    options
}

/// Format one Markdown document. Pure and deterministic: the same input
/// always yields the same output.
///
/// The serializer avoids reparse hazards by hand, case by case, so a gap
/// would change the page in silence. Output that differs from the input is
/// verified instead. Output that fails is dropped, and the input comes back
/// as written (BOM and CRLF too) with an error.
///
/// Verifying parses the input once more and the output twice, so a file
/// that changes takes about 3.5 times as long. A formatted file is not
/// verified and costs nothing extra.
///
/// black has the same shape: `format_file_contents` runs the formatter, then
/// `check_stability_and_equivalence`
/// (<https://github.com/psf/black/blob/main/src/black/__init__.py>).
/// rustfmt likewise keeps the source and reports an error where formatting
/// would lose a comment (`ErrorKind::LostComment` in
/// <https://github.com/rust-lang/rustfmt/blob/main/src/lib.rs>).
pub(crate) fn format_document(input: &str) -> FormatResult {
    let text = clean_input(input);
    let result = format(&text);
    // `format` is deterministic, so output equal to its input renders the
    // same and formats to itself. Cleaning alone needs no verifying.
    if result.output == *text {
        return result;
    }
    match verify(&text, &result.output) {
        Ok(()) => result,
        Err(kind) => left_unchanged(input, result.diagnostics, kind),
    }
}

/// Format cleaned `text` with the serializer alone, unverified. Tests use it
/// to see the output `format_document` rejects.
fn format(text: &str) -> FormatResult {
    let arena = Arena::new();
    let root = parse(&arena, text);
    let mut serializer = Serializer::new(text.lines().collect());
    directives::serialize_document(&mut serializer, root);
    let diagnostics = std::mem::take(&mut serializer.diags);
    FormatResult {
        output: serializer.finish(),
        diagnostics,
    }
}

/// Ok when `output`, formatted from cleaned `text`, is safe to write: it
/// renders the same and formats to itself. Rendering is checked first.
/// Output that renders differently is often unstable too, and the rendering
/// is the cause.
fn verify(text: &str, output: &str) -> Result<(), DiagKind> {
    if render::html(text) != render::html(output) {
        return Err(DiagKind::ChangesRendering);
    }
    if format(output).output != output {
        return Err(DiagKind::Unstable);
    }
    Ok(())
}

/// The input as written, with `kind` and the errors found in it. Notes
/// describe rewrites that no longer happen, so they are dropped.
fn left_unchanged(input: &str, diagnostics: Vec<Diagnostic>, kind: DiagKind) -> FormatResult {
    let left = Diagnostic {
        line: 1,
        col: 1,
        kind,
    };
    let errors = diagnostics
        .into_iter()
        .filter(|diagnostic| diagnostic.severity() == Severity::Error);
    FormatResult {
        output: input.to_string(),
        diagnostics: std::iter::once(left).chain(errors).collect(),
    }
}

/// The tree of cleaned `text`, as both the serializer and `render` see it.
fn parse<'a>(arena: &'a Arena<'a>, text: &str) -> &'a AstNode<'a> {
    let root = parse_document(arena, text, &comrak_options(text));
    restore_footnote_labels(root, &text.lines().collect::<Vec<_>>());
    root
}

/// comrak turns Unicode whitespace in a footnote label into ASCII spaces,
/// which a definition label cannot hold (`[^a b]:` is a link definition).
/// Put back each definition's label as written in the source, on it and on
/// every reference to it.
fn restore_footnote_labels<'a>(root: &'a AstNode<'a>, source_lines: &[&str]) {
    let mut written = HashMap::new();
    for node in root.descendants() {
        let mut data = node.data.borrow_mut();
        let start = data.sourcepos.start;
        // The 1-based column is that of `[`.
        if let NodeValue::FootnoteDefinition(def) = &mut data.value
            && let Some((label, _)) = source_lines
                .get(start.line - 1)
                .and_then(|line| line.get(start.column - 1..))
                .and_then(|rest| rest.strip_prefix("[^"))
                .and_then(|rest| rest.split_once(']'))
        {
            written.insert(def.name.clone(), label.to_string());
            def.name = label.to_string();
        }
    }
    for node in root.descendants() {
        if let NodeValue::FootnoteReference(reference) = &mut node.data.borrow_mut().value
            && let Some(label) = written.get(&reference.name)
        {
            reference.name = label.clone();
        }
    }
}

/// The folded labels of every footnote definition in `text`, used or not.
pub(super) fn footnote_labels(text: &str) -> Vec<String> {
    let arena = Arena::new();
    let mut options = comrak_options(text);
    options.parse.leave_footnote_definitions = true;
    let root = parse_document(&arena, text, &options);
    root.descendants()
        .filter_map(|node| match &node.data.borrow().value {
            NodeValue::FootnoteDefinition(def) => Some(fold_label(&def.name)),
            _ => None,
        })
        .collect()
}

/// A footnote label as comrak compares it: whitespace runs collapsed, case
/// folded.
pub(super) fn fold_label(label: &str) -> String {
    let collapsed = label.split_whitespace().collect::<Vec<_>>().join(" ");
    caseless::default_case_fold_str(&collapsed)
}

/// Strip a leading BOM and normalize line endings to LF before parsing, so
/// sourcepos-based verbatim extraction never sees `\r`.
fn clean_input(input: &str) -> Cow<'_, str> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    if input.contains('\r') {
        Cow::Owned(input.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crlf_input_is_normalized_to_lf() {
        let result = format_document("para one\r\nwraps\r\n\r\npara two\r\n");
        assert_eq!(result.output, "para one wraps\n\npara two\n");
    }

    #[test]
    fn lone_carriage_returns_normalize_too() {
        assert_eq!(format_document("a\rb\r").output, "a b\n");
    }

    #[test]
    fn leading_bom_is_stripped() {
        assert_eq!(format_document("\u{feff}# Title\n").output, "# Title\n");
    }

    #[test]
    fn toml_front_matter_passes_through() {
        let input = "+++\ntitle = \"Hugo post\"\n+++\n\nBody   text.\n";
        let expected = "+++\ntitle = \"Hugo post\"\n+++\n\nBody text.\n";
        assert_eq!(format_document(input).output, expected);
    }

    #[test]
    fn unclosed_toml_fence_is_prose() {
        let input = "+++\nnot front matter\n";
        assert_eq!(format_document(input).output, "+++ not front matter\n");
    }

    #[test]
    fn toml_fence_with_trailing_words_is_prose() {
        let input = "+++ words here\nmore\n+++\n";
        assert_eq!(format_document(input).output, "+++ words here more +++\n");
    }

    #[test]
    fn yaml_front_matter_still_passes_through() {
        let input = "---\ntitle: post\n---\n\nBody.\n";
        assert_eq!(format_document(input).output, input);
    }

    #[test]
    fn inline_math_is_not_escaped() {
        let input = "Inline $x_i + y_2$ prose.\n";
        assert_eq!(format_document(input).output, input);
    }

    #[test]
    fn display_math_block_form_is_preserved() {
        let input = "$$\n\\sum_{i=0}^n x_i\n$$\n";
        assert_eq!(format_document(input).output, input);
    }

    #[test]
    fn single_line_display_math_stays_inline() {
        // Not expanded to the block form: content moved onto its own line
        // could interrupt the paragraph on reparse (see sole_display_math).
        assert_eq!(format_document("$$- x$$\n").output, "$$- x$$\n");
        assert_eq!(format_document("$$a + b$$\n").output, "$$a + b$$\n");
    }

    #[test]
    fn indented_code_gets_its_own_diagnostic() {
        use crate::diagnostics::DiagKind;
        let indented = format_document("    code\n");
        assert_eq!(indented.output, "    code\n");
        assert!(matches!(
            indented.diagnostics[..],
            [Diagnostic {
                kind: DiagKind::IndentedCodeBlock,
                ..
            }]
        ));

        let fence = format_document("```\ncode\n```\n");
        assert_eq!(fence.output, "```\ncode\n```\n");
        assert!(matches!(
            fence.diagnostics[..],
            [Diagnostic {
                kind: DiagKind::MissingCodeLanguage,
                ..
            }]
        ));
    }

    #[test]
    fn footnote_label_whitespace_is_kept() {
        for space in ['\u{c}', '\u{b}', '\u{85}', '\u{2028}'] {
            let input = format!("Text[^a{space}b].\n\n[^a{space}b]: Note.\n");
            assert_eq!(format_document(&input).output, input);
        }
    }

    #[test]
    fn emphasis_filling_a_star_parent_uses_underscores() {
        let out = |input: &str| format_document(input).output;
        assert_eq!(out("__*a*__\n"), "**_a_**\n");
        assert_eq!(out("_*a*_\n"), "*_a_*\n");
        assert_eq!(out("_*_a_*_\n"), "*_*a*_*\n");
        assert_eq!(out("_**a**_\n"), "***a***\n");
        assert_eq!(out("**_a_ b**\n"), "***a* b**\n");
        // A strong at the edge, or a parent exposed to an outer run, keeps
        // `*`, which renders differently, so the file is left as written.
        for input in ["**___.___**\n", "**_**a**_**\n", "__~~**_a_**~~__\n"] {
            assert_eq!(out(input), input);
        }
    }

    #[test]
    fn footnotes_go_before_unclosed_html() {
        for open in ["<pre>", "<!--", "<?", "<!a", "<![CDATA["] {
            let input = format!("Text[^1].\n\n[^1]: Note.\n\n{open}\n");
            assert_eq!(format_document(&input).output, input);
        }
        let closed = "Text[^1].\n\n[^1]: Note.\n\n<!a>\n";
        let expected = "Text[^1].\n\n<!a>\n\n[^1]: Note.\n";
        assert_eq!(format_document(closed).output, expected);
    }

    #[test]
    fn space_before_a_backslash_break_is_kept() {
        assert_eq!(format_document("a \\\nb\n").output, "a \\\nb\n");
        assert_eq!(format_document("a\\\nb\n").output, "a\\\nb\n");
        assert_eq!(format_document("a\n\\\nb\n").output, "a \\\nb\n");
    }

    #[test]
    fn unsafe_output_leaves_the_input_unchanged() {
        // Each of these is a formatter bug. Remove an entry once it is fixed.
        for input in [
            "x \\~a~ y\n",
            "**-in=**_file_\n",
            "use **.*jpg**\n",
            "x \\![a](b) y\n",
            "999999999. a\n999999999. b\n",
        ] {
            assert_ne!(format(&clean_input(input)).output, input);
            let result = format_document(input);
            assert_eq!(result.output, input);
            assert!(matches!(
                result.diagnostics[0].kind,
                DiagKind::ChangesRendering | DiagKind::Unstable
            ));
        }
        let crlf = "\u{feff}use **.*jpg**\r\n\r\nmore  text\r\n";
        assert_eq!(format_document(crlf).output, crlf);
    }

    #[test]
    fn verify_names_the_failure() {
        assert_eq!(verify("a b\n", "a  b\n"), Err(DiagKind::Unstable));
        assert_eq!(verify("a\n", "*a*\n"), Err(DiagKind::ChangesRendering));
        assert_eq!(verify("a  b\n", "a b\n"), Ok(()));
    }

    #[test]
    fn only_cleaning_needs_no_check() {
        let result = format_document("\u{feff}a\r\n");
        assert_eq!(result.output, "a\n");
        assert!(result.diagnostics.is_empty());
    }

    #[test]
    fn dollar_amounts_stay_prose() {
        let input = "costs $5 and $10 today\n";
        assert_eq!(format_document(input).output, input);
    }
}
