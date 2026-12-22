//! Fixture harness. Each `tests/fixtures/<case>/` holds `input.md`,
//! `expected.md`, and `expected.diags` when the input gets diagnostics. Each
//! input goes past the judge as well, so a blessed mistake still fails.
//!
//! Bless expected files with: `PASSDOWN_BLESS=1 cargo test`

use std::path::{Path, PathBuf};

use super::judge::judge;
use crate::format::format_document;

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

        if let Err(problem) = judge(&input) {
            failures.push(format!("{name}: {problem}"));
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
