// The parser's state and helpers, ported from parser-core.js. A syntax error is
// recorded as a diagnostic, then `Err(Bail)` unwinds to the nearest recovery
// point (a statement or a declaration).

use crate::lexer::{Kind, Token};
use crate::tree::{Diag, LineTable, Node, V};

pub const UNEXPECTED: &str = "E001";
pub const EDITION: &str = "E005";
pub const STAGE2: &str = "E006";
pub const REFUSED_WORD: &str = "E007";
pub const LEADING_OPERATOR: &str = "E008";
pub const NON_ASSOCIATIVE: &str = "E009";
pub const COALESCE_ARITHMETIC: &str = "E010";
pub const NEGATED_POWER: &str = "E011";
pub const SEMICOLON: &str = "E013";
pub const BARE_RANGE: &str = "E014";
pub const BAD_PATTERN: &str = "E015";
pub const USE_FIRST: &str = "E016";
pub const ELSE_NEWLINE: &str = "E018";
pub const RANGE_OUTSIDE_FOR: &str = "E019";
pub const TOP_LEVEL_VAR: &str = "E020";
pub const TOO_DEEP: &str = "E021";

const MAX_DEPTH: u32 = 150;

pub struct Bail;
pub type R<T> = Result<T, Bail>;
pub type Props = Vec<(&'static str, V)>;
pub type Edits = Option<Vec<(usize, usize, String)>>;

pub fn describe(t: &Token) -> String {
    match t.kind {
        Kind::Eof => "the end of the file".into(),
        Kind::Str => "a string".into(),
        _ => format!("`{}`", t.text),
    }
}

#[derive(Clone, Copy)]
pub struct Saved {
    sig: bool,
    arm: bool,
    depth: u32,
}

pub struct Parser<'a> {
    pub src: &'a [u16],
    pub tokens: Vec<Token>,
    pub lines: &'a LineTable,
    pub diags: Vec<Diag>,
    pub i: usize,
    /// Whether a newline before a token ends the statement here.
    pub sig: bool,
    /// Whether a line starting `.case =>` is a new match arm here.
    pub arm: bool,
    pub depth: u32,
    pub last_end: usize,
}

impl<'a> Parser<'a> {
    pub fn new(src: &'a [u16], tokens: Vec<Token>, lines: &'a LineTable, diags: Vec<Diag>) -> Self {
        let last_end = tokens.first().map_or(0, |t| t.start);
        Parser { src, tokens, lines, diags, i: 0, sig: true, arm: false, depth: 0, last_end }
    }

    pub fn tok(&self) -> &Token {
        &self.tokens[self.i]
    }

    pub fn peek(&self, k: usize) -> &Token {
        &self.tokens[(self.i + k).min(self.tokens.len() - 1)]
    }

    pub fn next(&mut self) -> Token {
        let t = self.tokens[self.i].clone();
        if t.kind != Kind::Eof {
            self.i += 1;
        }
        self.last_end = t.end;
        t
    }

    pub fn is_p(&self, text: &str) -> bool {
        self.is_p_at(text, 0)
    }
    pub fn is_p_at(&self, text: &str, k: usize) -> bool {
        let t = self.peek(k);
        t.kind == Kind::Punct && &*t.text == text
    }
    pub fn is_kw(&self, text: &str) -> bool {
        let t = self.tok();
        t.kind == Kind::Kw && &*t.text == text
    }

    /// True when this token starts a new statement because of a newline before it.
    pub fn brk(&self, t: &Token) -> bool {
        t.nl && self.sig
    }
    pub fn brk_here(&self) -> bool {
        self.brk(self.tok())
    }

    pub fn error(&mut self, code: &'static str, message: String, tip: &str, start: usize, end: usize, edits: Edits) {
        self.diags.push(Diag { code, message, tip: tip.to_string(), start, end: end.max(start), edits });
    }

    pub fn fail<T>(&mut self, code: &'static str, message: String, tip: &str, start: usize, end: usize) -> R<T> {
        self.error(code, message, tip, start, end, None);
        Err(Bail)
    }

    pub fn unexpected<T>(&mut self, expectation: &str, tip: Option<&str>) -> R<T> {
        let t = self.tok().clone();
        let tip = tip.map_or_else(|| format!("Write {} here.", expectation), |s| s.to_string());
        self.fail(UNEXPECTED, format!("Unexpected {}; expected {}.", describe(&t), expectation), &tip, t.start, t.end)
    }

    pub fn expect_p(&mut self, text: &str) -> R<Token> {
        if self.is_p(text) {
            return Ok(self.next());
        }
        self.unexpected(&format!("`{}`", text), None)
    }

    pub fn expect_kw(&mut self, text: &str) -> R<Token> {
        if self.is_kw(text) {
            return Ok(self.next());
        }
        self.unexpected(&format!("`{}`", text), None)
    }

    pub fn expect_ident(&mut self, what: &str) -> R<Token> {
        if self.tok().kind == Kind::Ident {
            return Ok(self.next());
        }
        self.unexpected(what, None)
    }

    /// A name that may be a keyword, as after a `.` or as a field.
    pub fn expect_name(&mut self, what: &str) -> R<Token> {
        if matches!(self.tok().kind, Kind::Ident | Kind::Kw) {
            return Ok(self.next());
        }
        self.unexpected(what, None)
    }

    /// Builds a node from `start` to the last consumed token.
    pub fn mk(&self, ty: &'static str, start: usize, props: Props) -> Node {
        Node { ty, start, end: self.last_end, props }
    }

    pub fn node(&self, ty: &'static str, start: usize, end: usize, props: Props) -> Node {
        Node { ty, start, end, props }
    }

    pub fn within<T>(&mut self, sig: bool, arm: bool, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let (s, a) = (self.sig, self.arm);
        self.sig = sig;
        self.arm = arm;
        let r = f(self);
        self.sig = s;
        self.arm = a;
        r
    }

    pub fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        if self.depth >= MAX_DEPTH {
            let t = self.tok().clone();
            return self.fail(TOO_DEEP, "This is nested too deeply to parse.".into(), "Flatten it with intermediate lets.", t.start, t.end);
        }
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }

    pub fn save(&self) -> Saved {
        Saved { sig: self.sig, arm: self.arm, depth: self.depth }
    }

    pub fn restore(&mut self, s: Saved) {
        self.sig = s.sig;
        self.arm = s.arm;
        self.depth = s.depth;
    }

    /// Error recovery: skips to the next line that starts at the brace depth of
    /// the construct that began at token `from`, or to a `}` that closes an enclosing one.
    pub fn skip_line(&mut self, from: usize) {
        let mut depth: i32 = 0;
        for k in from..self.i {
            let t = &self.tokens[k];
            if t.kind == Kind::Punct && &*t.text == "{" {
                depth += 1;
            } else if t.kind == Kind::Punct && &*t.text == "}" {
                depth = (depth - 1).max(0);
            }
        }
        let mut first = true;
        while self.tok().kind != Kind::Eof {
            let t = self.tok().clone();
            if !first && depth == 0 && (t.nl || (t.kind == Kind::Punct && &*t.text == "}")) {
                return;
            }
            first = false;
            if t.kind == Kind::Punct && &*t.text == "{" {
                depth += 1;
            } else if t.kind == Kind::Punct && &*t.text == "}" {
                if depth == 0 {
                    return;
                }
                depth -= 1;
            }
            self.next();
        }
    }
}
