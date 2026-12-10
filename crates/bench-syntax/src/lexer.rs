//! The Bench lexer. It works on the bytes of a UTF-8 source; every offset is a byte offset, and
//! all of Bench's own syntax is ASCII, so a non-ASCII character only ever appears inside a
//! string, a Char literal or a comment, or as an "unexpected character".
//!
//! The lexer records, per token, whether a newline came before it (`nl`); the parser decides
//! whether that newline ends a statement.

use crate::codes::{BAD_CHAR, BAD_FORMAT, BAD_NUMBER, BLOCK_COMMENT, UNTERMINATED, diagnostic};
use std::rc::Rc;
use wb_base::Diagnostic;

const KEYWORDS: [&str; 33] = [
    "bench", "use", "as", "pub", "fn", "let", "var", "type", "record", "enum", "union", "if", "else", "match", "for",
    "in", "while", "break", "continue", "return", "try", "fail", "fails", "inout", "is", "none", "true", "false",
    "core", "throw", "catch", "do", "guard",
];
/// Whether `word` is a reserved word (`[settle.keywords]`), the refused `throw catch do guard` included.
pub fn is_reserved(word: &str) -> bool {
    KEYWORDS.contains(&word)
}

const PUNCT3: [&str; 2] = ["..<", "..."];
const PUNCT2: [&str; 24] = [
    "..", "<<", ">>", "<=", ">=", "==", "!=", "&&", "||", "??", "?.", "->", "=>", "**", "+=", "-=", "*=", "/=", "%=",
    "+%", "-%", "*%", "+|", "-|",
];
const PUNCT1: &str = "+-*/%&|^~!<>=.,:;(){}[]?@";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Ident,
    Kw,
    Int,
    Float,
    Str,
    Char,
    Punct,
    Eof,
}

/// What a literal token is worth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Val {
    None,
    Num(f64),
    /// `None` when the literal was malformed.
    Char(Option<char>),
}

/// One piece of a string token: literal text, or an interpolation's expression span.
#[derive(Clone, Debug, PartialEq)]
pub struct StringPart {
    pub is_expr: bool,
    /// The text, with escapes resolved (text parts only).
    pub value: String,
    /// Text: the raw span. Expression: between the braces, format excluded.
    pub start: usize,
    pub end: usize,
    /// The `{` and `}` offsets (expression parts only).
    pub open: usize,
    pub close: usize,
    pub format: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Token<'a> {
    pub kind: Kind,
    pub text: &'a str,
    pub start: usize,
    pub end: usize,
    /// A newline came before this token.
    pub nl: bool,
    /// The `///` lines directly before this token, joined with newlines.
    pub doc: Option<Rc<str>>,
    pub value: Val,
    pub parts: Option<Rc<Vec<StringPart>>>,
}

pub struct Lexed<'a> {
    pub tokens: Vec<Token<'a>>,
    pub diagnostics: Vec<Diagnostic>,
    /// Every `//` comment, in source order (the parser never sees them).
    pub comments: Vec<Comment>,
}

/// A `//` comment: from the slashes to the end of the line (the newline excluded).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Comment {
    pub start: usize,
    pub end: usize,
    /// A `///` line on a line of its own that starts a doc comment (`////` is a plain comment).
    pub doc: bool,
}

/// What a [`SourceToken`] is, for a reader of the source (an editor's highlighter, a formatter).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Ident,
    Keyword,
    Int,
    Float,
    Str,
    Char,
    Punct,
    Comment,
    DocComment,
}

/// One token of a parsed file with its byte span: the parser's tokens and the comments it
/// skipped, in source order. No `Eof`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceToken {
    pub kind: TokenKind,
    pub start: usize,
    pub end: usize,
}

/// The tokens and comments of a lex as one source-ordered list.
pub fn source_tokens(lexed: &Lexed<'_>) -> Vec<SourceToken> {
    let mut out = Vec::with_capacity(lexed.tokens.len() + lexed.comments.len());
    let mut comments = lexed.comments.iter().peekable();
    let mut push_comments_before = |out: &mut Vec<SourceToken>, at: usize| {
        while let Some(c) = comments.next_if(|c| c.start < at) {
            out.push(SourceToken {
                kind: if c.doc {
                    TokenKind::DocComment
                } else {
                    TokenKind::Comment
                },
                start: c.start,
                end: c.end,
            });
        }
    };
    for t in &lexed.tokens {
        push_comments_before(&mut out, t.start);
        let kind = match t.kind {
            Kind::Ident => TokenKind::Ident,
            Kind::Kw => TokenKind::Keyword,
            Kind::Int => TokenKind::Int,
            Kind::Float => TokenKind::Float,
            Kind::Str => TokenKind::Str,
            Kind::Char => TokenKind::Char,
            Kind::Punct => TokenKind::Punct,
            Kind::Eof => continue,
        };
        out.push(SourceToken {
            kind,
            start: t.start,
            end: t.end,
        });
    }
    push_comments_before(&mut out, usize::MAX);
    out
}

const NONE: u32 = 0x11_0000;

/// How deep strings may nest inside interpolations before the scan gives up, as an unterminated
/// string: the scan recurses, and the parser's own depth cap comes too late to stop it.
const MAX_SCAN_DEPTH: u32 = 200;

fn is_digit(c: u32) -> bool {
    (48..=57).contains(&c)
}
fn is_ident_start(c: u32) -> bool {
    (97..=122).contains(&c) || (65..=90).contains(&c) || c == 95
}
fn is_ident_part(c: u32) -> bool {
    is_ident_start(c) || is_digit(c)
}
fn is_hex(c: u32) -> bool {
    is_digit(c) || (97..=102).contains(&c) || (65..=70).contains(&c)
}

fn is_keyword(s: &str) -> bool {
    KEYWORDS.contains(&s)
}

/// JavaScript's `Number(text)` for the token shapes the lexer produces: decimal, `0x`/`0b`/`0o`
/// digits (a malformed token with a suffix is NaN, as in JS).
pub fn js_number(text: &str) -> f64 {
    let radix = match text.as_bytes() {
        [b'0', b'x' | b'X', ..] => 16,
        [b'0', b'b' | b'B', ..] => 2,
        [b'0', b'o' | b'O', ..] => 8,
        _ => 0,
    };
    if radix == 0 {
        return text.parse::<f64>().unwrap_or(f64::NAN);
    }
    let digits = &text[2..];
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return f64::NAN;
    }
    match u128::from_str_radix(digits, radix) {
        Ok(v) => v as f64,
        Err(_) => digits
            .chars()
            .fold(0.0, |v, c| v * radix as f64 + c.to_digit(radix).unwrap_or(0) as f64),
    }
}

/// An integer literal's exact value from its text (`raw`, with its `-` when it was folded in): a
/// `f64` holds only 53 bits, so a 64-bit literal is read from the digits. A form that is no whole
/// number in digits (an exponent, a fraction) falls back to `value`.
pub fn int_value(raw: &str, value: f64) -> i128 {
    let (neg, digits) = match raw.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, raw),
    };
    let (radix, body) = match digits.as_bytes() {
        [b'0', b'x' | b'X', ..] => (16, &digits[2..]),
        [b'0', b'b' | b'B', ..] => (2, &digits[2..]),
        [b'0', b'o' | b'O', ..] => (8, &digits[2..]),
        _ => (10, digits),
    };
    match i128::from_str_radix(body, radix) {
        Ok(v) if neg => -v,
        Ok(v) => v,
        Err(_) => value as i128,
    }
}

/// `JSON.stringify` of one character, as the "unexpected character" message prints it.
fn json_char(c: char) -> String {
    match c {
        '"' => "\"\\\"\"".into(),
        '\\' => "\"\\\\\"".into(),
        '\n' => "\"\\n\"".into(),
        '\r' => "\"\\r\"".into(),
        '\t' => "\"\\t\"".into(),
        '\u{8}' => "\"\\b\"".into(),
        '\u{c}' => "\"\\f\"".into(),
        c if (c as u32) < 0x20 => format!("\"\\u{:04x}\"", c as u32),
        c => format!("\"{c}\""),
    }
}

/// `^(,(\.\d+)?|\.\d+)$`.
fn valid_format(f: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    match f.as_bytes().first() {
        Some(b',') => f.len() == 1 || (f.as_bytes()[1] == b'.' && digits(&f[2..])),
        Some(b'.') => digits(&f[1..]),
        // `[str.hex]`: `x`/`X`, or `0<w>x`/`0<w>X` with the pad's digits (the range is the checker's).
        Some(b'x') | Some(b'X') => f.len() == 1,
        Some(b'0') => f.len() > 2 && matches!(f.as_bytes()[f.len() - 1], b'x' | b'X') && digits(&f[1..f.len() - 1]),
        _ => false,
    }
}

struct Interp {
    expr_end: usize,
    format: Option<(usize, usize)>,
    close: usize,
}

struct Lexer<'a> {
    src: &'a str,
    bytes: &'a [u8],
    end: usize,
    tokens: Vec<Token<'a>>,
    diags: Vec<Diagnostic>,
    comments: Vec<Comment>,
    nl: bool,
    doc: Option<Vec<String>>,
}

/// Lexes `src[start..end]`; bytes past `end` are read for lookahead only, as an interpolation
/// inside a string needs.
pub fn lex(src: &str, start: usize, end: usize) -> Lexed<'_> {
    let mut lx = Lexer {
        src,
        bytes: src.as_bytes(),
        end,
        tokens: Vec::new(),
        diags: Vec::new(),
        comments: Vec::new(),
        nl: false,
        doc: None,
    };
    lx.run(start);
    Lexed {
        tokens: lx.tokens,
        diagnostics: lx.diags,
        comments: lx.comments,
    }
}

impl<'a> Lexer<'a> {
    fn at(&self, i: usize) -> u32 {
        self.bytes.get(i).map_or(NONE, |&c| c as u32)
    }

    /// The length in bytes of the character at `j`; 0 past the end.
    fn char_len(&self, j: usize) -> usize {
        match self.bytes.get(j) {
            None => 0,
            Some(&b) if b < 0x80 => 1,
            Some(&b) if b >= 0xf0 => 4,
            Some(&b) if b >= 0xe0 => 3,
            Some(&b) if b >= 0xc0 => 2,
            Some(_) => 1,
        }
    }

    /// The index after a backslash at `j` and the character it escapes. A newline is not
    /// swallowed, so a string never spans lines.
    fn after_escape(&self, j: usize) -> usize {
        if self.at(j + 1) == 10 {
            return j + 1;
        }
        (j + 1 + self.char_len(j + 1)).min(self.bytes.len())
    }

    fn slice(&self, a: usize, b: usize) -> &'a str {
        self.src.get(a..b.min(self.bytes.len())).unwrap_or("")
    }

    fn report(&mut self, code: &'static str, message: String, tip: &str, s: usize, e: usize) {
        let e = e.min(self.bytes.len());
        self.diags.push(diagnostic(code, message, tip, s.min(e), e, Vec::new()));
    }

    fn index_of_nl(&self, from: usize) -> Option<usize> {
        (from..self.bytes.len()).find(|&k| self.bytes[k] == b'\n')
    }

    fn skip_string(&self, mut j: usize, nest: u32) -> Option<usize> {
        j += 1;
        while j < self.end {
            let c = self.at(j);
            if c == 92 {
                j = self.after_escape(j);
                continue;
            }
            if c == 34 {
                return Some(j + 1);
            }
            if c == 10 {
                return None;
            }
            if c == 123 {
                let s = self.scan_interp(j + 1, nest + 1)?;
                j = s.close + 1;
                continue;
            }
            j += 1;
        }
        None
    }

    fn skip_char(&self, mut j: usize) -> Option<usize> {
        j += 1;
        if self.at(j) == 92 {
            j = self.after_escape(j);
        } else {
            j += self.char_len(j).max(1);
        }
        (self.at(j) == 39).then_some(j + 1)
    }

    fn scan_interp(&self, mut j: usize, nest: u32) -> Option<Interp> {
        if nest > MAX_SCAN_DEPTH {
            return None;
        }
        let mut depth: i32 = 0;
        let mut expr_end: Option<usize> = None;
        let mut format: Option<(usize, usize)> = None;
        while j < self.end {
            let c = self.at(j);
            if c == 10 {
                return None;
            }
            if c == 34 {
                j = self.skip_string(j, nest)?;
                continue;
            }
            if c == 39 {
                j = self.skip_char(j).unwrap_or(j + 1);
                continue;
            }
            if c == 40 || c == 91 || c == 123 {
                depth += 1;
            } else if c == 41 || c == 93 {
                depth -= 1;
            } else if c == 125 {
                if depth == 0 {
                    if let Some(f) = format.as_mut() {
                        f.1 = j;
                    } else {
                        expr_end = Some(j);
                    }
                    return Some(Interp {
                        expr_end: expr_end.unwrap_or_else(|| format.map_or(j, |f| f.0)),
                        format,
                        close: j,
                    });
                }
                depth -= 1;
            } else if c == 58 && depth == 0 && format.is_none() {
                expr_end = Some(j);
                format = Some((j + 1, j + 1));
            }
            j += 1;
        }
        None
    }

    /// The character an escape at the backslash `j` stands for.
    fn escape(&self, j: usize, in_char: bool) -> Option<char> {
        Some(match self.at(j + 1) {
            110 => '\n',
            114 => '\r',
            116 => '\t',
            92 => '\\',
            34 => '"',
            123 => '{',
            125 => '}',
            39 if in_char => '\'',
            _ => return None,
        })
    }

    /// The character after the backslash at `j`, for the "not an escape" message.
    fn escaped_text(&self, j: usize) -> &'a str {
        self.slice(j + 1, self.after_escape(j))
    }

    fn lex_string(&mut self, s: usize) -> (Vec<StringPart>, usize) {
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut text_start = s + 1;
        let mut j = s + 1;
        fn flush(parts: &mut Vec<StringPart>, text: &mut String, text_start: usize, to: usize) {
            if !text.is_empty() {
                parts.push(StringPart {
                    is_expr: false,
                    value: std::mem::take(text),
                    start: text_start,
                    end: to,
                    open: 0,
                    close: 0,
                    format: None,
                });
            }
        }
        loop {
            let c = self.at(j);
            if j >= self.end || c == 10 || c == NONE {
                self.report(
                    UNTERMINATED,
                    "This string is not closed.".into(),
                    "Close it with a \" on the same line; a string cannot span lines (use \\n).",
                    s,
                    j,
                );
                flush(&mut parts, &mut text, text_start, j);
                return (parts, j.min(self.bytes.len()));
            }
            if c == 34 {
                flush(&mut parts, &mut text, text_start, j);
                return (parts, j + 1);
            }
            if c == 92 {
                match self.escape(j, false) {
                    None => {
                        let m = format!("\\{} is not an escape.", self.escaped_text(j));
                        let next = self.after_escape(j);
                        self.report(BAD_CHAR, m, "Escapes are \\{ \\} \\\" \\\\ \\n \\r \\t.", j, next);
                        j = next;
                    }
                    Some(t) => {
                        text.push(t);
                        j += 2;
                    }
                }
                continue;
            }
            if c == 123 {
                let Some(sc) = self.scan_interp(j + 1, 0) else {
                    self.report(
                        UNTERMINATED,
                        "This { in a string has no matching }.".into(),
                        "Close the interpolation with }, or write \\{ for a literal brace.",
                        j,
                        self.end.min(j + 1),
                    );
                    let eol = self.index_of_nl(j);
                    flush(&mut parts, &mut text, text_start, j);
                    return (
                        parts,
                        match eol {
                            Some(e) if e <= self.end => e,
                            _ => self.end,
                        },
                    );
                };
                flush(&mut parts, &mut text, text_start, j);
                let mut part = StringPart {
                    is_expr: true,
                    value: String::new(),
                    start: j + 1,
                    end: sc.expr_end,
                    open: j,
                    close: sc.close,
                    format: None,
                };
                if let Some((fs, fe)) = sc.format {
                    let f = self.slice(fs, fe);
                    part.format = Some(f.to_string());
                    if !valid_format(f) {
                        let m = format!("\"{f}\" is not a format.");
                        self.report(
                            BAD_FORMAT,
                            m,
                            "A format is :.<n> (decimals), :, (commas), :,.<n>, :x, :X, :0<w>x or :0<w>X (hex, `<w>` digits).",

                            fs - 1,
                            fe,
                        );
                    }
                }
                parts.push(part);
                j = sc.close + 1;
                text_start = j;
                continue;
            }
            if c == 125 {
                self.report(
                    BAD_CHAR,
                    "A lone } in a string.".into(),
                    "Write \\} for a literal brace.",
                    j,
                    j + 1,
                );
                text.push('}');
                j += 1;
                continue;
            }
            let len = self.char_len(j);
            text.push_str(self.slice(j, j + len));
            j += len;
        }
    }

    fn push(
        &mut self,
        kind: Kind,
        text: &'a str,
        start: usize,
        end: usize,
        value: Val,
        parts: Option<Vec<StringPart>>,
    ) {
        let doc = self.doc.take().map(|d| Rc::from(d.join("\n")));
        self.tokens.push(Token {
            kind,
            text,
            start,
            end,
            nl: self.nl,
            doc,
            value,
            parts: parts.map(Rc::new),
        });
        self.nl = false;
    }

    fn run(&mut self, start: usize) {
        let end = self.end;
        let mut i = start;
        let mut line_has_token = false;
        let mut newlines = 0;
        while i < end {
            let c = self.at(i);
            if c == 10 {
                self.nl = true;
                line_has_token = false;
                newlines += 1;
                if newlines >= 2 {
                    self.doc = None;
                }
                i += 1;
                continue;
            }
            if c == 32 || c == 9 || c == 13 {
                i += 1;
                continue;
            }
            if c == 47 && self.at(i + 1) == 47 {
                let e = match self.index_of_nl(i) {
                    Some(e) if e <= end => e,
                    _ => end,
                };
                self.comments.push(Comment {
                    start: i,
                    end: e,
                    doc: self.at(i + 2) == 47 && self.at(i + 3) != 47 && !line_has_token,
                });
                if self.at(i + 2) == 47 && self.at(i + 3) != 47 && !line_has_token && i + 3 <= e {
                    let mut line = self.slice(i + 3, e);
                    line = line.strip_prefix(' ').unwrap_or(line);
                    line = line.trim_end();
                    self.doc.get_or_insert_with(Vec::new).push(line.to_string());
                }
                newlines = 0;
                i = e;
                continue;
            }
            if c == 47 && self.at(i + 1) == 42 {
                let found = (i + 2..self.bytes.len().saturating_sub(1))
                    .find(|&k| self.bytes[k] == b'*' && self.bytes[k + 1] == b'/');
                let stop = match found {
                    Some(e) if e + 2 <= end => e + 2,
                    _ => end,
                };
                self.report(
                    BLOCK_COMMENT,
                    "Bench has no block comments.".into(),
                    "Start each comment line with //.",
                    i,
                    stop,
                );
                if self.bytes[i..stop].contains(&b'\n') {
                    self.nl = true;
                }
                i = stop;
                continue;
            }
            if is_digit(c) {
                i = self.number(i);
                line_has_token = true;
                newlines = 0;
                continue;
            }
            if is_ident_start(c) {
                let s = i;
                while i < end && is_ident_part(self.at(i)) {
                    i += 1;
                }
                let text = self.slice(s, i);
                let kind = if is_keyword(text) { Kind::Kw } else { Kind::Ident };
                self.push(kind, text, s, i, Val::None, None);
                line_has_token = true;
                newlines = 0;
                continue;
            }
            if c == 34 {
                let s = i;
                let (parts, next) = self.lex_string(s);
                i = next;
                let text = self.slice(s, i);
                self.push(Kind::Str, text, s, i, Val::None, Some(parts));
                line_has_token = true;
                newlines = 0;
                continue;
            }
            if c == 39 {
                i = self.char_literal(i);
                line_has_token = true;
                newlines = 0;
                continue;
            }
            let rest = &self.bytes[i..];
            let p = PUNCT3
                .iter()
                .chain(PUNCT2.iter())
                .find(|p| rest.starts_with(p.as_bytes()))
                .copied()
                .or_else(|| {
                    PUNCT1
                        .bytes()
                        .position(|b| u32::from(b) == c)
                        .map(|k| &PUNCT1[k..k + 1])
                });
            match p {
                Some(p) if i + p.len() <= end => {
                    self.push(Kind::Punct, self.slice(i, i + p.len()), i, i + p.len(), Val::None, None);
                    line_has_token = true;
                    newlines = 0;
                    i += p.len();
                }
                _ => {
                    let ch = self.src.get(i..).and_then(|s| s.chars().next()).unwrap_or('\u{fffd}');
                    let m = format!("Unexpected character {}.", json_char(ch));
                    self.report(
                        BAD_CHAR,
                        m,
                        "Remove it; Bench source is ASCII outside strings.",
                        i,
                        i + ch.len_utf8(),
                    );
                    i += ch.len_utf8();
                }
            }
        }
        self.push(Kind::Eof, "", end, end, Val::None, None);
    }

    /// A number token starting at the digit `s`; returns where it ends.
    fn number(&mut self, s: usize) -> usize {
        let end = self.end;
        let after_dot = self
            .tokens
            .last()
            .is_some_and(|p| p.kind == Kind::Punct && (p.text == "." || p.text == "?.") && p.end == s);
        let mut i = s;
        let mut kind = Kind::Int;
        if self.at(i) == 48 && (self.at(i + 1) == 120 || self.at(i + 1) == 88) && !after_dot {
            i += 2;
            while i < end && is_hex(self.at(i)) {
                i += 1;
            }
            if i == s + 2 {
                self.report(
                    BAD_NUMBER,
                    "A hexadecimal number needs digits.".into(),
                    "Write 0x followed by hex digits, as 0xd800.",
                    s,
                    i,
                );
            }
        } else {
            while i < end && is_digit(self.at(i)) {
                i += 1;
            }
            if !after_dot {
                if self.at(i) == 46 && is_digit(self.at(i + 1)) {
                    kind = Kind::Float;
                    i += 1;
                    while i < end && is_digit(self.at(i)) {
                        i += 1;
                    }
                }
                let e = self.at(i);
                if (e == 101 || e == 69)
                    && (is_digit(self.at(i + 1))
                        || ((self.at(i + 1) == 45 || self.at(i + 1) == 43) && is_digit(self.at(i + 2))))
                {
                    kind = Kind::Float;
                    i += 2;
                    while i < end && is_digit(self.at(i)) {
                        i += 1;
                    }
                }
            }
        }
        if i < end && is_ident_part(self.at(i)) {
            let mut e = i;
            while e < end && is_ident_part(self.at(e)) {
                e += 1;
            }
            let m = format!("\"{}\" is not a number.", self.slice(s, e));
            self.report(
                BAD_NUMBER,
                m,
                "Number literals have no underscores or suffixes; convert by naming the type, as f64(n).",
                s,
                e,
            );
            i = e;
        }
        let text = self.slice(s, i);
        self.push(kind, text, s, i, Val::Num(js_number(text)), None);
        i
    }

    /// A Char literal starting at the quote `s`; returns where it ends.
    fn char_literal(&mut self, s: usize) -> usize {
        let end = self.end;
        let mut value: Option<char> = None;
        let mut j = s + 1;
        let mut ok = true;
        if self.at(j) == 92 {
            match self.escape(j, true) {
                Some(t) => {
                    value = Some(t);
                    j += 2;
                }
                None => {
                    let m = format!("\\{} is not an escape.", self.escaped_text(j));
                    let next = self.after_escape(j);
                    self.report(BAD_CHAR, m, "Escapes are \\{ \\} \\\" \\' \\\\ \\n \\r \\t.", j, next);
                    j = next;
                }
            }
        } else if j < end && self.at(j) != 10 && self.at(j) != 39 {
            let ch = self.src.get(j..).and_then(|t| t.chars().next());
            value = ch;
            j += self.char_len(j).max(1);
        } else {
            ok = false;
        }
        if ok && self.at(j) == 39 {
            j += 1;
        } else {
            let mut k = j;
            while k < end && self.at(k) != 10 && self.at(k) != 39 {
                k += 1;
            }
            if self.at(k) == 39 {
                k += 1;
            }
            j = k;
            self.report(
                UNTERMINATED,
                "A Char literal is exactly one code point between quotes.".into(),
                "Write 'a'; use a String for longer text.",
                s,
                j,
            );
        }
        let text = self.slice(s, j);
        self.push(Kind::Char, text, s, j, Val::Char(value), None);
        j
    }
}
