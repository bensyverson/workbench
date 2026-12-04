// The Bench lexer, ported from kit/bench/lexer.js. Works on UTF-16 code units
// so every offset equals the JS parser's.

use crate::tree::{Diag, LineTable};
use std::rc::Rc;

pub const E_UNTERMINATED: &str = "E002";
pub const E_BAD_CHAR: &str = "E003";
pub const E_BAD_NUMBER: &str = "E004";
pub const E_BAD_FORMAT: &str = "E012";
pub const E_BLOCK_COMMENT: &str = "E017";

const KEYWORDS: [&str; 31] = [
    "bench", "use", "as", "pub", "fn", "let", "var", "type", "record", "enum", "union", "if", "else", "match",
    "for", "in", "while", "break", "continue", "return", "try", "fail", "fails", "inout", "is", "none", "true",
    "false", "core", "throw", "catch",
];
const KEYWORDS_EXTRA: [&str; 2] = ["do", "guard"];
const PUNCT3: [&str; 2] = ["..<", "..."];
const PUNCT2: [&str; 24] = [
    "..", "<<", ">>", "<=", ">=", "==", "!=", "&&", "||", "??", "?.", "->", "=>", "**", "+=", "-=", "*=", "/=",
    "%=", "+%", "-%", "*%", "+|", "-|",
];
const PUNCT1: &str = "+-*/%&|^~!<>=.,:;(){}[]?";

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

#[derive(Clone)]
pub enum Val {
    None,
    Num(f64),
    Char(String),
}

pub struct StringPart {
    pub is_expr: bool,
    pub value: String,
    pub start: usize,
    pub end: usize,
    pub open: usize,
    pub close: usize,
    pub format: Option<String>,
}

#[derive(Clone)]
pub struct Token {
    pub kind: Kind,
    pub text: Rc<str>,
    pub start: usize,
    pub end: usize,
    pub nl: bool,
    pub line: usize,
    pub column: usize,
    pub doc: Option<Rc<str>>,
    pub value: Val,
    pub parts: Option<Rc<Vec<StringPart>>>,
}

const NONE: u32 = 0x11_0000;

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
    KEYWORDS.contains(&s) || KEYWORDS_EXTRA.contains(&s)
}

pub fn utf16(s: &[u16]) -> String {
    String::from_utf16_lossy(s)
}

/// JS `Number(text)` for the number-token shapes the lexer produces.
fn js_number(text: &str) -> f64 {
    let b = text.as_bytes();
    if b.len() >= 2 && b[0] == b'0' && (b[1] == b'x' || b[1] == b'X') {
        let digits = &text[2..];
        if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
            return f64::NAN;
        }
        let mut v = 0.0f64;
        for c in digits.bytes() {
            v = v * 16.0 + (c as char).to_digit(16).unwrap() as f64;
        }
        return v;
    }
    text.parse::<f64>().unwrap_or(f64::NAN)
}

/// JSON.stringify of one UTF-16 code unit as a string.
fn json_unit(c: u16) -> String {
    match c {
        0x22 => "\"\\\"\"".into(),
        0x5c => "\"\\\\\"".into(),
        0x0a => "\"\\n\"".into(),
        0x0d => "\"\\r\"".into(),
        0x09 => "\"\\t\"".into(),
        0x08 => "\"\\b\"".into(),
        0x0c => "\"\\f\"".into(),
        c if c < 0x20 || (0xd800..=0xdfff).contains(&c) => format!("\"\\u{:04x}\"", c),
        c => format!("\"{}\"", char::from_u32(c as u32).unwrap()),
    }
}

fn valid_format(f: &[u16]) -> bool {
    // ^(,(\.\d+)?|\.\d+)$
    let digits = |s: &[u16]| !s.is_empty() && s.iter().all(|&c| (48..=57).contains(&c));
    match f.first() {
        Some(&44) => f.len() == 1 || (f[1] == 46 && digits(&f[2..])),
        Some(&46) => digits(&f[1..]),
        _ => false,
    }
}

struct Interp {
    expr_end: usize,
    format: Option<(usize, usize)>,
    close: usize,
}

pub struct Lexed {
    pub tokens: Vec<Token>,
    pub diags: Vec<Diag>,
}

struct Lexer<'a> {
    src: &'a [u16],
    lines: &'a LineTable,
    end: usize,
    tokens: Vec<Token>,
    diags: Vec<Diag>,
    nl: bool,
    doc: Option<Vec<String>>,
}

pub fn lex(src: &[u16], lines: &LineTable, start: usize, end: usize) -> Lexed {
    let mut lx = Lexer { src, lines, end, tokens: Vec::new(), diags: Vec::new(), nl: false, doc: None };
    lx.run(start);
    Lexed { tokens: lx.tokens, diags: lx.diags }
}

impl<'a> Lexer<'a> {
    fn at(&self, i: usize) -> u32 {
        self.src.get(i).map_or(NONE, |&c| c as u32)
    }

    fn report(&mut self, code: &'static str, message: String, tip: &str, s: usize, e: usize) {
        self.diags.push(Diag { code, message, tip: tip.to_string(), start: s, end: e.max(s), edits: None });
    }

    fn index_of_nl(&self, from: usize) -> Option<usize> {
        (from..self.src.len()).find(|&k| self.src[k] == 10)
    }

    fn skip_string(&self, mut j: usize) -> Option<usize> {
        j += 1;
        while j < self.end {
            let c = self.at(j);
            if c == 92 {
                j += 2;
                continue;
            }
            if c == 34 {
                return Some(j + 1);
            }
            if c == 10 {
                return None;
            }
            if c == 123 {
                let s = self.scan_interp(j + 1)?;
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
            j += 2;
        } else {
            j += if self.code_point_at(j) > 0xffff { 2 } else { 1 };
        }
        if self.at(j) == 39 {
            Some(j + 1)
        } else {
            None
        }
    }

    fn code_point_at(&self, j: usize) -> u32 {
        let Some(&c) = self.src.get(j) else { return 0 };
        let c = c as u32;
        if (0xd800..0xdc00).contains(&c) {
            if let Some(&d) = self.src.get(j + 1) {
                let d = d as u32;
                if (0xdc00..0xe000).contains(&d) {
                    return 0x10000 + ((c - 0xd800) << 10) + (d - 0xdc00);
                }
            }
        }
        c
    }

    fn scan_interp(&self, mut j: usize) -> Option<Interp> {
        let mut depth: i32 = 0;
        let mut expr_end: Option<usize> = None;
        let mut format: Option<(usize, usize)> = None;
        while j < self.end {
            let c = self.at(j);
            if c == 10 {
                return None;
            }
            if c == 34 {
                j = self.skip_string(j)?;
                continue;
            }
            if c == 39 {
                match self.skip_char(j) {
                    None => {
                        j += 1;
                        continue;
                    }
                    Some(k) => {
                        j = k;
                        continue;
                    }
                }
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

    /// One escape after the backslash at `j`: its text unit and the next index.
    fn escape(&self, j: usize, in_char: bool) -> Option<(u16, usize)> {
        let t = match self.at(j + 1) {
            110 => 10,
            114 => 13,
            116 => 9,
            92 => 92,
            34 => 34,
            123 => 123,
            125 => 125,
            39 if in_char => 39,
            _ => return None,
        };
        Some((t, j + 2))
    }

    fn unit_text(&self, j: usize) -> String {
        // `${src[j + 1] ?? ""}`: a lone unit, lossy for a lone surrogate.
        self.src.get(j + 1).map_or(String::new(), |&c| utf16(&[c]))
    }

    fn lex_string(&mut self, s: usize) -> (Vec<StringPart>, usize) {
        let mut parts = Vec::new();
        let mut text: Vec<u16> = Vec::new();
        let mut text_start = s + 1;
        let mut j = s + 1;
        fn flush(parts: &mut Vec<StringPart>, text: &mut Vec<u16>, text_start: usize, to: usize) {
            if !text.is_empty() {
                parts.push(StringPart {
                    is_expr: false,
                    value: utf16(text),
                    start: text_start,
                    end: to,
                    open: 0,
                    close: 0,
                    format: None,
                });
            }
            text.clear();
        }
        loop {
            let c = self.at(j);
            if j >= self.end || c == 10 || c == NONE {
                self.report(
                    E_UNTERMINATED,
                    "This string is not closed.".into(),
                    "Close it with a \" on the same line; a string cannot span lines (use \\n).",
                    s,
                    j,
                );
                flush(&mut parts, &mut text, text_start, j);
                return (parts, j);
            }
            if c == 34 {
                flush(&mut parts, &mut text, text_start, j);
                return (parts, j + 1);
            }
            if c == 92 {
                match self.escape(j, false) {
                    None => {
                        let m = format!("\\{} is not an escape.", self.unit_text(j));
                        self.report(E_BAD_CHAR, m, "Escapes are \\{ \\} \\\" \\\\ \\n \\r \\t.", j, j + 2);
                        j += 2;
                    }
                    Some((t, next)) => {
                        text.push(t);
                        j = next;
                    }
                }
                continue;
            }
            if c == 123 {
                let Some(sc) = self.scan_interp(j + 1) else {
                    self.report(
                        E_UNTERMINATED,
                        "This { in a string has no matching }.".into(),
                        "Close the interpolation with }, or write \\{ for a literal brace.",
                        j,
                        self.end.min(j + 1),
                    );
                    let eol = self.index_of_nl(j);
                    flush(&mut parts, &mut text, text_start, j);
                    return (parts, match eol {
                        Some(e) if e <= self.end => e,
                        _ => self.end,
                    });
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
                    let f = &self.src[fs..fe];
                    part.format = Some(utf16(f));
                    if !valid_format(f) {
                        let m = format!("\"{}\" is not a format.", utf16(f));
                        self.report(
                            E_BAD_FORMAT,
                            m,
                            "A format is :.<n> (decimals), :, (commas) or :,.<n>.",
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
                    E_BAD_CHAR,
                    "A lone } in a string.".into(),
                    "Write \\} for a literal brace.",
                    j,
                    j + 1,
                );
                text.push(125);
                j += 1;
                continue;
            }
            text.push(c as u16);
            j += 1;
        }
    }

    fn push(&mut self, kind: Kind, text: Rc<str>, start: usize, end: usize, value: Val, parts: Option<Rc<Vec<StringPart>>>) {
        let (line, column) = self.lines.at(start);
        let doc = self.doc.take().map(|d| Rc::from(d.join("\n")));
        self.tokens.push(Token { kind, text, start, end, nl: self.nl, line, column, doc, value, parts });
        self.nl = false;
    }

    fn slice(&self, a: usize, b: usize) -> Rc<str> {
        Rc::from(utf16(&self.src[a..b.min(self.src.len())]))
    }

    fn run(&mut self, start: usize) {
        let src = self.src;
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
                if self.at(i + 2) == 47 && self.at(i + 3) != 47 && !line_has_token && i + 3 <= e {
                    let mut line = utf16(&src[i + 3..e]);
                    if line.starts_with(' ') {
                        line.remove(0);
                    }
                    if line.ends_with('\r') {
                        line.pop();
                    }
                    self.doc.get_or_insert_with(Vec::new).push(line);
                }
                newlines = 0;
                i = e;
                continue;
            }
            if c == 47 && self.at(i + 1) == 42 {
                let found = (i + 2..src.len().saturating_sub(1)).find(|&k| src[k] == 42 && src[k + 1] == 47);
                let stop = match found {
                    Some(e) if e + 2 <= end => e + 2,
                    _ => end,
                };
                self.report(E_BLOCK_COMMENT, "Bench has no block comments.".into(), "Start each comment line with //.", i, stop);
                for k in i..stop {
                    if src[k] == 10 {
                        self.nl = true;
                    }
                }
                i = stop;
                continue;
            }
            if is_digit(c) {
                let after_dot = match self.tokens.last() {
                    Some(p) => p.kind == Kind::Punct && (&*p.text == "." || &*p.text == "?.") && p.end == i,
                    None => false,
                };
                let s = i;
                let mut kind = Kind::Int;
                if c == 48 && (self.at(i + 1) == 120 || self.at(i + 1) == 88) && !after_dot {
                    i += 2;
                    while i < end && is_hex(self.at(i)) {
                        i += 1;
                    }
                    if i == s + 2 {
                        self.report(
                            E_BAD_NUMBER,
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
                    let m = format!("\"{}\" is not a number.", utf16(&src[s..e]));
                    self.report(
                        E_BAD_NUMBER,
                        m,
                        "Number literals have no underscores or suffixes; convert by naming the type, as f64(n).",
                        s,
                        e,
                    );
                    i = e;
                }
                let text = self.slice(s, i);
                let v = js_number(&text);
                self.push(kind, text, s, i, Val::Num(v), None);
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
                let kind = if is_keyword(&text) { Kind::Kw } else { Kind::Ident };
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
                self.push(Kind::Str, text, s, i, Val::None, Some(Rc::new(parts)));
                line_has_token = true;
                newlines = 0;
                continue;
            }
            if c == 39 {
                let s = i;
                let mut value = String::new();
                let mut j = i + 1;
                let mut ok = true;
                if self.at(j) == 92 {
                    match self.escape(j, true) {
                        Some((t, n)) => {
                            value = utf16(&[t]);
                            j = n;
                        }
                        None => {
                            let m = format!("\\{} is not an escape.", self.unit_text(j));
                            self.report(E_BAD_CHAR, m, "Escapes are \\{ \\} \\\" \\' \\\\ \\n \\r \\t.", j, j + 2);
                            j += 2;
                        }
                    }
                } else if j < end && self.at(j) != 10 && self.at(j) != 39 {
                    let cp = self.code_point_at(j);
                    value = char::from_u32(cp).unwrap_or('\u{fffd}').to_string();
                    j += if cp > 0xffff { 2 } else { 1 };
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
                        E_UNTERMINATED,
                        "A Char literal is exactly one code point between quotes.".into(),
                        "Write 'a'; use a String for longer text.",
                        s,
                        j,
                    );
                }
                i = j;
                let text = self.slice(s, i);
                self.push(Kind::Char, text, s, i, Val::Char(value), None);
                line_has_token = true;
                newlines = 0;
                continue;
            }
            // Look at up to three code units; a non-ASCII unit (0xff here) never matches.
            let unit = |k: usize| -> u8 { src.get(i + k).filter(|&&u| u < 128).map_or(0xff, |&u| u as u8) };
            let (u0, u1, u2) = (unit(0), unit(1), unit(2));
            let p: &'static str = if u2 != 0xff && PUNCT3.iter().any(|x| x.as_bytes() == [u0, u1, u2]) {
                PUNCT3.iter().find(|x| x.as_bytes() == [u0, u1, u2]).unwrap()
            } else if u1 != 0xff && PUNCT2.iter().any(|x| x.as_bytes() == [u0, u1]) {
                PUNCT2.iter().find(|x| x.as_bytes() == [u0, u1]).unwrap()
            } else if u0 != 0xff && PUNCT1.as_bytes().contains(&u0) {
                let idx = PUNCT1.as_bytes().iter().position(|&b| b == u0).unwrap();
                &PUNCT1[idx..idx + 1]
            } else {
                ""
            };
            if p.is_empty() || i + p.len() > end {
                let m = format!("Unexpected character {}.", json_unit(c as u16));
                self.report(E_BAD_CHAR, m, "Remove it; Bench source is ASCII outside strings.", i, i + 1);
                i += 1;
                continue;
            }
            self.push(Kind::Punct, Rc::from(p), i, i + p.len(), Val::None, None);
            line_has_token = true;
                newlines = 0;
            i += p.len();
        }
        self.push(Kind::Eof, Rc::from(""), end, end, Val::None, None);
    }
}
