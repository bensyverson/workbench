//! Whether a build differs from the one before only in a param's starting value, read from the two texts' tokens.
//!
//! A slider or a Grip previews by rewriting the first argument of a `param(<value>, in: ...)` call and building again. The
//! program that comes out has the same functions and the same shaders; only values differ, and the page's captured values
//! and uniforms already carry those. [`Seen::only_param_values`] says so when every token matches but those literals, so
//! the shader work (lowering the file, making the GLSL) is not done again for each step of a drag.
//!
//! A literal that another top-level constant is computed from is not a value alone: a constant's value is baked into the
//! shader text, so such an edit is a new build.

use bench_check::{Checked, CheckedFile};
use bench_syntax::ast::Decl;
use bench_syntax::lexer::{SourceToken, TokenKind};

/// The text and tokens of every file of one build.
#[derive(Default)]
pub struct Seen {
    files: Vec<Lexed>,
}

struct Lexed {
    path: String,
    text: String,
    tokens: Vec<SourceToken>,
}

/// One token as compared: a param's value is its place in the text only.
#[derive(PartialEq)]
enum Item<'t> {
    Tok(TokenKind, &'t str),
    /// The literal of a `param(<literal>` (its sign with it) and which kind of literal it is.
    Value(TokenKind),
}

struct Entry<'t> {
    item: Item<'t>,
    /// The token's start in its text.
    at: usize,
    /// What the token says, to tell a value that moved from one that stayed.
    word: &'t str,
}

impl Seen {
    pub fn of(ck: &Checked) -> Seen {
        Seen {
            files: ck
                .files
                .iter()
                .map(|f| Lexed {
                    path: f.path.clone(),
                    text: f.text.clone(),
                    tokens: f.parsed.tokens.clone(),
                })
                .collect(),
        }
    }

    /// True when `ck` is this build with the first literal of some `param(...)` calls changed and nothing else, and no
    /// other top-level constant reads a constant one of them is in.
    pub fn only_param_values(&self, ck: &Checked) -> bool {
        if self.files.len() != ck.files.len() {
            return false;
        }
        self.files.iter().zip(&ck.files).all(|(old, new)| {
            if old.path != new.path {
                return false;
            }
            if old.text == new.text {
                return true;
            }
            let (a, b) = (entries(&old.text, &old.tokens), entries(&new.text, &new.parsed.tokens));
            a.len() == b.len()
                && a.iter().zip(&b).all(|(x, y)| x.item == y.item)
                && a.iter()
                    .zip(&b)
                    .filter(|(x, y)| matches!(y.item, Item::Value(_)) && x.word != y.word)
                    .all(|(_, y)| stands_alone(new, y.at))
        })
    }
}

/// The comparable items of a file.
fn entries<'t>(text: &'t str, tokens: &[SourceToken]) -> Vec<Entry<'t>> {
    let word = |t: &SourceToken| &text[t.start..t.end];
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let t = &tokens[i];
        out.push(Entry {
            item: Item::Tok(t.kind, word(t)),
            at: t.start,
            word: word(t),
        });
        i += 1;
        let opens_param =
            word(t) == "(" && i >= 2 && tokens[i - 2].kind == TokenKind::Ident && word(&tokens[i - 2]) == "param";
        if !opens_param {
            continue;
        }
        let sign = tokens
            .get(i)
            .is_some_and(|m| m.kind == TokenKind::Punct && word(m) == "-");
        let Some(v) = tokens
            .get(i + usize::from(sign))
            .filter(|v| matches!(v.kind, TokenKind::Int | TokenKind::Float))
        else {
            continue;
        };
        out.push(Entry {
            item: Item::Value(v.kind),
            at: tokens[i].start,
            word: &text[tokens[i].start..v.end],
        });
        i += 1 + usize::from(sign);
    }
    out
}

/// The top-level constant the text offset `at` is in names no other top-level constant's value.
fn stands_alone(file: &CheckedFile, at: usize) -> bool {
    let consts: Vec<(&str, usize, usize)> = file
        .parsed
        .file
        .decls
        .iter()
        .filter_map(|d| match d {
            Decl::Const { head, value, .. } => {
                let s = file.parsed.ast[*value].span;
                Some((head.name.as_str(), s.start, s.end))
            }
            _ => None,
        })
        .collect();
    let Some(owner) = consts.iter().find(|c| c.1 <= at && at < c.2) else {
        return false;
    };
    !file.parsed.tokens.iter().any(|t| {
        t.kind == TokenKind::Ident
            && file.text.get(t.start..t.end) == Some(owner.0)
            && consts.iter().any(|o| o.0 != owner.0 && o.1 <= t.start && t.start < o.2)
    })
}
