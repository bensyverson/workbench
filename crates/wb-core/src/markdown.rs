//! A small markdown reader for the Ask transcript: paragraphs, headings, bulleted and numbered lists, tables, fenced blocks, and
//! inline code, bold and italic, made into a tree of elements. Safe by construction: the only elements are the ones named here,
//! the only attribute is the wrapper's own `class`, and every piece of model text enters as a text node, so markup in a reply
//! (a `<script>`, an `<img onerror>`, a link) is shown as the characters it is. No dependency, no links, no raw HTML.
//! A mark with no closing partner stays as typed, so a reply that is still arriving does not flicker into markup.

use crate::chrome::tree::Tree;
use wb_ui::dom::DomNode;

/// The wrapper's class.
pub const CLASS: &str = "wb-md";

/// `text` as a `div.wb-md` of block elements.
pub fn render(text: &str) -> DomNode {
    let mut t = Tree::new("div", &[("class", CLASS)]);
    fill(&mut t, 0, text);
    t.finish()
}

/// Adds `text`'s elements to `t` under a new `div.wb-md` in `parent`; its id.
pub fn render_into(t: &mut Tree, parent: usize, text: &str) -> usize {
    let root = t.el(parent, "div", &[("class", CLASS)]);
    fill(t, root, text);
    root
}

fn fill(t: &mut Tree, root: usize, text: &str) {
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        if trimmed.is_empty() {
            i += 1;
        } else if trimmed.starts_with("```") {
            i = fenced(t, root, &lines, i);
        } else if let Some(rest) = heading(trimmed) {
            let h = t.el(root, "h4", &[]);
            inline(t, h, rest);
            i += 1;
        } else if is_table_start(&lines, i) {
            i = table(t, root, &lines, i);
        } else if item(trimmed).is_some() {
            i = list(t, root, &lines, i);
        } else {
            i = paragraph(t, root, &lines, i);
        }
    }
}

/// Whether a line begins a block of its own, ending a paragraph above it.
fn starts_block(lines: &[&str], i: usize) -> bool {
    let l = lines[i].trim();
    l.is_empty() || l.starts_with("```") || heading(l).is_some() || is_table_start(lines, i) || item(l).is_some()
}

fn paragraph(t: &mut Tree, root: usize, lines: &[&str], from: usize) -> usize {
    let mut i = from;
    let mut words: Vec<&str> = Vec::new();
    while i < lines.len() && (i == from || !starts_block(lines, i)) {
        words.push(lines[i].trim());
        i += 1;
    }
    let p = t.el(root, "p", &[]);
    inline(t, p, &words.join(" "));
    i
}

/// The text of a `#` heading line; every level is one small heading in a transcript.
fn heading(line: &str) -> Option<&str> {
    let hashes = line.chars().take_while(|&c| c == '#').count();
    let rest = line[hashes..].strip_prefix(' ')?;
    (1..=6).contains(&hashes).then_some(rest.trim())
}

fn fenced(t: &mut Tree, root: usize, lines: &[&str], from: usize) -> usize {
    let mut i = from + 1;
    let mut body: Vec<&str> = Vec::new();
    while i < lines.len() && !lines[i].trim().starts_with("```") {
        body.push(lines[i]);
        i += 1;
    }
    let pre = t.el(root, "pre", &[]);
    t.el_text(pre, "code", &[], &body.join("\n"));
    // past the closing fence, when there is one
    (i + 1).min(lines.len())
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

fn list(t: &mut Tree, root: usize, lines: &[&str], from: usize) -> usize {
    let numbered = item(lines[from].trim()).is_some_and(|(n, _)| n);
    let ul = t.el(root, if numbered { "ol" } else { "ul" }, &[]);
    let mut i = from;
    while i < lines.len() {
        let Some((n, first)) = item(lines[i].trim()) else { break };
        if n != numbered {
            break;
        }
        i += 1;
        // an indented line under an item carries on its text
        let mut text = first.to_owned();
        while i < lines.len()
            && lines[i].starts_with("  ")
            && !lines[i].trim().is_empty()
            && item(lines[i].trim()).is_none()
        {
            text.push(' ');
            text.push_str(lines[i].trim());
            i += 1;
        }
        let li = t.el(ul, "li", &[]);
        inline(t, li, &text);
    }
    i
}

/// A table row's cells: split on `|` outside backticks, the outer bars dropped.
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

fn table(t: &mut Tree, root: usize, lines: &[&str], from: usize) -> usize {
    let table = t.el(root, "table", &[]);
    let head = t.el(table, "thead", &[]);
    let row = t.el(head, "tr", &[]);
    for c in cells(lines[from]) {
        let th = t.el(row, "th", &[]);
        inline(t, th, &c);
    }
    let body = t.el(table, "tbody", &[]);
    let mut i = from + 2;
    while i < lines.len() && lines[i].trim().starts_with('|') {
        let row = t.el(body, "tr", &[]);
        for c in cells(lines[i]) {
            let td = t.el(row, "td", &[]);
            inline(t, td, &c);
        }
        i += 1;
    }
    i
}

/// Inline marks in `s`: `` `code` ``, `**bold**` and `*italic*`; a mark with no partner is text.
fn inline(t: &mut Tree, parent: usize, s: &str) {
    let mut plain = String::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let marked = match c {
            '`' => rest[1..].find('`').filter(|&n| n > 0).map(|n| ("code", 1, n, 1)),
            '*' if rest.starts_with("**") => rest[2..].find("**").filter(|&n| n > 0).map(|n| ("strong", 2, n, 2)),
            '*' => rest[1..]
                .find('*')
                .filter(|&n| n > 0 && !rest[1..].starts_with(' '))
                .map(|n| ("em", 1, n, 1)),
            _ => None,
        };
        let Some((tag, open, len, close)) = marked else {
            plain.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        };
        if !plain.is_empty() {
            t.text(parent, &std::mem::take(&mut plain));
        }
        let inner = &rest[open..open + len];
        let el = t.el(parent, tag, &[]);
        if tag == "code" {
            t.text(el, inner);
        } else {
            inline(t, el, inner);
        }
        rest = &rest[open + len + close..];
    }
    if !plain.is_empty() {
        t.text(parent, &plain);
    }
}
