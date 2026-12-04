// Expressions, ported from parser-expr.js: binary levels by precedence
// climbing, then `**`, prefix and postfix forms, and the primaries.

use crate::core::*;
use crate::lexer::{lex, Kind, Token, Val};
use crate::tree::{Node, V};

const PREC_CMP: u8 = 3;
const PREC_RANGE: u8 = 4;
const PREC_COALESCE: u8 = 5;

fn binary_prec(op: &str) -> u8 {
    match op {
        "||" => 1,
        "&&" => 2,
        "==" | "!=" | "<" | "<=" | ">" | ">=" | "is" => PREC_CMP,
        "..<" => PREC_RANGE,
        "??" => PREC_COALESCE,
        "+" | "-" | "+%" | "-%" | "+|" | "-|" | "|" | "^" => 6,
        "*" | "/" | "%" | "*%" | "&" => 7,
        "<<" | ">>" => 8,
        _ => 0,
    }
}

fn is_arithmetic_op(op: &str) -> bool {
    matches!(op, "+" | "-" | "+%" | "-%" | "+|" | "-|" | "|" | "^" | "*" | "/" | "%" | "*%" | "&" | "<<" | ">>")
}

fn is_compare_op(op: &str) -> bool {
    matches!(op, "==" | "!=" | "<" | "<=" | ">" | ">=")
}

fn is_arithmetic(n: &Node) -> bool {
    n.ty == "Binary" && n.str_prop("op").is_some_and(is_arithmetic_op)
}

fn num(t: &Token) -> f64 {
    match t.value {
        Val::Num(n) => n,
        _ => 0.0,
    }
}

fn char_value(t: &Token) -> String {
    match &t.value {
        Val::Char(c) => c.clone(),
        _ => String::new(),
    }
}

enum Paren {
    One(Node),
    Many(Vec<Node>),
}

impl<'a> Parser<'a> {
    pub fn parse_expr(&mut self) -> R<Node> {
        self.parse_binary(1)
    }

    /// The level `..<` is parsed at by `for` itself.
    pub fn parse_above_range(&mut self) -> R<Node> {
        self.parse_binary(PREC_RANGE + 1)
    }

    fn parse_binary(&mut self, min: u8) -> R<Node> {
        self.nested(|p| {
            let mut left = p.parse_pow()?;
            loop {
                let t = p.tok().clone();
                if p.brk(&t) {
                    return Ok(left);
                }
                if t.kind == Kind::Punct && &*t.text == ".." {
                    return p.fail(BARE_RANGE, "There is no `..` without `<`.".into(), "Write `a ..< b` for a range that leaves the end out.", t.start, t.end);
                }
                if t.kind == Kind::Punct && &*t.text == "..." {
                    return p.fail(STAGE2, "`...` ranges are module syntax, which is stage 2.".into(), "Stage 1 parses the core language only; use `..<` in a for loop.", t.start, t.end);
                }
                let op: &str = &t.text;
                let prec = if t.kind == Kind::Punct || (t.kind == Kind::Kw && op == "is") { binary_prec(op) } else { 0 };
                if prec == 0 || prec < min {
                    return Ok(left);
                }
                if op == "..<" {
                    return p.fail(RANGE_OUTSIDE_FOR, "`..<` is a range only in a for loop.".into(), "Write `for i in a ..< b { … }`.", t.start, t.end);
                }
                if prec == PREC_CMP && ((left.ty == "Binary" && left.str_prop("op").is_some_and(is_compare_op)) || left.ty == "Is") {
                    return p.fail(NON_ASSOCIATIVE, "Comparisons do not chain.".into(), "Parenthesize one side, or join two comparisons with && .", t.start, t.end);
                }
                p.next();
                let start = left.start;
                if op == "is" {
                    let pattern = p.parse_pattern()?;
                    left = p.mk("Is", start, vec![("operand", left.into()), ("pattern", pattern.into())]);
                    continue;
                }
                let right = p.parse_binary(if op == "??" { prec } else { prec + 1 })?;
                let (la, ra) = (is_arithmetic(&left), is_arithmetic(&right));
                left = p.mk("Binary", start, vec![("op", op.into()), ("left", left.into()), ("right", right.into())]);
                if op == "??" && (la || ra) {
                    let (s, e) = (left.start, left.end);
                    p.error(COALESCE_ARITHMETIC, "`??` next to arithmetic needs parentheses.".into(), "Write `(a ?? b) + c` or `a ?? (b + c)`.", s, e, None);
                }
            }
        })
    }

    /// `**` is right-associative and binds looser than the prefix operators.
    fn parse_pow(&mut self) -> R<Node> {
        let base = self.parse_prefix()?;
        let t = self.tok().clone();
        if !(t.kind == Kind::Punct && &*t.text == "**") || self.brk(&t) {
            return Ok(base);
        }
        if base.ty == "Unary" && base.str_prop("op") == Some("-") {
            return self.fail(NEGATED_POWER, "A minus directly on a `**` base is unclear.".into(), "Write `-(2 ** 2)` or `(-2) ** 2`.", base.start, t.end);
        }
        self.next();
        let right = self.parse_pow()?;
        let start = base.start;
        Ok(self.mk("Binary", start, vec![("op", "**".into()), ("left", base.into()), ("right", right.into())]))
    }

    fn parse_prefix(&mut self) -> R<Node> {
        self.nested(|p| {
            let t = p.tok().clone();
            if t.kind == Kind::Kw && &*t.text == "try" {
                p.next();
                let operand = p.parse_prefix()?;
                return Ok(p.mk("Try", t.start, vec![("operand", operand.into())]));
            }
            if t.kind == Kind::Punct && matches!(&*t.text, "-" | "!" | "~") {
                p.next();
                let n = p.tok().clone();
                if &*t.text == "-" && (n.kind == Kind::Int || n.kind == Kind::Float) {
                    let after = p.peek(1);
                    let postfix = after.kind == Kind::Punct && matches!(&*after.text, "." | "?." | "[" | "(" | "**");
                    if !postfix {
                        p.next();
                        let raw = format!("-{}", n.text);
                        let ty = if n.kind == Kind::Int { "Int" } else { "Float" };
                        return Ok(p.mk(ty, t.start, vec![("value", (-num(&n)).into()), ("raw", raw.into())]));
                    }
                }
                let operand = p.parse_prefix()?;
                return Ok(p.mk("Unary", t.start, vec![("op", (&*t.text).into()), ("operand", operand.into())]));
            }
            p.parse_postfix()
        })
    }

    /// True when the line the current `.` starts is a new match arm, not a chain.
    fn looks_like_arm(&self) -> bool {
        let mut k = 1;
        let name = self.peek(k);
        if name.kind != Kind::Ident && name.kind != Kind::Kw {
            return false;
        }
        k += 1;
        if self.is_p_at("(", k) {
            let mut depth = 0;
            while self.peek(k).kind != Kind::Eof {
                if self.is_p_at("(", k) {
                    depth += 1;
                } else if self.is_p_at(")", k) {
                    depth -= 1;
                    if depth == 0 {
                        k += 1;
                        break;
                    }
                }
                k += 1;
            }
        }
        self.is_p_at("=>", k) || self.is_p_at(",", k)
    }

    fn parse_postfix(&mut self) -> R<Node> {
        let mut e = self.parse_primary()?;
        loop {
            let t = self.tok().clone();
            if t.kind != Kind::Punct {
                return Ok(e);
            }
            let text: &str = &t.text;
            if text == "." || text == "?." {
                if t.nl && self.sig && self.arm && self.looks_like_arm() {
                    return Ok(e);
                }
                self.next();
                let name = self.tok().clone();
                if !matches!(name.kind, Kind::Ident | Kind::Kw | Kind::Int) {
                    return self.unexpected("a field name after `.`", None);
                }
                self.next();
                let start = e.start;
                e = self.mk("Member", start, vec![("object", e.into()), ("name", (&*name.text).into()), ("optional", (text == "?.").into())]);
                continue;
            }
            if self.brk(&t) {
                return Ok(e);
            }
            if text == "(" {
                self.next();
                let args = self.parse_args()?;
                let start = e.start;
                e = self.mk("Call", start, vec![("callee", e.into()), ("args", args.into())]);
                continue;
            }
            if text == "[" {
                self.next();
                let (index, dflt) = self.within(false, false, |p| {
                    let index = p.parse_expr()?;
                    let mut dflt = None;
                    if p.is_p(",") {
                        p.next();
                        if !(p.tok().kind == Kind::Ident && &*p.tok().text == "default" && p.is_p_at(":", 1)) {
                            return p.unexpected("`default:`", None);
                        }
                        p.next();
                        p.next();
                        dflt = Some(p.parse_expr()?);
                    }
                    Ok((index, dflt))
                })?;
                self.expect_p("]")?;
                let start = e.start;
                e = self.mk("Index", start, vec![("object", e.into()), ("index", index.into()), ("default", dflt.into())]);
                continue;
            }
            return Ok(e);
        }
    }

    /// After the `(` of a call: arguments up to and including `)`.
    pub fn parse_args(&mut self) -> R<Vec<Node>> {
        let mut args = Vec::new();
        self.within(false, false, |p| {
            while !p.is_p(")") {
                let start = p.tok().start;
                let mut inout = false;
                if p.is_p("&") {
                    p.next();
                    inout = true;
                }
                let mut label: Option<String> = None;
                let t = p.tok().clone();
                if (t.kind == Kind::Ident || (t.kind == Kind::Kw && &*t.text == "else")) && p.is_p_at(":", 1) {
                    label = Some(t.text.to_string());
                    p.next();
                    p.next();
                }
                let value = p.parse_expr()?;
                args.push(p.mk("Arg", start, vec![("label", label.into()), ("inout", inout.into()), ("value", value.into())]));
                if p.is_p(",") {
                    p.next();
                } else {
                    break;
                }
            }
            Ok(())
        })?;
        self.expect_p(")")?;
        Ok(args)
    }

    /// Whether the `(` at the cursor opens a lambda: its `)` is followed by `=>` or `->`.
    fn is_lambda_ahead(&self) -> bool {
        let mut depth = 0;
        let mut k = 0;
        while self.peek(k).kind != Kind::Eof {
            if self.is_p_at("(", k) {
                depth += 1;
            } else if self.is_p_at(")", k) {
                depth -= 1;
                if depth == 0 {
                    return self.is_p_at("=>", k + 1) || self.is_p_at("->", k + 1);
                }
            }
            k += 1;
        }
        false
    }

    fn parse_lambda(&mut self) -> R<Node> {
        let start = self.next().start;
        let mut params = Vec::new();
        self.within(false, false, |p| {
            while !p.is_p(")") {
                let t = p.expect_ident("a parameter name")?;
                let mut param_type = None;
                if p.is_p(":") {
                    p.next();
                    param_type = Some(p.parse_type()?);
                }
                params.push(p.mk("LambdaParam", t.start, vec![("name", (&*t.text).into()), ("paramType", param_type.into())]));
                if p.is_p(",") {
                    p.next();
                } else {
                    break;
                }
            }
            Ok(())
        })?;
        self.expect_p(")")?;
        let mut ret = None;
        if self.is_p("->") {
            self.next();
            ret = Some(self.parse_type()?);
        }
        self.expect_p("=>")?;
        let body = if self.is_p("{") { self.parse_block()? } else { self.parse_expr()? };
        Ok(self.mk("Lambda", start, vec![("params", params.into()), ("ret", ret.into()), ("body", body.into())]))
    }

    fn parse_string(&mut self, t: &Token) -> R<Node> {
        self.next();
        let mut parts: Vec<Node> = Vec::new();
        if let Some(src_parts) = &t.parts {
            for part in src_parts.iter() {
                if !part.is_expr {
                    parts.push(self.node("Text", part.start, part.end, vec![("value", part.value.as_str().into())]));
                    continue;
                }
                let sub = lex(self.src, self.lines, part.start, part.end);
                self.diags.extend(sub.diags);
                if sub.tokens[0].kind == Kind::Eof {
                    return self.fail(UNEXPECTED, "An interpolation is empty.".into(), "Put an expression between the braces, or write \\{ for a brace.", part.open, part.close + 1);
                }
                // Parse the interpolation with this parser's state swapped for a fresh one.
                let first_start = sub.tokens[0].start;
                let saved_tokens = std::mem::replace(&mut self.tokens, sub.tokens);
                let (si, ss, sa, sl) = (self.i, self.sig, self.arm, self.last_end);
                self.i = 0;
                self.sig = false;
                self.arm = false;
                self.last_end = first_start;
                let r = self.parse_interp_expr();
                self.tokens = saved_tokens;
                self.i = si;
                self.sig = ss;
                self.arm = sa;
                self.last_end = sl;
                let expr = r?;
                parts.push(self.node(
                    "Interp",
                    part.open,
                    part.close + 1,
                    vec![("expr", expr.into()), ("format", part.format.clone().into())],
                ));
            }
        }
        Ok(self.node("String", t.start, t.end, vec![("parts", parts.into())]))
    }

    fn parse_interp_expr(&mut self) -> R<Node> {
        let expr = self.parse_expr()?;
        if self.tok().kind != Kind::Eof {
            return self.unexpected("`}` to end the interpolation", None);
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> R<Node> {
        let t = self.tok().clone();
        let start = t.start;
        match t.kind {
            Kind::Int => {
                self.next();
                Ok(self.mk("Int", start, vec![("value", num(&t).into()), ("raw", (&*t.text).into())]))
            }
            Kind::Float => {
                self.next();
                Ok(self.mk("Float", start, vec![("value", num(&t).into()), ("raw", (&*t.text).into())]))
            }
            Kind::Char => {
                self.next();
                Ok(self.mk("Char", start, vec![("value", char_value(&t).into())]))
            }
            Kind::Str => self.parse_string(&t),
            Kind::Ident => {
                if &*t.text == "_" {
                    return self.fail(UNEXPECTED, "`_` is the wildcard, not a value.".into(), "Name the value, or leave it out.", t.start, t.end);
                }
                if &*t.text == "Set" && self.is_p_at("<", 1) {
                    return self.parse_collection();
                }
                self.next();
                Ok(self.mk("Ident", start, vec![("name", (&*t.text).into())]))
            }
            Kind::Kw => self.parse_keyword_primary(&t),
            Kind::Punct => self.parse_punct_primary(&t),
            Kind::Eof => self.unexpected("an expression", None),
        }
    }

    fn parse_keyword_primary(&mut self, t: &Token) -> R<Node> {
        let start = t.start;
        match &*t.text {
            "true" | "false" => {
                self.next();
                Ok(self.mk("Bool", start, vec![("value", (&*t.text == "true").into())]))
            }
            "none" => {
                self.next();
                Ok(self.mk("None", start, vec![]))
            }
            "core" => {
                self.next();
                Ok(self.mk("Ident", start, vec![("name", "core".into())]))
            }
            "fail" => {
                self.next();
                self.expect_p("(")?;
                let arg = self.within(false, false, |p| p.parse_expr())?;
                self.expect_p(")")?;
                Ok(self.mk("Fail", start, vec![("arg", arg.into())]))
            }
            "if" => self.parse_if_expr(),
            "match" => {
                self.next();
                let subject = self.parse_expr()?;
                let arms = self.parse_match_body(true)?;
                Ok(self.mk("MatchExpr", start, vec![("subject", subject.into()), ("arms", arms.into())]))
            }
            _ => self.unexpected("an expression", None),
        }
    }

    fn parse_punct_primary(&mut self, t: &Token) -> R<Node> {
        let start = t.start;
        match &*t.text {
            "(" => {
                if self.is_lambda_ahead() {
                    self.parse_lambda()
                } else {
                    self.parse_paren()
                }
            }
            "[" => {
                if self.is_collection_ahead() {
                    self.parse_collection()
                } else {
                    self.parse_list_or_map()
                }
            }
            "." => {
                self.next();
                if self.is_p("(") {
                    self.next();
                    let args = self.parse_args()?;
                    return Ok(self.mk("AnonRecord", start, vec![("args", args.into())]));
                }
                let name = self.expect_name("a case or member name after `.`")?;
                let mut args = None;
                if self.is_p("(") && !self.brk_here() {
                    self.next();
                    args = Some(self.parse_args()?);
                }
                Ok(self.mk("Dot", start, vec![("name", (&*name.text).into()), ("args", args.into())]))
            }
            "..." => self.fail(STAGE2, "`...` is module syntax, which is stage 2.".into(), "Stage 1 parses the core language only.", t.start, t.end),
            _ => self.unexpected("an expression", None),
        }
    }

    fn parse_paren(&mut self) -> R<Node> {
        let start = self.next().start;
        let r = self.within(false, false, |p| {
            if p.is_p(")") {
                let end = p.tok().end;
                return p.fail(UNEXPECTED, "`()` is not a value.".into(), "Leave it out; a function that returns nothing returns no value.", start, end);
            }
            let first = p.parse_expr()?;
            if !p.is_p(",") {
                return Ok(Paren::One(first));
            }
            let mut items = vec![first];
            while p.is_p(",") {
                p.next();
                if p.is_p(")") {
                    break;
                }
                items.push(p.parse_expr()?);
            }
            Ok(Paren::Many(items))
        })?;
        self.expect_p(")")?;
        Ok(match r {
            Paren::Many(items) => self.mk("Tuple", start, vec![("items", items.into())]),
            Paren::One(first) => self.mk("Paren", start, vec![("expr", first.into())]),
        })
    }

    /// `[T]()`: a `]` followed by `()`.
    fn is_collection_ahead(&self) -> bool {
        let mut depth = 0;
        let mut k = 0;
        while self.peek(k).kind != Kind::Eof {
            if self.is_p_at("[", k) {
                depth += 1;
            } else if self.is_p_at("]", k) {
                depth -= 1;
                if depth == 0 {
                    return self.is_p_at("(", k + 1) && self.is_p_at(")", k + 2);
                }
            }
            k += 1;
        }
        false
    }

    /// An empty-collection constructor: `[T]()`, `[K: V]()`, `Set<T>()`.
    fn parse_collection(&mut self) -> R<Node> {
        let start = self.tok().start;
        let collection_type = self.parse_type()?;
        self.expect_p("(")?;
        self.expect_p(")")?;
        Ok(self.mk("Collection", start, vec![("collectionType", collection_type.into())]))
    }

    fn parse_list_or_map(&mut self) -> R<Node> {
        let start = self.next().start;
        let (items, entries) = self.within(false, false, |p| {
            let mut items: Vec<Node> = Vec::new();
            let mut entries: Vec<(Node, Node)> = Vec::new();
            while !p.is_p("]") {
                let first = p.parse_expr()?;
                if p.is_p(":") && items.is_empty() {
                    p.next();
                    let value = p.parse_expr()?;
                    entries.push((first, value));
                } else {
                    items.push(first);
                }
                if p.is_p(",") {
                    p.next();
                } else {
                    break;
                }
            }
            Ok((items, entries))
        })?;
        self.expect_p("]")?;
        if !entries.is_empty() {
            let list = entries
                .into_iter()
                .map(|(k, v)| V::Obj(vec![("key", k.into()), ("value", v.into())]))
                .collect();
            Ok(self.mk("Map", start, vec![("entries", V::List(list))]))
        } else {
            Ok(self.mk("List", start, vec![("items", items.into())]))
        }
    }

    /// `if` as an expression: one expression per branch, and an else.
    fn parse_if_expr(&mut self) -> R<Node> {
        let start = self.next().start;
        let cond = self.parse_expr()?;
        let then = self.parse_branch()?;
        if !self.is_kw("else") {
            let t = self.tok().clone();
            return self.fail(UNEXPECTED, "An if expression needs its else.".into(), "Write `if c { a } else { b }`.", t.start, t.end);
        }
        self.check_else();
        self.next();
        let other = if self.is_kw("if") { self.parse_if_expr()? } else { self.parse_branch()? };
        Ok(self.mk("IfExpr", start, vec![("cond", cond.into()), ("then", then.into()), ("else", other.into())]))
    }

    fn parse_branch(&mut self) -> R<Node> {
        self.expect_p("{")?;
        let e = self.within(false, false, |p| p.parse_expr())?;
        self.expect_p("}")?;
        Ok(e)
    }

    /// `else` must follow `}` on the same line.
    pub fn check_else(&mut self) {
        let t = self.tok().clone();
        if t.nl {
            self.error(ELSE_NEWLINE, "`else` must follow `}` on the same line.".into(), "Write `} else {` on one line.", t.start, t.end, None);
        }
    }
}
