//! Short documents, each for one thing the formatter does to a whole one.

use crate::diagnostics::{DiagKind, Diagnostic};
use crate::format::format_document;

#[test]
fn crlf_input_is_normalized_to_lf() {
    let result = format_document("para one\r\nwraps\r\n\r\npara two\r\n");
    assert_eq!(result.output, "para one wraps\n\npara two\n");
}

#[test]
fn lone_carriage_returns_are_normalized_to_lf() {
    assert_eq!(format_document("a\rb\r").output, "a b\n");
}

#[test]
fn leading_boms_are_stripped() {
    assert_eq!(format_document("\u{feff}# Title\n").output, "# Title\n");
    assert_eq!(format_document("\u{feff}\u{feff}a\n").output, "a\n");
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
fn yaml_front_matter_passes_through() {
    let input = "---\ntitle: post\n---\n\nBody.\n";
    assert_eq!(format_document(input).output, input);
}

#[test]
fn inline_math_stays_as_written() {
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
    assert_eq!(format_document("$$- x$$\n").output, "$$- x$$\n");
    assert_eq!(format_document("$$a + b$$\n").output, "$$a + b$$\n");
}

#[test]
fn code_without_a_language_is_an_error_by_kind() {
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
fn a_break_does_not_become_front_matter() {
    let input = "\n---\n\ntext   here\n\n---\n";
    let result = format_document(input);
    assert_eq!(result.output, "\n---\n\ntext here\n\n---\n");
    let kinds: Vec<_> = result
        .diagnostics
        .iter()
        .map(|d| (d.line, &d.kind))
        .collect();
    assert_eq!(kinds, [(2, &DiagKind::LeftAsWritten)]);
}

#[test]
fn file_is_left_as_written_when_no_block_is_to_blame() {
    // The line ending every block gets adds a line to this fence.
    let input = "- ```\n\n  ";
    let result = format_document(input);
    assert_eq!(result.output, input);
    let kinds: Vec<_> = result.diagnostics.iter().map(|d| &d.kind).collect();
    assert_eq!(
        kinds,
        [&DiagKind::FileLeftAsWritten, &DiagKind::MissingCodeLanguage]
    );
}

#[test]
fn dollar_amounts_stay_prose() {
    let input = "costs $5 and $10 today\n";
    assert_eq!(format_document(input).output, input);
}
