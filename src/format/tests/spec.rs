//! The examples of the CommonMark and GitHub specs, as input.

use std::path::Path;

use super::judge::judge;
use crate::diagnostics::Severity;
use crate::format::format_document;

/// How many blocks of the examples are left as written. A parser update that
/// gets source positions wrong could pass every other test, as a block that
/// comes out wrong is left as written. It would push this number up.
const LEFT_AS_WRITTEN: usize = 17;

/// The name and text of every example.
fn examples() -> impl Iterator<Item = (&'static str, &'static str)> {
    let files = [
        include_str!("../../../tests/spec/commonmark.txt"),
        include_str!("../../../tests/spec/gfm.txt"),
    ];
    let examples = files.map(|file| file.split("%%% ").skip(1));
    examples
        .into_iter()
        .flatten()
        .map(|example| example.split_once('\n').expect("a name on its own line"))
}

#[test]
fn examples_format_cleanly() {
    let problems: Vec<String> = examples()
        .filter_map(|(name, text)| {
            let problem = judge(text).err()?;
            Some(format!("{name}: {problem}\n--- input ---\n{text}"))
        })
        .collect();
    assert!(problems.is_empty(), "{}", problems.join("\n\n"));
}

#[test]
fn few_examples_are_left_as_written() {
    let notes: Vec<String> = examples()
        .flat_map(|(name, text)| {
            let diagnostics = format_document(text).diagnostics;
            diagnostics
                .into_iter()
                .filter(|diagnostic| diagnostic.severity() == Severity::Warning)
                .map(|diagnostic| diagnostic.render(Path::new(name)))
        })
        .collect();
    assert_eq!(notes.len(), LEFT_AS_WRITTEN, "{}", notes.join("\n"));
}
