//! The Markdown subset a book page is written in, read into blocks and inline spans. No HTML, no images, no
//! rendering: the page's renderer (`wb-core`'s `markdown`) and the link resolver both read this one tree, so what the
//! check sees is what the page draws.
//!
//! Blocks: headings (`#` to `######`), paragraphs, bulleted and numbered lists, block quotes, tables and fenced code.
//! Inline: `` `code` ``, `**bold**`, `*italic*` and `[text](target)`. A mark with no closing partner stays as typed, so
//! a reply that is still arriving does not flicker into markup.

/// A fenced block: ```` ```<lang> <attr>=<value> ````.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fence {
    /// The info string's first word (`bench`, `text`, `view`, ...), empty when there is none.
    pub lang: String,
    /// `id=<id>`: the name a link value `#<id>` refers to.
    pub id: Option<String>,
    /// `file=<path>`: a quote of a workbench file.
    pub file: Option<String>,
    /// `name=<view>`: the view a `view` component fence names.
    pub name: Option<String>,
    /// The lines between the fences, each ending in a newline; empty for an empty fence.
    pub body: String,
    /// The opening fence's line, from 1.
    pub line: usize,
}

/// One inline span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inline {
    Text(String),
    Code(String),
    Strong(Vec<Inline>),
    Em(Vec<Inline>),
    /// `[text](target)`; `line` is the line the link starts on.
    Link {
        text: Vec<Inline>,
        target: String,
        line: usize,
    },
}

/// One block. `line` is the block's first line, from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Heading {
        level: u8,
        inlines: Vec<Inline>,
        line: usize,
    },
    Paragraph {
        inlines: Vec<Inline>,
        line: usize,
    },
    List {
        numbered: bool,
        items: Vec<Vec<Inline>>,
        line: usize,
    },
    Quote {
        blocks: Vec<Block>,
    },
    Table {
        head: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
        line: usize,
    },
    Fence(Fence),
}

/// The text of `inlines` with the marks taken off.
pub fn plain(inlines: &[Inline]) -> String {
    let mut s = String::new();
    for i in inlines {
        match i {
            Inline::Text(t) | Inline::Code(t) => s.push_str(t),
            Inline::Strong(x) | Inline::Em(x) | Inline::Link { text: x, .. } => s.push_str(&plain(x)),
        }
    }
    s
}

/// A heading's anchor on its own: lower case, only letters, digits, spaces and hyphens, spaces made hyphens.
pub fn slug(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
        .collect::<String>()
        .trim()
        .replace(' ', "-")
}

/// The anchors of one page's headings, in document order: [`slug`], and on a repeat GitHub's `-1`, `-2` suffix (the
/// first `Try it` is `try-it`, the next `try-it-1`), so no two headings of a page share an anchor.
#[derive(Default)]
pub struct Anchors {
    seen: std::collections::HashSet<String>,
    repeats: std::collections::HashMap<String, usize>,
}

impl Anchors {
    /// The anchor of the next heading, whose text is `text`.
    pub fn next(&mut self, text: &str) -> String {
        let base = slug(text);
        let mut anchor = base.clone();
        while self.seen.contains(&anchor) {
            let n = self.repeats.entry(base.clone()).or_insert(0);
            *n += 1;
            anchor = format!("{base}-{n}");
        }
        self.seen.insert(anchor.clone());
        anchor
    }
}

/// Reads `text` into blocks.
pub fn parse(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.lines().collect();
    blocks(&lines, 1, 0)
}

/// How deep block quotes nest before a `>` is plain text: every walker of the tree recurses, and a page is untrusted.
const MAX_QUOTE_DEPTH: usize = 16;

fn blocks(lines: &[&str], first: usize, depth: usize) -> Vec<Block> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        let at = first + i;
        if trimmed.is_empty() {
            i += 1;
        } else if trimmed.starts_with("```") {
            let (fence, next) = fenced(lines, i, at);
            out.push(Block::Fence(fence));
            i = next;
        } else if let Some((level, rest)) = heading(trimmed) {
            out.push(Block::Heading {
                level,
                inlines: inline(rest, at),
                line: at,
            });
            i += 1;
        } else if trimmed.starts_with('>') && depth < MAX_QUOTE_DEPTH {
            let mut inner = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('>') {
                let l = lines[i].trim().trim_start_matches('>');
                inner.push(l.strip_prefix(' ').unwrap_or(l));
                i += 1;
            }
            out.push(Block::Quote {
                blocks: blocks(&inner, at, depth + 1),
            });
        } else if is_table_start(lines, i) {
            let (table, next) = table(lines, i, at);
            out.push(table);
            i = next;
        } else if item(trimmed).is_some() {
            let (list, next) = list(lines, i, at);
            out.push(list);
            i = next;
        } else {
            let from = i;
            let mut text = String::new();
            while i < lines.len() && (i == from || !starts_block(lines, i)) {
                if i > from {
                    text.push('\n');
                }
                text.push_str(lines[i].trim());
                i += 1;
            }
            out.push(Block::Paragraph {
                inlines: inline(&text, at),
                line: at,
            });
        }
    }
    out
}

fn starts_block(lines: &[&str], i: usize) -> bool {
    let l = lines[i].trim();
    l.is_empty()
        || l.starts_with("```")
        || l.starts_with('>')
        || heading(l).is_some()
        || is_table_start(lines, i)
        || item(l).is_some()
}

fn heading(line: &str) -> Option<(u8, &str)> {
    let hashes = line.chars().take_while(|&c| c == '#').count();
    let rest = line[hashes..].strip_prefix(' ')?;
    (1..=6).contains(&hashes).then_some((hashes as u8, rest.trim()))
}

fn fenced(lines: &[&str], from: usize, at: usize) -> (Fence, usize) {
    let info = lines[from].trim().trim_start_matches('`').trim();
    let mut words = info.split_whitespace();
    let lang = words.next().unwrap_or("").to_owned();
    let attr = |key: &str| {
        info.split_whitespace()
            .find_map(|w| w.strip_prefix(key))
            .map(str::to_owned)
    };
    // a fence closes on a line of nothing but backticks, at least as many as opened it, so a longer fence can quote one
    let opened = lines[from].trim().chars().take_while(|&c| c == '`').count();
    let closes = |l: &str| {
        let l = l.trim();
        l.len() >= opened && l.chars().all(|c| c == '`')
    };
    let mut i = from + 1;
    let mut body = String::new();
    while i < lines.len() && !closes(lines[i]) {
        body.push_str(lines[i]);
        body.push('\n');
        i += 1;
    }
    let fence = Fence {
        lang,
        id: attr("id="),
        file: attr("file="),
        name: attr("name="),
        body,
        line: at,
    };
    (fence, (i + 1).min(lines.len()))
}

/// A list item's kind (`true` for numbered) and its text.
fn item(line: &str) -> Option<(bool, &str)> {
    for mark in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(mark) {
            return Some((false, rest.trim()));
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && digits <= 9 {
        let rest = line[digits..]
            .strip_prefix(". ")
            .or_else(|| line[digits..].strip_prefix(") "))?;
        return Some((true, rest.trim()));
    }
    None
}

fn list(lines: &[&str], from: usize, at: usize) -> (Block, usize) {
    let numbered = item(lines[from].trim()).is_some_and(|(n, _)| n);
    let mut items = Vec::new();
    let mut i = from;
    while i < lines.len() {
        let Some((n, first)) = item(lines[i].trim()) else { break };
        if n != numbered {
            break;
        }
        let item_line = at + (i - from);
        i += 1;
        // an indented line under an item carries on its text
        let mut text = first.to_owned();
        while i < lines.len()
            && lines[i].starts_with("  ")
            && !lines[i].trim().is_empty()
            && item(lines[i].trim()).is_none()
        {
            text.push('\n');
            text.push_str(lines[i].trim());
            i += 1;
        }
        items.push(inline(&text, item_line));
    }
    (
        Block::List {
            numbered,
            items,
            line: at,
        },
        i,
    )
}

fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line.strip_suffix('|').unwrap_or(line);
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut code = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '`' => {
                code = !code;
                cur.push(c);
            }
            '\\' if chars.peek() == Some(&'|') => {
                cur.push('|');
                chars.next();
            }
            '|' if !code => out.push(std::mem::take(&mut cur).trim().to_owned()),
            c => cur.push(c),
        }
    }
    out.push(cur.trim().to_owned());
    out
}

fn is_separator(line: &str) -> bool {
    let cs = cells(line);
    !cs.is_empty()
        && line.contains('-')
        && cs.iter().all(|c| {
            let c = c.trim_matches(':');
            !c.is_empty() && c.chars().all(|ch| ch == '-')
        })
}

fn is_table_start(lines: &[&str], i: usize) -> bool {
    lines[i].trim().starts_with('|')
        && lines
            .get(i + 1)
            .is_some_and(|l| l.trim().starts_with('|') && is_separator(l))
}

fn table(lines: &[&str], from: usize, at: usize) -> (Block, usize) {
    let head = cells(lines[from]).iter().map(|c| inline(c, at)).collect();
    let mut rows = Vec::new();
    let mut i = from + 2;
    while i < lines.len() && lines[i].trim().starts_with('|') {
        rows.push(cells(lines[i]).iter().map(|c| inline(c, at + (i - from))).collect());
        i += 1;
    }
    (Block::Table { head, rows, line: at }, i)
}

/// Inline marks in `s`, whose first character is on `line`; a newline in `s` is a space.
fn inline(s: &str, line: usize) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut at = line;
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let marked = match c {
            '`' => rest[1..]
                .find('`')
                .filter(|&n| n > 0)
                .map(|n| (Inline::Code(rest[1..1 + n].to_owned()), n + 2)),
            '*' if rest.starts_with("**") => rest[2..]
                .find("**")
                .filter(|&n| n > 0)
                .map(|n| (Inline::Strong(inline(&rest[2..2 + n], at)), n + 4)),
            '*' => rest[1..]
                .find('*')
                .filter(|&n| n > 0 && !rest[1..].starts_with(char::is_whitespace))
                .map(|n| (Inline::Em(inline(&rest[1..1 + n], at)), n + 2)),
            '[' => link(rest, at),
            _ => None,
        };
        let Some((span, used)) = marked else {
            if c == '\n' {
                at += 1;
                plain.push(' ');
            } else {
                plain.push(c);
            }
            rest = &rest[c.len_utf8()..];
            continue;
        };
        if !plain.is_empty() {
            out.push(Inline::Text(std::mem::take(&mut plain)));
        }
        at += rest[..used].matches('\n').count();
        out.push(span);
        rest = &rest[used..];
    }
    if !plain.is_empty() {
        out.push(Inline::Text(plain));
    }
    out
}

/// `[text](target)` at the start of `rest`: the link and the bytes it takes. The target runs to its balanced `)`, so a
/// path such as `f(1)` survives; a link with no closing partner is not one.
fn link(rest: &str, line: usize) -> Option<(Inline, usize)> {
    // stop at the first bracket of either kind: a run of `[` must not each scan to a far `]`
    let close = 1 + rest[1..].find(['[', ']'])?;
    if !rest[close..].starts_with(']') {
        return None;
    }
    let text = &rest[1..close];
    if !rest[close + 1..].starts_with('(') {
        return None;
    }
    let start = close + 2;
    let mut depth = 1;
    let mut end = None;
    for (i, c) in rest[start..].char_indices() {
        match c {
            '\n' => return None,
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(start + i);
                    break;
                }
            }
            _ => {}
        }
    }
    let end = end?;
    Some((
        Inline::Link {
            text: inline(text, line),
            target: rest[start..end].to_owned(),
            line,
        },
        end + 1,
    ))
}
