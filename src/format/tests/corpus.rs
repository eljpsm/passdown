//! The Markdown of a folder, held to what every test is. `script/corpus`
//! fetches real documents and runs this on them.

use std::path::Path;

use ignore::WalkBuilder;
use rayon::prelude::*;

use super::judge::judge;
use crate::diagnostics::{DiagKind, Severity};
use crate::format::format_document;

/// Real documents hardly ever have a block left as written. More files with
/// one than this, in 1000, and formatting is broken for some common case.
const LEFT_AS_WRITTEN: usize = 5;

#[test]
#[ignore = "needs a folder of documents, see script/corpus"]
fn corpus() {
    let folder = std::env::var("PASSDOWN_CORPUS").expect("PASSDOWN_CORPUS names a folder");
    let files: Vec<_> = WalkBuilder::new(&folder)
        .standard_filters(false)
        .build()
        .map(|entry| entry.expect("a readable folder").into_path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext == "md" || ext == "markdown")
        })
        .collect();
    assert!(!files.is_empty(), "no Markdown in {folder}");

    let results: Vec<(Option<String>, Vec<String>)> = files
        .par_iter()
        .filter_map(|path| {
            // Not every repository keeps to UTF-8, and passdown reads no other.
            let input = std::fs::read_to_string(path).ok()?;
            let mut notes = format_document(&input).diagnostics;
            notes.retain(|note| note.severity() == Severity::Warning);
            let whole = notes
                .iter()
                .any(|note| note.kind == DiagKind::FileLeftAsWritten);
            let problem = judge(&input).err();
            let problem =
                problem.or(whole.then(|| "the whole file is left as written".to_string()));
            Some((
                problem.map(|problem| summary(path, &problem)),
                notes.iter().map(|note| note.render(path)).collect(),
            ))
        })
        .collect();

    let left = results
        .iter()
        .filter(|(_, notes)| !notes.is_empty())
        .count();
    for note in results.iter().flat_map(|(_, notes)| notes) {
        println!("{note}");
    }
    println!(
        "{} files, {left} with a block left as written",
        results.len()
    );
    let problems: Vec<&str> = results.iter().filter_map(|(p, _)| p.as_deref()).collect();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert!(
        left * 1000 <= results.len() * LEFT_AS_WRITTEN,
        "too many files left as written"
    );
}

/// The start of a problem, without the output, as that is a whole document.
fn summary(path: &Path, problem: &str) -> String {
    let lines = problem.lines().take_while(|line| !line.starts_with("---"));
    format!(
        "{}: {}",
        path.display(),
        lines.collect::<Vec<_>>().join("\n")
    )
}
