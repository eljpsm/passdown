//! Random documents, the same ones on every run.
//!
//! Every document has its own seed. A failure prints it, with the smallest
//! input that still fails. `PASSDOWN_SEED=n` starts from another seed, and
//! gives the document of seed `n` first.

use rayon::prelude::*;

use super::judge::judge;

/// Documents of each kind.
const COUNT: u64 = 2000;

/// A splitmix64 generator. Small, and the same on every platform.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, limit: usize) -> usize {
        usize::try_from(self.next() % limit as u64).expect("below a usize")
    }

    fn one<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.below(from.len())]
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

/// Pieces that mean something to Markdown.
#[rustfmt::skip]
const TOKENS: &[&str] = &[
    "a", "word", "x1", "9", "\u{6e2f}", "e\u{301}", " ", " ", " ", " ", "  ", "\n", "\n", "\n", "\n\n", "\t",
    "*", "**", "***", "_", "__", "~", "~~", "`", "``", "```", "~~~", "\\", "\\\n", "  \n",
    "[", "]", "(", ")", "![", "](/u)", "](/u \"t\")", "][r]", "[r]", "[^1]", "[^1]:", "[r]: /r",
    "<", ">", "<b>", "</b>", "<br>", "<!-- c -->", "<!--", "-->", "<div>", "</div>", "<code>", "</code>",
    "<https://e.x/a_b>", "https://e.x/a_b", "https://e.x/__a__", "www.e.x", "a@b.c",
    "&amp;", "&nbsp;", "&#42;", "&", ";", ":", "!", "\"", "'", ".", "$", "$$", "$x$", "|", "| - |", "|-|-|",
    "- ", "* ", "+ ", "1. ", "2) ", "10. ", "> ", "> ", "# ", "## ", "#", "===", "---", "-", "=", "+", "+++",
    "- [ ] ", "- [x] ", "[ ]", "> [!NOTE]", "    ", "\u{2014}", "\u{2013}", "\u{2026}", "\u{201c}", "\u{201d}",
    "\u{a0}", "\u{200b}", "\u{3000}", ":::", ":::note\n", "\n:::\n", "\n: ", "\n\n:   ",
];

/// A few tokens in any order, now and then in a container. Short and hostile.
fn soup(random: &mut Random) -> String {
    let count = 2 + random.below(13);
    let text: String = (0..count).map(|_| random.one(TOKENS)).collect();
    let mut text = match random.below(16) {
        0 | 1 => format!("- {}", text.replace('\n', "\n  ")),
        2 => format!("> {}", text.replace('\n', "\n> ")),
        3 => format!("1. {}", text.replace('\n', "\n   ")),
        4 => format!("x[^1]\n\n[^1]: {}", text.replace('\n', "\n    ")),
        5 => format!("| h | i |\n| - | - |\n| {} | z |", text.replace('\n', " ")),
        _ => text,
    };
    if random.chance(10) {
        text.insert_str(0, &"long ".repeat(13 + random.below(4)));
    }
    if random.chance(15) {
        text.push_str("\n\n[r]: /r");
    }
    text + "\n"
}

#[rustfmt::skip]
const WORDS: &[&str] = &[
    "the", "of", "a", "when", "gateway", "configuration", "is", "responsibility", "to", "queue", "\u{6771}\u{4eac}",
    "caf\u{e9}", "kit_b", "2*3", "v1.2.3", "$5", "C#", "AT&T", "x|y", "https://example.com/a_b", "__init__.py",
];

/// Words that would open a block at the start of a line, and other trouble.
#[rustfmt::skip]
const HAZARDS: &[&str] = &[
    "-", "+", "*", "1.", "2.", "1)", "#", ">", "=", "===", "---", "|", "~~~", "[x]", ":", "~", "+++", "<!-- c -->", "<br>",
    "<div>", "$$", "\u{2014}", "\u{2013}", "\u{2026}", "\\*", "\\#", "2\\.", "&nbsp;", "&copy;", "&#42;",
];

#[rustfmt::skip]
const MARKUP: &[(&str, &str)] = &[
    ("*", "*"), ("_", "_"), ("**", "**"), ("__", "__"), ("**_", "_**"), ("~~", "~~"), ("`", "`"), ("`` ", " ``"),
    ("$", "$"), ("[", "](/url_x \"a title\")"), ("[", "][ref]"), ("![", "](a.png)"), ("<kbd>", "</kbd>"),
    ("\"", "\""), ("(", ")"), ("\u{201c}", "\u{201d}"),
];

/// Text of up to `most` words, with line breaks if `lines`.
fn prose(random: &mut Random, most: usize, lines: bool) -> String {
    let mut text = String::new();
    for i in 0..=random.below(most) {
        if i > 0 {
            let odd = lines && random.chance(10);
            text.push_str(if odd {
                random.one(&["\n", "\n", "\n", "  \n", "\\\n"])
            } else {
                " "
            });
        }
        if random.chance(8) {
            let (open, close) = MARKUP[random.below(MARKUP.len())];
            let inside = prose(random, 5, lines);
            text.push_str(&format!("{open}{inside}{close}"));
        } else if random.chance(8) {
            text.push_str(random.one(HAZARDS));
        } else {
            text.push_str(random.one(WORDS));
        }
    }
    text
}

/// A block that a person would write, with blocks in it up to `depth` deep.
fn block(random: &mut Random, depth: usize) -> String {
    let kinds = if depth == 0 { 8 } else { 14 };
    match random.below(kinds) {
        0..=2 => prose(random, 40, true),
        3 => format!(
            "{} {}",
            random.one(&["#", "##", "####"]),
            prose(random, 6, false)
        ),
        4 => format!(
            "{}\n{}",
            prose(random, 6, false),
            random.one(&["===", "---"])
        ),
        5 => random
            .one(&[
                "---",
                "***",
                "<div>\n<p>  x\n</div>",
                "[ref]: /url",
                "<!-- c -->",
            ])
            .to_string(),
        6 => {
            let fence = random.one(&["```", "~~~", "````"]);
            let info = random.one(&["rust", " sh", "js x=1", ""]);
            format!("{fence}{info}\nlet  a = 1;\n\n  ``` b\n{fence}")
        }
        7 => {
            let mut row = || {
                format!(
                    "|{}|  {} |",
                    prose(random, 3, false),
                    prose(random, 2, false)
                )
            };
            format!("{}\n|:-|--:|\n{}\n{}", row(), row(), row())
        }
        8 => {
            let title = random.one(&["", "", "[!NOTE]\n", "[!tip] Title\n"]);
            let inside = format!("{title}{}", blocks(random, depth - 1));
            inside.lines().map(|line| format!("> {line}\n")).collect()
        }
        9 => format!(
            "Note[^n].\n\n[^n]: {}",
            indented(&blocks(random, depth - 1), 4)
        ),
        10 => {
            let forms = [
                (":::note", ":::"),
                ("::: tip Title", ":::"),
                ("::::{note}", "::::"),
                ("::: {.a} :::", ":::::"),
                (":::note", ""),
            ];
            let (open, close) = forms[random.below(forms.len())];
            format!("{open}\n{}\n{close}", blocks(random, depth - 1))
        }
        11 => {
            let marker = random.one(&["\n: ", "\n\n:   ", "\n~ "]);
            let term = prose(random, 4, false);
            let meanings = (0..=random.below(2))
                .map(|_| marker.to_string() + &indented(&blocks(random, depth - 1), 4));
            term + &meanings.collect::<String>()
        }
        _ => {
            let marker = random.one(&["-", "*", "+", "-  ", "1.", "7)", "- [ ]", "* [x]"]);
            let width = marker
                .trim_end_matches("[ ]")
                .trim_end_matches("[x]")
                .trim_end()
                .len()
                + 1;
            let between = random.one(&["\n", "\n", "\n\n"]);
            let items = (0..=random.below(4)).map(|_| {
                let inside = if random.chance(60) {
                    prose(random, 20, true)
                } else {
                    blocks(random, depth - 1)
                };
                format!(
                    "{marker} {}",
                    indented(&inside, width.max(marker.len().min(3) + 1))
                )
            });
            items.collect::<Vec<_>>().join(between)
        }
    }
}

fn blocks(random: &mut Random, depth: usize) -> String {
    let blocks: Vec<String> = (0..=random.below(4))
        .map(|_| block(random, depth))
        .collect();
    blocks.join(random.one(&["\n\n", "\n\n", "\n\n", "\n"]))
}

/// `text` with every line but the first indented.
fn indented(text: &str, by: usize) -> String {
    text.trim_end()
        .replace('\n', &format!("\n{}", " ".repeat(by)))
}

/// `text` without everything it can lose and still fail.
fn smallest(text: &str) -> String {
    let mut text: Vec<char> = text.chars().collect();
    let mut size = text.len();
    while size > 0 {
        let mut at = 0;
        while at < text.len() {
            let end = (at + size).min(text.len());
            let shorter: String = text[..at].iter().chain(&text[end..]).collect();
            if judge(&shorter).is_err() {
                text = shorter.chars().collect();
            } else {
                at += size;
            }
        }
        size /= 2;
    }
    text.into_iter().collect()
}

fn run(document: impl Fn(&mut Random) -> String + Sync) {
    let first = std::env::var("PASSDOWN_SEED").map_or(1, |seed| seed.parse().expect("a number"));
    let failed = (first..first + COUNT)
        .into_par_iter()
        .find_first(|&seed| judge(&document(&mut Random(seed))).is_err());
    if let Some(seed) = failed {
        let input = smallest(&document(&mut Random(seed)));
        let problem = judge(&input).expect_err("it still fails");
        panic!("seed {seed}: {problem}\n--- input ---\n{input}\n--- as a string ---\n{input:?}");
    }
}

#[test]
fn random_tokens() {
    run(soup);
}

#[test]
fn random_blocks() {
    run(|random| blocks(random, 2) + "\n");
}
