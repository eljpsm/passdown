//! Blocks as lines, without the prefixes of the containers around them.
//! A container adds its own prefix to the lines of its content.

use comrak::nodes::{ListType, Node, NodeCodeBlock, NodeList, NodeTable, NodeValue};

use crate::diagnostics::{DiagKind, Diagnostic};

use super::inline::{Word, Words, fill, join};
use super::source::{Container, Source};
use super::table;

/// The width prose is filled to, in display columns.
const WIDTH: usize = 80;

const ALERTS: [&str; 5] = [
    "[!note]",
    "[!tip]",
    "[!important]",
    "[!warning]",
    "[!caution]",
];

/// The formatted lines of a top-level block.
pub(super) fn write(source: &Source<'_>, node: Node<'_>) -> (Vec<String>, Vec<Diagnostic>) {
    let mut writer = Writer {
        source,
        diagnostics: Vec::new(),
    };
    let page = Place {
        inside: Vec::new(),
        width: WIDTH,
    };
    let lines = writer.block(node, &page);
    (lines, writer.diagnostics)
}

struct Writer<'a, 's> {
    source: &'a Source<'s>,
    diagnostics: Vec<Diagnostic>,
}

/// Where a block stands: the containers around it as the author wrote them,
/// outermost first, and the columns left for it in the output.
struct Place {
    inside: Vec<Container>,
    width: usize,
}

impl Place {
    /// The place in a `container` here, which puts `prefix` columns before its
    /// lines in the output.
    fn enter(&self, container: Container, prefix: usize) -> Place {
        let mut inside = self.inside.clone();
        inside.push(container);
        Place {
            inside,
            width: self.width.saturating_sub(prefix),
        }
    }
}

impl Writer<'_, '_> {
    fn block(&mut self, node: Node<'_>, at: &Place) -> Vec<String> {
        match &node.data().value {
            // The line breaks in HTML and math are the author's.
            _ if has_multiline_html_or_math(node) => self.copied(node, at),
            NodeValue::Paragraph if self.starts_as_alert(node, at) => self.copied(node, at),
            NodeValue::Paragraph => {
                let lead = self.source.lead(node, &at.inside);
                fill(&lead, &self.words(node, at), at.width)
            }
            NodeValue::Heading(heading) => {
                let marker = "#".repeat(heading.level.into());
                let text = join(&self.words(node, at));
                vec![format!("{marker} {text}").trim_end_matches(' ').to_string()]
            }
            NodeValue::ThematicBreak(_) => vec!["---".to_string()],
            NodeValue::BlockQuote | NodeValue::Alert(_) => {
                let content = self.children(node, &at.enter(Container::Quote, 2), false);
                prefixed(content, "> ", "> ")
            }
            NodeValue::FootnoteDefinition(_) => self.footnote(node, at),
            NodeValue::List(list) => self.list(node, list, at),
            NodeValue::CodeBlock(code) => self.code(node, code, at),
            NodeValue::Table(table) => self.table(node, table, at),
            _ => self.copied(node, at),
        }
    }

    /// The lines of `node` as written. Code in it still needs a language.
    fn copied(&mut self, node: Node<'_>, at: &Place) -> Vec<String> {
        for inner in node.descendants() {
            let data = inner.data();
            if let NodeValue::CodeBlock(code) = &data.value
                && code.info.is_empty()
            {
                let kind = if code.fenced {
                    DiagKind::MissingCodeLanguage
                } else {
                    DiagKind::IndentedCodeBlock
                };
                self.report(inner, kind);
            }
        }
        let span = node.data().sourcepos;
        let lines = span.start.line..=span.end.line;
        self.source.lines(lines, &at.inside)
    }

    /// True for an alert marker that comrak reads as text.
    /// GitHub: looks for the marker on the page, so it can be escaped, or
    /// stand in a `<blockquote>`.
    fn starts_as_alert(&self, node: Node<'_>, at: &Place) -> bool {
        let line = node.data().sourcepos.start.line;
        let line = self.source.content_line(line, &at.inside).replace('\\', "");
        ALERTS.contains(&line.trim().to_ascii_lowercase().as_str())
    }

    fn report(&mut self, node: Node<'_>, kind: DiagKind) {
        let start = node.data().sourcepos.start;
        self.diagnostics.push(Diagnostic {
            line: start.line,
            col: start.column,
            kind,
        });
    }

    fn words(&mut self, node: Node<'_>, at: &Place) -> Vec<Word> {
        Words::new(self.source, &at.inside, &mut self.diagnostics).of(node)
    }

    /// The content of a container.
    fn children(&mut self, node: Node<'_>, at: &Place, tight: bool) -> Vec<String> {
        let mut lines = self.title(node, at);
        for child in node.children() {
            let previous = child.previous_sibling();
            if previous.is_some_and(|previous| needs_blank_line(previous, child, tight)) {
                lines.push(String::new());
            }
            lines.extend(self.block(child, at));
        }
        lines
    }

    /// The first line of a container if no block starts on it. An alert's
    /// title, a footnote's label or a checkbox can have it to itself, and is
    /// no block. A blank line after it stays.
    /// GitHub: reads an alert's title as text in some places.
    fn title(&self, node: Node<'_>, at: &Place) -> Vec<String> {
        let line = node.data().sourcepos.start.line;
        let first_child = node.first_child();
        let content = first_child.map(|child| child.data().sourcepos.start.line);
        let title = self.source.content_line(line, &at.inside);
        if content == Some(line) || title.trim().is_empty() {
            return Vec::new();
        }
        match content {
            Some(content) if content > line + 1 => vec![title, String::new()],
            _ => vec![title],
        }
    }

    fn list(&mut self, node: Node<'_>, list: &NodeList, at: &Place) -> Vec<String> {
        let mut lines = Vec::new();
        for (i, item) in node.children().enumerate() {
            if i > 0 && !list.tight {
                lines.push(String::new());
            }
            let marker = match list.list_type {
                ListType::Bullet => "- ".to_string(),
                ListType::Ordered => format!("{}. ", list.start + i),
            };
            let container = Container::Item {
                line: item.data().sourcepos.start.line,
                width: self.item_width(item, at),
            };
            let content = self.children(item, &at.enter(container, marker.len()), list.tight);
            lines.extend(prefixed(content, &marker, &" ".repeat(marker.len())));
        }
        lines
    }

    /// GitHub: adds footnotes.
    /// Its label stands before the first paragraph, as a checkbox does.
    fn footnote(&mut self, node: Node<'_>, at: &Place) -> Vec<String> {
        let line = node.data().sourcepos.start.line;
        let starts_with_text = node.first_child().is_some_and(|child| {
            matches!(child.data().value, NodeValue::Paragraph)
                || child.data().sourcepos.start.line > line
        });
        if !starts_with_text {
            return self.copied(node, at);
        }
        let content = self.children(node, &at.enter(Container::Footnote { line }, 4), false);
        prefixed(content, "", "    ")
    }

    fn code(&mut self, node: Node<'_>, code: &NodeCodeBlock, at: &Place) -> Vec<String> {
        if code.info.is_empty() {
            return self.copied(node, at);
        }
        let line = node.data().sourcepos.start.line;
        let opening = self.source.content_line(line, &at.inside);
        let info = opening
            .trim_matches([' ', '\t'])
            .trim_start_matches(char::from(code.fence_char));
        // Longer than any run in the code that could close it.
        let runs = code.literal.lines().map(|line| {
            let line = line.trim_start();
            line.len() - line.trim_start_matches('`').len()
        });
        let longest = runs.max().unwrap_or(0);
        let fence = "`".repeat((longest + 1).max(3));
        let mut lines = vec![format!("{fence}{}", info.trim_start_matches([' ', '\t']))];
        lines.extend(code.literal.lines().map(str::to_string));
        lines.push(fence);
        lines
    }

    fn table(&mut self, node: Node<'_>, table: &NodeTable, at: &Place) -> Vec<String> {
        // GitHub: drops the cells beyond the header's. The parser does too, so
        // the table is copied.
        if let Some(row) = node.children().find(|row| self.has_extra_cells(row)) {
            self.report(row, DiagKind::ExtraCells);
            return self.copied(node, at);
        }
        let rows: Vec<Vec<String>> = node
            .children()
            .map(|row| {
                row.children()
                    .map(|cell| join(&self.words(cell, at)))
                    .collect()
            })
            .collect();
        table::layout(&rows, table)
    }

    /// True for a table row with cells beyond the header's.
    fn has_extra_cells(&self, row: Node<'_>) -> bool {
        let last = row.last_child();
        let end = last.map_or(0, |cell| self.source.range(cell).end);
        let rest = self.source.slice(end..self.source.range(row).end);
        !matches!(rest.trim(), "" | "|")
    }

    /// The columns from where the containers around `item` leave off to
    /// where its content starts.
    fn item_width(&self, item: Node<'_>, at: &Place) -> usize {
        match &item.data().value {
            NodeValue::Item(item) => item.marker_offset + item.padding,
            // GitHub: shows `[ ]` at the start of an item as a checkbox.
            // comrak keeps no width for a task item. Its content starts at
            // the checkbox, one column before the symbol in it.
            NodeValue::TaskItem(task) => {
                let symbol = task.symbol_sourcepos.start;
                let line = self.source.line(symbol.line);
                let content = self.source.content_line(symbol.line, &at.inside);
                let to_checkbox = symbol.column.saturating_sub(2);
                (to_checkbox + content.len()).saturating_sub(line.len())
            }
            _ => 0,
        }
    }
}

/// True when a blank line goes between two blocks. It always does, except
/// in a tight list and between definitions, which stay as close as they are.
pub(super) fn needs_blank_line(first: Node<'_>, second: Node<'_>, tight: bool) -> bool {
    let definition = |node: Node<'_>| {
        matches!(
            node.data().value,
            NodeValue::LinkReferenceDefinition(_) | NodeValue::FootnoteDefinition(_)
        )
    };
    let may_touch = tight || definition(first) && definition(second);
    !may_touch || first.data().sourcepos.end.line + 1 < second.data().sourcepos.start.line
}

/// True for text with inline HTML or math written across lines in it.
fn has_multiline_html_or_math(block: Node<'_>) -> bool {
    block.data().value.contains_inlines()
        && block.descendants().any(|inline| {
            let data = inline.data();
            matches!(data.value, NodeValue::HtmlInline(_) | NodeValue::Math(_))
                && data.sourcepos.start.line < data.sourcepos.end.line
        })
}

/// `content` with `first` before its first line and `rest` before the others.
/// Without content, the first prefix still gets a line.
fn prefixed(mut content: Vec<String>, first: &str, rest: &str) -> Vec<String> {
    if content.is_empty() {
        content.push(String::new());
    }
    for (i, line) in content.iter_mut().enumerate() {
        let prefix = if i == 0 { first } else { rest };
        if line.is_empty() {
            *line = prefix.trim_end().to_string();
        } else {
            line.insert_str(0, prefix);
        }
    }
    content
}
