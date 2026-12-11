//! The formatter: one canonical layout for a Bench file, every comment kept. The layout, and what
//! it leaves alone, is under "Format" in this crate's README.
//!
//! It prints from the tree (never from the token stream), so the layout depends on the tree and
//! not on how the source was wrapped; the only things read from the source are the text of
//! literals and comments, and whether a blank line separated two neighbors. Comments are not in
//! the tree: a cursor walks them in source order and each printing slot (a statement, a list item,
//! a declaration) takes the ones before it, so they come out in the order they went in.

mod decls;
mod doc;
mod exprs;
mod stmts;
mod tys;

use crate::ast::*;
use crate::lexer::{SourceToken, TokenKind};
use crate::{Parsed, parse};
use doc::{Doc, concat, group, indent, text};
use wb_base::{Applicability, Diagnostic, Severity};

/// The line width a group tries to fit.
pub const WIDTH: usize = 120;

/// Formats one Bench file. A file that does not parse is refused with its diagnostics; nothing
/// is guessed about a broken tree.
pub fn format(src: &str) -> Result<String, Vec<Diagnostic>> {
    let parsed = parse(src);
    if !parsed.ok() {
        return Err(parsed.diagnostics);
    }
    let printed = doc::print(&Fmt::new(src, &parsed).file(&parsed), WIDTH);
    verified(&parsed, printed)
}

/// The internal diagnostic for a printout that does not parse to the input's tree: a bug in the
/// formatter, refused so that it cannot change what a program means. Not a parser code.
pub const TREE_CHANGED: &str = "I001";

/// `printed`, if it parses to the tree `parsed` has; else the `TREE_CHANGED` diagnostic.
fn verified(parsed: &Parsed, printed: String) -> Result<String, Vec<Diagnostic>> {
    let again = parse(&printed);
    if again.ok() && shape(&again) == shape(parsed) {
        return Ok(printed);
    }
    Err(vec![Diagnostic {
        code: TREE_CHANGED.to_string(),
        severity: Severity::Error,
        message: "The formatter's output does not parse to the tree of the input; this is a bug in the formatter."
            .to_string(),
        tip: "Leave the file as it is and report the source that did this.".to_string(),
        range: parsed.file.span,
        edits: Vec::new(),
        applicability: Applicability::Safe,
    }])
}

/// Whether `after` parses cleanly to the tree `before` does, spans aside: layout may differ,
/// meaning may not. A source that does not parse has no tree to match.
pub fn same_tree(before: &str, after: &str) -> bool {
    let (a, b) = (parse(before), parse(after));
    a.ok() && b.ok() && shape(&a) == shape(&b)
}

/// The tree's `Debug` text with every `Span { .. }` taken out: nodes sit in arenas in the order the
/// parser made them, so equal trees print alike.
fn shape(parsed: &Parsed) -> String {
    let text = format!("{:?}{:?}", parsed.file, parsed.ast);
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("Span { start: ") {
        out.push_str(&rest[..at]);
        rest = rest[at..].find(" }").map_or("", |end| &rest[at + end + 2..]);
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_printout_of_another_tree_is_refused_with_the_internal_code() {
        let src = "bench 1\nfn f() -> int { return 1 }\n";
        let parsed = parse(src);
        let d = verified(&parsed, "bench 1\nfn f() -> int { return 2 }\n".to_string()).unwrap_err();
        assert_eq!(d[0].code, TREE_CHANGED);
        let d = verified(&parsed, "bench 1\nfn f( {\n".to_string()).unwrap_err();
        assert_eq!(d[0].code, TREE_CHANGED);
        assert!(verified(&parsed, "bench 1\n\nfn f() -> int {\n  return 1\n}\n".to_string()).is_ok());
    }
}

/// One comment: its span and its text, trimmed of the line's trailing whitespace (the lexer
/// trims a doc's text alike, so the doc is the same tree).
struct Comment {
    start: usize,
    end: usize,
    text: String,
    /// A `///` written after a token on its line: the lexer reads it as a plain comment, but on a
    /// line of its own it would document whatever follows, so a blank line must follow it there.
    demoted: bool,
}

enum Kind {
    Comment,
    Header,
    Use,
    /// A declaration; `heavy` ones (functions) are set apart by a blank line.
    Decl {
        heavy: bool,
    },
    Stmt,
}

/// How a list lays out when it holds one item.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Plain,
    /// Hug a lone item that has brackets of its own: `f(g(` and the arguments of `g` on lines of their own.
    Hug,
}

/// One line-sequence entry: a comment, or an item with its trailing comment.
struct Entry {
    doc: Doc,
    start: usize,
    end: usize,
    kind: Kind,
    /// A `///` comment from inside the item was moved to a line of its own after it; at the top
    /// level a blank line must follow, or it would document the next declaration.
    moved_doc: bool,
    /// A comment entry that is a demoted `///`: a blank line follows it.
    demoted: bool,
}

/// The comments before a list item, each with whether a blank line must follow it.
type Lead = Vec<(Doc, bool)>;

pub(crate) struct Fmt<'a> {
    src: &'a str,
    ast: &'a Ast,
    comments: Vec<Comment>,
    next: usize,
    tokens: &'a [SourceToken],
    /// Set while an `if`, `while` or `for` header's condition is printed: a chain in the
    /// condition hangs one level deeper than the body, so its steps do not stand at the body's
    /// indent.
    deep: bool,
}

impl<'a> Fmt<'a> {
    fn new(src: &'a str, parsed: &'a Parsed) -> Fmt<'a> {
        let comments = parsed
            .tokens
            .iter()
            .filter(|t| matches!(t.kind, TokenKind::Comment | TokenKind::DocComment))
            .map(|t| {
                let text = src[t.start..t.end].trim_end().to_string();
                let line = src[..t.start].rsplit('\n').next().unwrap_or("");
                Comment {
                    start: t.start,
                    end: t.end,
                    demoted: text.starts_with("///") && !text.starts_with("////") && !line.trim().is_empty(),
                    text,
                }
            })
            .collect();
        Fmt {
            src,
            ast: &parsed.ast,
            comments,
            next: 0,
            tokens: &parsed.tokens,
            deep: false,
        }
    }

    // ---- the comment cursor ----

    /// The next comment, if it starts before `pos`.
    fn take_before(&mut self, pos: usize) -> Option<&Comment> {
        let i = self.next;
        if self.comments.get(i)?.start >= pos {
            return None;
        }
        self.next += 1;
        Some(&self.comments[i])
    }

    /// The next comment, if it is on the line `after` ends on.
    fn take_trailing(&mut self, after: usize) -> Option<&Comment> {
        let i = self.next;
        let c = self.comments.get(i)?;
        // Only a comma may stand between: a comment after a closing bracket is not the last item's.
        if c.start < after
            || !self.src[after..c.start]
                .chars()
                .all(|x| x == ',' || x == ' ' || x == '\t')
        {
            return None;
        }
        self.next += 1;
        Some(&self.comments[i])
    }

    /// Whether the next comment, before `limit`, is a `///` written on the line of the opening
    /// bracket `open` (the list's first item's lead).
    fn opens_line_comment(&self, open: &str, limit: usize) -> bool {
        let Some(c) = self.comments.get(self.next).filter(|c| c.start < limit) else {
            return false;
        };
        c.text.starts_with("///")
            && !c.text.starts_with("////")
            && self.src[..c.start].trim_end_matches([' ', '\t']).ends_with(open.trim())
    }

    /// Whether comment `i` is a `///` line.
    fn is_doc_text(&self, i: usize) -> bool {
        let t = &self.comments[i].text;
        t.starts_with("///") && !t.starts_with("////")
    }

    /// Whether a blank line lies between two offsets.
    fn blank_between(&self, a: usize, b: usize) -> bool {
        a < b && self.src[a..b].bytes().filter(|&c| c == b'\n').count() >= 2
    }

    // ---- sequences of lines ----

    /// Each item on its own line with the comments around it. A comment on the item's line after
    /// it trails it; one inside the item that no slot took follows it on lines of its own.
    /// `limit` is the offset where the sequence ends (comments before it belong to it).
    fn entries<T>(
        &mut self,
        items: &[T],
        bounds: impl Fn(&T) -> (usize, usize),
        mut build: impl FnMut(&mut Self, &T) -> (Doc, Kind),
        limit: usize,
    ) -> Vec<Entry> {
        let mut out = Vec::new();
        for it in items {
            let (start, end) = bounds(it);
            while let Some(c) = self.take_before(start) {
                out.push(comment_entry(c));
            }
            let (d, kind) = build(self, it);
            // After the header or a `use` a blank line is owed before whatever follows, comments
            // included, so a stray comment there is its own entry: left on the item it would
            // print without that blank the first time and with it the second.
            let apart = matches!(kind, Kind::Header | Kind::Use);
            let (mut tail, mut last) = (vec![d], end);
            let mut moved_doc = false;
            let mut after = Vec::new();
            while let Some(c) = self.take_before(end) {
                if apart {
                    last = last.max(c.end);
                    after.push(comment_entry(c));
                    continue;
                }
                moved_doc |= c.text.starts_with("///") && !c.text.starts_with("////");
                tail.push(Doc::HardLine);
                tail.push(text(c.text.clone()));
                last = last.max(c.end);
            }
            if let Some(c) = self.take_trailing(last) {
                // After a stray comment the line is the stray's: this one must not join it.
                if tail.len() > 1 {
                    tail.push(Doc::HardLine);
                    tail.push(text(c.text.clone()));
                } else if apart && !after.is_empty() {
                    after.push(comment_entry(c));
                } else {
                    tail.push(Doc::Suffix(format!(" {}", c.text)));
                }
                last = c.end;
            }
            out.push(Entry {
                doc: concat(tail),
                start,
                end: if apart { end } else { last },
                kind,
                moved_doc,
                demoted: false,
            });
            out.extend(after);
        }
        while let Some(c) = self.take_before(limit) {
            out.push(comment_entry(c));
        }
        out
    }

    /// The entries one per line, a blank line where the source had one.
    fn join(&self, entries: Vec<Entry>, top: bool) -> Doc {
        let forced: Vec<bool> = (0..entries.len())
            .map(|i| top && i > 0 && self.set_apart(&entries, i))
            .collect();
        let mut out = Vec::new();
        for (i, e) in entries.iter().enumerate() {
            if i > 0 {
                out.push(Doc::HardLine);
                if forced[i]
                    || (top && entries[i - 1].moved_doc)
                    || entries[i - 1].demoted
                    || self.blank_between(entries[i - 1].end, e.start)
                {
                    out.push(Doc::HardLine);
                }
            }
            out.push(e.doc.clone());
        }
        concat(out)
    }

    /// At the top level a blank line follows the header and the last `use`, and sets a function
    /// apart from whatever comes before and after it (with the comments that lead into it).
    fn set_apart(&self, entries: &[Entry], i: usize) -> bool {
        let prev = &entries[i - 1];
        match prev.kind {
            Kind::Header => return true,
            Kind::Use => {
                let more_uses = entries[i..].iter().any(|e| matches!(e.kind, Kind::Use));
                if !more_uses {
                    return true;
                }
            }
            Kind::Comment => return false,
            _ => {}
        }
        let prev_heavy = matches!(prev.kind, Kind::Decl { heavy: true });
        // The node this entry leads into, through the comments written directly above it.
        let mut j = i;
        while matches!(entries[j].kind, Kind::Comment)
            && j + 1 < entries.len()
            && !self.blank_between(entries[j].end, entries[j + 1].start)
        {
            j += 1;
        }
        let next_heavy = matches!(entries[j].kind, Kind::Decl { heavy: true });
        let next_is_node = !matches!(entries[j].kind, Kind::Comment);
        next_is_node && (prev_heavy || next_heavy)
    }

    // ---- bracketed lists ----

    /// `open item, item close`: one line when it fits, else one item per line with a trailing
    /// comma. A comment inside forces the broken form. `pad` puts a space inside the brackets
    /// when flat (braces). `limit` is where the closing bracket is.
    #[allow(clippy::too_many_arguments)]
    fn list<T>(
        &mut self,
        (open, close): (&str, &str),
        pad: bool,
        style: Style,
        always_comma: bool,
        items: &[T],
        bounds: impl Fn(&T) -> (usize, usize),
        mut build: impl FnMut(&mut Self, &T) -> Doc,
        limit: usize,
    ) -> Doc {
        let mut parts: Vec<(Lead, Doc, Option<String>)> = Vec::new();
        let mut after_open: Option<String> = None;
        for it in items {
            let (start, end) = bounds(it);
            // A `///` on the opening bracket's line is a plain comment (a doc has a line of its own):
            // on a line of its own it would become the first item's doc, so it stays on that line.
            if parts.is_empty() && self.opens_line_comment(open, start) {
                after_open = self.take_before(start).map(|c| format!(" {}", c.text));
            }
            let mut lead = Vec::new();
            while let Some(c) = self.take_before(start) {
                let (t, doc_like, c_end) = (text(c.text.clone()), c.demoted, c.end);
                // A blank line after a `///` keeps it from documenting the item (a demoted one
                // owes it; a written one keeps it).
                let after = self.comments.get(self.next).map_or(start, |n| n.start.min(start));
                lead.push((
                    t,
                    doc_like || (self.is_doc_text(self.next - 1) && self.blank_between(c_end, after)),
                ));
            }
            let d = build(self, it);
            let trail = self.take_trailing(end).map(|c| c.text.clone());
            parts.push((lead, d, trail));
        }
        let mut dangling = Vec::new();
        while let Some(c) = self.take_before(limit) {
            dangling.push(text(c.text.clone()));
        }
        let commented =
            !dangling.is_empty() || after_open.is_some() || parts.iter().any(|(l, _, t)| !l.is_empty() || t.is_some());
        if parts.is_empty() && !commented {
            return text(format!("{open}{close}"));
        }
        if style == Style::Hug && parts.len() == 1 && !commented {
            // A lone bracketed argument keeps the brackets on the line and lets itself break.
            return concat(vec![text(open), parts.pop().map_or(Doc::Nil, |p| p.1), text(close)]);
        }
        let edge = if pad { Doc::Line } else { Doc::SoftLine };
        let mut body = vec![edge.clone()];
        if let Some(s) = after_open {
            body.insert(0, Doc::Suffix(s));
        }
        let n = parts.len();
        for (i, (lead, d, trail)) in parts.into_iter().enumerate() {
            if i > 0 {
                body.push(Doc::Line);
            }
            for (c, demoted) in lead {
                body.push(c);
                body.push(Doc::HardLine);
                if demoted {
                    body.push(Doc::HardLine);
                }
            }
            body.push(d);
            if commented || always_comma || i + 1 < n {
                body.push(text(","));
            } else {
                body.push(Doc::IfBreak(Box::new(text(",")), Box::new(Doc::Nil)));
            }
            if let Some(t) = trail {
                body.push(Doc::Suffix(format!(" {t}")));
            }
        }
        for c in dangling {
            if body.len() > 1 {
                body.push(Doc::Line);
            }
            body.push(c);
        }
        let inner = concat(vec![text(open), indent(concat(body)), edge, text(close)]);
        if commented {
            Doc::Group(Box::new(inner), true)
        } else {
            group(inner)
        }
    }

    // ---- the file ----

    fn file(&mut self, parsed: &Parsed) -> Doc {
        enum Item<'x> {
            Header(usize, usize),
            Use(&'x Use),
            Decl(&'x Decl),
        }
        let file = &parsed.file;
        let mut items = Vec::new();
        let words: Vec<&SourceToken> = self
            .tokens
            .iter()
            .filter(|t| !matches!(t.kind, TokenKind::Comment | TokenKind::DocComment))
            .take(2)
            .collect();
        if let [a, b] = words.as_slice() {
            items.push(Item::Header(a.start, b.end));
        }
        items.extend(file.uses.iter().map(Item::Use));
        items.extend(file.decls.iter().map(Item::Decl));
        let entries = self.entries(
            &items,
            |it| match it {
                Item::Header(a, b) => (*a, *b),
                Item::Use(u) => (u.span.start, u.span.end),
                Item::Decl(d) => (d.head().span.start, d.head().span.end),
            },
            |f, it| match it {
                Item::Header(..) => (text("bench 1"), Kind::Header),
                Item::Use(u) => (f.use_decl(u), Kind::Use),
                Item::Decl(d) => (
                    f.decl(d),
                    Kind::Decl {
                        heavy: matches!(d, Decl::Fn(_)),
                    },
                ),
            },
            self.src.len(),
        );
        self.join(entries, true)
    }
}

fn comment_entry(c: &Comment) -> Entry {
    Entry {
        doc: text(c.text.clone()),
        start: c.start,
        end: c.end,
        kind: Kind::Comment,
        moved_doc: false,
        demoted: c.demoted,
    }
}
