//! Fixture harness. Each `tests/fixtures/<case>/` holds `input.md` and
//! `expected.md`. Every case asserts three properties:
//!
//! 1. `format(input) == expected`
//! 2. idempotency: `format(expected) == expected`
//! 3. HTML equivalence: input and expected render the same, as
//!    `verify::html` defines it
//!
//! The last two are checked without the runtime check, which would pass
//! them trivially. A case the runtime check rejects fails, unless its name
//! starts with `fallback`. Such a case holds input passdown cannot format
//! yet, and fails once it can.
//!
//! Bless expected files with: `PASSDOWN_BLESS=1 cargo test`

use std::path::{Path, PathBuf};

use super::{clean_input, format_document, format_unchecked, verify};
use crate::diagnostics::DiagKind;

#[test]
fn fixtures() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let bless = std::env::var_os("PASSDOWN_BLESS").is_some();

    let mut cases: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("tests/fixtures must exist")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .collect();
    cases.sort();
    assert!(!cases.is_empty(), "no fixture cases found");

    let mut failures: Vec<String> = Vec::new();
    for case in &cases {
        let name = case.file_name().unwrap().to_string_lossy().to_string();
        let input = read(&case.join("input.md"));
        let result = format_document(&input);

        let expected_path = case.join("expected.md");
        if bless {
            std::fs::write(&expected_path, &result.output).unwrap();
        }
        let expected = read(&expected_path);

        let left = result
            .diagnostics
            .iter()
            .find(|d| matches!(d.kind, DiagKind::ChangesRendering | DiagKind::Unstable));
        let fallback = name.starts_with("fallback");
        match (left, fallback) {
            (Some(left), false) => {
                failures.push(format!(
                    "{name}: LEFT UNCHANGED: {:?}\n--- rejected output ---\n{}",
                    left.kind,
                    format_unchecked(&input).output
                ));
                continue;
            }
            (None, true) => {
                failures.push(format!(
                    "{name}: no longer left unchanged; swap its input for another known-broken one"
                ));
                continue;
            }
            _ => {}
        }

        if result.output != expected {
            failures.push(format!(
                "{name}: format(input) != expected\n--- got ---\n{}\n--- expected ---\n{}",
                result.output, expected
            ));
            continue;
        }

        let rendered_diags = result
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.render(Path::new("input.md")) + "\n")
            .collect::<String>();
        let diags_path = case.join("expected.diags");
        if bless {
            if rendered_diags.is_empty() {
                let _ = std::fs::remove_file(&diags_path);
            } else {
                std::fs::write(&diags_path, &rendered_diags).unwrap();
            }
        }
        let expected_diags = if diags_path.exists() {
            read(&diags_path)
        } else {
            String::new()
        };
        if rendered_diags != expected_diags {
            failures.push(format!(
                "{name}: diagnostics mismatch\n--- got ---\n{rendered_diags}\n--- expected ---\n{expected_diags}"
            ));
        }

        if fallback {
            continue;
        }

        let again = format_unchecked(&expected);
        if again.output != expected {
            failures.push(format!(
                "{name}: NOT IDEMPOTENT\n--- second pass ---\n{}\n--- first pass ---\n{}",
                again.output, expected
            ));
        }

        let html_in = verify::html_of(&clean_input(&input));
        let html_out = verify::html_of(&expected);
        if html_in != html_out {
            failures.push(format!(
                "{name}: HTML MEANING CHANGED\n--- input html ---\n{html_in}\n--- output html ---\n{html_out}"
            ));
        }
    }

    if !failures.is_empty() {
        panic!(
            "{} fixture failure(s):\n\n{}",
            failures.len(),
            failures.join("\n\n========\n\n")
        );
    }
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()))
}
