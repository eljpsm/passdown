use comrak::nodes::{NodeTable, TableAlignment};
use unicode_width::UnicodeWidthStr;

/// Lay out rows of written cells, the header first, with columns padded to
/// the widest cell by display width.
pub(super) fn layout(rows: &[Vec<String>], table: &NodeTable) -> Vec<String> {
    // At least 3, so every delimiter form fits, `:-:` included.
    let widths: Vec<usize> = (0..table.num_columns)
        .map(|i| {
            let cells = rows.iter().map(|row| row[i].width());
            cells.max().unwrap_or(0).max(3)
        })
        .collect();
    let mut lines: Vec<String> = rows
        .iter()
        .map(|row| {
            line(
                row.iter()
                    .zip(&widths)
                    .map(|(cell, width)| format!("{cell}{}", " ".repeat(width - cell.width()))),
            )
        })
        .collect();
    let delimiters = widths.iter().zip(&table.alignments);
    lines.insert(
        1,
        line(delimiters.map(|(&width, alignment)| match alignment {
            TableAlignment::None => "-".repeat(width),
            TableAlignment::Left => format!(":{}", "-".repeat(width - 1)),
            TableAlignment::Right => format!("{}:", "-".repeat(width - 1)),
            TableAlignment::Center => format!(":{}:", "-".repeat(width - 2)),
        })),
    );
    lines
}

fn line(cells: impl Iterator<Item = String>) -> String {
    format!("| {} |", cells.collect::<Vec<_>>().join(" | "))
}
