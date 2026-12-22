use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Fixable by `fix`; reported by `check`.
    Note,
    /// Left as written. Both subcommands report it, and neither fails.
    Warning,
    /// Unfixable; both subcommands report it and exit nonzero.
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagKind {
    /// A code fence with no language tag. A language can't be guessed, so
    /// this is unfixable.
    MissingCodeLanguage,
    /// An indented (4-space) code block. It can never carry a language, so
    /// it is unfixable until converted to a fence by hand.
    IndentedCodeBlock,
    /// Non-ASCII punctuation rewritten by the fixed table in `normalize`.
    NonAsciiPunct { ch: char, replacement: &'static str },
    /// A block that would not look the same formatted, or not settle.
    LeftAsWritten,
    /// The same for a whole document, when no single block is to blame.
    FileLeftAsWritten,
    /// A table row with cells beyond the header's, which no reader sees.
    ExtraCells,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// 1-indexed source line.
    pub line: usize,
    /// 1-indexed source column.
    pub col: usize,
    pub kind: DiagKind,
}

impl Diagnostic {
    pub fn severity(&self) -> Severity {
        match self.kind {
            DiagKind::MissingCodeLanguage | DiagKind::IndentedCodeBlock => Severity::Error,
            DiagKind::NonAsciiPunct { .. } => Severity::Note,
            DiagKind::LeftAsWritten | DiagKind::FileLeftAsWritten | DiagKind::ExtraCells => {
                Severity::Warning
            }
        }
    }

    pub fn render(&self, path: &Path) -> String {
        let loc = format!("{}:{}:{}", path.display(), self.line, self.col);
        match &self.kind {
            DiagKind::MissingCodeLanguage => {
                format!("{loc}: error: code fence has no language (use \"text\" for plain text)")
            }
            DiagKind::IndentedCodeBlock => {
                format!(
                    "{loc}: error: indented code block (convert to a fenced block with a language)"
                )
            }
            DiagKind::NonAsciiPunct { ch, replacement } => {
                format!("{loc}: note: non-ASCII punctuation {ch:?} (replaced with {replacement:?})")
            }
            DiagKind::LeftAsWritten => {
                format!("{loc}: note: left as written, formatting would change the page")
            }
            DiagKind::FileLeftAsWritten => {
                format!("{loc}: note: file left as written, formatting would change the page")
            }
            DiagKind::ExtraCells => {
                format!("{loc}: note: table left as written, row has more cells than the header")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(kind: DiagKind) -> String {
        Diagnostic {
            line: 3,
            col: 1,
            kind,
        }
        .render(Path::new("doc.md"))
    }

    #[test]
    fn messages() {
        assert_eq!(
            render(DiagKind::MissingCodeLanguage),
            "doc.md:3:1: error: code fence has no language (use \"text\" for plain text)"
        );
        assert_eq!(
            render(DiagKind::IndentedCodeBlock),
            "doc.md:3:1: error: indented code block (convert to a fenced block with a language)"
        );
    }

    #[test]
    fn severities() {
        let diag = |kind| Diagnostic {
            line: 1,
            col: 1,
            kind,
        };
        assert_eq!(
            diag(DiagKind::MissingCodeLanguage).severity(),
            Severity::Error
        );
        assert_eq!(
            diag(DiagKind::IndentedCodeBlock).severity(),
            Severity::Error
        );
        assert_eq!(
            diag(DiagKind::NonAsciiPunct {
                ch: '\u{2014}',
                replacement: "--"
            })
            .severity(),
            Severity::Note
        );
        assert_eq!(
            diag(DiagKind::FileLeftAsWritten).severity(),
            Severity::Warning
        );
    }
}
