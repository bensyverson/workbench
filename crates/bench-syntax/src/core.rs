//! The parser's state and helpers. A syntax error is recorded as a diagnostic, then `Err(Bail)`
//! unwinds to the nearest recovery point (a statement or a declaration).

use crate::ast::*;
use crate::codes::{TOO_DEEP, UNEXPECTED, diagnostic};
use crate::lexer::{Kind, Token};
use wb_base::{Diagnostic, Edit, Span};

/// How deep types, expressions and statements may nest before E021.
const MAX_DEPTH: u32 = 150;

/// A syntax error was recorded; unwind to the recovery point.
pub struct Bail;
pub type R<T> = Result<T, Bail>;

pub fn describe(t: &Token) -> String {
    match t.kind {
        Kind::Eof => "the end of the file".into(),
        Kind::Str => "a string".into(),
        _ => format!("`{}`", t.text),
    }
}

/// The layout state `within` and error recovery put back.
#[derive(Clone, Copy)]
pub struct Saved {
    sig: bool,
    arm: bool,
    depth: u32,
}

pub struct Parser<'a> {
    pub src: &'a str,
    pub tokens: Vec<Token<'a>>,
    pub diags: Vec<Diagnostic>,
    pub ast: Ast,
    pub i: usize,
    /// Whether a newline before a token ends the statement here.
    pub sig: bool,
    /// Whether a line starting `.case =>` is a new match arm here.
    pub arm: bool,
    pub depth: u32,
    pub last_end: usize,
}

impl<'a> Parser<'a> {
    pub fn new(src: &'a str, tokens: Vec<Token<'a>>) -> Self {
        let last_end = tokens.first().map_or(0, |t| t.start);
        Parser {
            src,
            tokens,
            diags: Vec::new(),
            ast: Ast::default(),
            i: 0,
            sig: true,
            arm: false,
            depth: 0,
            last_end,
        }
    }

    pub fn tok(&self) -> &Token<'a> {
        &self.tokens[self.i]
    }

    pub fn peek(&self, k: usize) -> &Token<'a> {
        &self.tokens[(self.i + k).min(self.tokens.len() - 1)]
    }

    pub fn next(&mut self) -> Token<'a> {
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
        t.kind == Kind::Punct && t.text == text
    }

    pub fn is_kw(&self, text: &str) -> bool {
        let t = self.tok();
        t.kind == Kind::Kw && t.text == text
    }

    /// True when this token starts a new statement because of a newline before it.
    pub fn brk(&self, t: &Token) -> bool {
        t.nl && self.sig
    }

    pub fn brk_here(&self) -> bool {
        self.brk(self.tok())
    }

    pub fn error(
        &mut self,
        code: &'static str,
        message: String,
        tip: &str,
        start: usize,
        end: usize,
        edits: Vec<Edit>,
    ) {
        self.diags.push(diagnostic(code, message, tip, start, end, edits));
    }

    pub fn fail<T>(&mut self, code: &'static str, message: String, tip: &str, start: usize, end: usize) -> R<T> {
        self.error(code, message, tip, start, end, Vec::new());
        Err(Bail)
    }

    pub fn unexpected<T>(&mut self, expectation: &str, tip: Option<&str>) -> R<T> {
        let t = self.tok().clone();
        let tip = tip.map_or_else(|| format!("Write {expectation} here."), str::to_string);
        self.fail(
            UNEXPECTED,
            format!("Unexpected {}; expected {expectation}.", describe(&t)),
            &tip,
            t.start,
            t.end,
        )
    }

    pub fn expect_p(&mut self, text: &str) -> R<Token<'a>> {
        if self.is_p(text) {
            return Ok(self.next());
        }
        self.unexpected(&format!("`{text}`"), None)
    }

    pub fn expect_kw(&mut self, text: &str) -> R<Token<'a>> {
        if self.is_kw(text) {
            return Ok(self.next());
        }
        self.unexpected(&format!("`{text}`"), None)
    }

    pub fn expect_ident(&mut self, what: &str) -> R<Token<'a>> {
        if self.tok().kind == Kind::Ident {
            return Ok(self.next());
        }
        self.unexpected(what, None)
    }

    /// A name that may be a keyword, as after a `.` or as a field.
    pub fn expect_name(&mut self, what: &str) -> R<Token<'a>> {
        if matches!(self.tok().kind, Kind::Ident | Kind::Kw) {
            return Ok(self.next());
        }
        self.unexpected(what, None)
    }

    // ---- nodes: `start` to the last consumed token ----

    pub fn ty(&mut self, start: usize, kind: TypeKind) -> TypeId {
        self.ast.add_type(Type {
            span: Span::new(start, self.last_end),
            kind,
        })
    }

    pub fn expr(&mut self, start: usize, kind: ExprKind) -> ExprId {
        self.expr_to(start, self.last_end, kind)
    }

    pub fn expr_to(&mut self, start: usize, end: usize, kind: ExprKind) -> ExprId {
        self.ast.add_expr(Expr {
            span: Span::new(start, end),
            kind,
        })
    }

    pub fn stmt(&mut self, start: usize, kind: StmtKind) -> StmtId {
        self.ast.add_stmt(Stmt {
            span: Span::new(start, self.last_end),
            kind,
        })
    }

    pub fn pattern(&mut self, start: usize, kind: PatternKind) -> PatternId {
        self.ast.add_pattern(Pattern {
            span: Span::new(start, self.last_end),
            kind,
        })
    }

    pub fn span_from(&self, start: usize) -> Span {
        Span::new(start, self.last_end)
    }

    pub fn expr_start(&self, id: ExprId) -> usize {
        self.ast[id].span.start
    }

    pub fn is_arithmetic(&self, id: ExprId) -> bool {
        matches!(self.ast[id].kind, ExprKind::Binary { op, .. } if op.is_arithmetic())
    }

    // ---- layout state and recovery ----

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
            return self.fail(
                TOO_DEEP,
                "This is nested too deeply to parse.".into(),
                "Flatten it with intermediate lets.",
                t.start,
                t.end,
            );
        }
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }

    pub fn save(&self) -> Saved {
        Saved {
            sig: self.sig,
            arm: self.arm,
            depth: self.depth,
        }
    }

    pub fn restore(&mut self, s: Saved) {
        self.sig = s.sig;
        self.arm = s.arm;
        self.depth = s.depth;
    }

    /// Error recovery: skips to the next line that starts at the brace depth of the construct that
    /// began at token `from`, or to a `}` that closes an enclosing one.
    pub fn skip_line(&mut self, from: usize) {
        let mut depth = self.brace_depth(from);
        let mut first = true;
        while self.tok().kind != Kind::Eof {
            let t = self.tok().clone();
            if !first && depth == 0 && (t.nl || (t.kind == Kind::Punct && t.text == "}")) {
                return;
            }
            first = false;
            if t.kind == Kind::Punct && t.text == "{" {
                depth += 1;
            } else if t.kind == Kind::Punct && t.text == "}" {
                if depth == 0 {
                    return;
                }
                depth -= 1;
            }
            self.next();
        }
    }

    /// The `{` depth left open by the tokens from `from` up to the cursor, never below zero.
    pub fn brace_depth(&self, from: usize) -> i32 {
        let mut depth: i32 = 0;
        for t in &self.tokens[from..self.i] {
            if t.kind == Kind::Punct && t.text == "{" {
                depth += 1;
            } else if t.kind == Kind::Punct && t.text == "}" {
                depth = (depth - 1).max(0);
            }
        }
        depth
    }
}
