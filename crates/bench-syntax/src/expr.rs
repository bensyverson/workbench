//! Expressions: binary levels by precedence climbing, then `**`, prefix and postfix forms, and
//! the primaries.

use crate::ast::*;
use crate::codes::*;
use crate::core::*;
use crate::lexer::{Kind, Token, Val, lex};
use wb_base::Span;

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

fn num(t: &Token) -> f64 {
    if let Val::Num(n) = t.value { n } else { 0.0 }
}

fn char_value(t: &Token) -> Option<char> {
    if let Val::Char(c) = t.value { c } else { None }
}

enum Paren {
    One(ExprId),
    Many(Vec<ExprId>),
}

impl Parser<'_> {
    pub fn parse_expr(&mut self) -> R<ExprId> {
        self.parse_binary(1)
    }

    /// `lo...hi`, the value of `in:`.
    fn parse_bounds(&mut self) -> R<ExprId> {
        let start = self.tok().start;
        let lo = self.parse_range_bound()?;
        if !self.is_p("...") {
            return self.unexpected("`...` between the bounds, as `in: 0...1`", None);
        }
        self.next();
        let hi = self.parse_range_bound()?;
        Ok(self.expr(start, ExprKind::Bounds { lo, hi }))
    }

    /// A bound of a ranged type: an expression that stops before `...`.
    pub fn parse_range_bound(&mut self) -> R<ExprId> {
        let was = std::mem::replace(&mut self.dots_ok, true);
        let r = self.parse_above_range();
        self.dots_ok = was;
        r
    }

    /// The level `..<` is parsed at by `for` itself.
    pub fn parse_above_range(&mut self) -> R<ExprId> {
        self.parse_binary(PREC_RANGE + 1)
    }

    fn is_comparison_or_is(&self, id: ExprId) -> bool {
        match self.ast[id].kind {
            ExprKind::Binary { op, .. } => op.is_comparison(),
            ExprKind::Is { .. } => true,
            _ => false,
        }
    }

    /// A binary level has no frame of its own: its operands' frames host the levels, and each
    /// operator is a link counted in `height`. Only `??`, which recurses on its right, nests.
    fn parse_binary(&mut self, min: u8) -> R<ExprId> {
        let p = self;
        {
            let (left, reached) = p.measure(|p| p.parse_pow());
            let mut left = left?;
            let mut height = reached;
            loop {
                let t = p.tok().clone();
                if p.brk(&t) {
                    return Ok(left);
                }
                if t.kind == Kind::Punct && t.text == ".." {
                    return p.fail(
                        BARE_RANGE,
                        "There is no `..` without `<`.".into(),
                        "Write `a ..< b` for a range that leaves the end out.",
                        t.start,
                        t.end,
                    );
                }
                if t.kind == Kind::Punct && t.text == "..." {
                    if p.dots_ok {
                        return Ok(left);
                    }
                    return p.fail(
                        STAGE2,
                        "`...` is not an expression.".into(),
                        "`...` only joins the bounds of a ranged type, `f64 in 0...1`; use `..<` in a for loop.",
                        t.start,
                        t.end,
                    );
                }
                let op = t.text;
                let prec = if t.kind == Kind::Punct || (t.kind == Kind::Kw && op == "is") {
                    binary_prec(op)
                } else {
                    0
                };
                if prec == 0 || prec < min {
                    return Ok(left);
                }
                if op == "..<" {
                    return p.fail(
                        RANGE_OUTSIDE_FOR,
                        "`..<` is a range only in a for loop.".into(),
                        "Write `for i in a ..< b { … }`.",
                        t.start,
                        t.end,
                    );
                }
                if prec == PREC_CMP && p.is_comparison_or_is(left) {
                    return p.fail(
                        NON_ASSOCIATIVE,
                        "Comparisons do not chain.".into(),
                        "Parenthesize one side, or join two comparisons with && .",
                        t.start,
                        t.end,
                    );
                }
                p.next();
                let start = p.expr_start(left);
                if op == "is" {
                    let pattern = p.parse_pattern()?;
                    height = p.link(height, p.depth + 2, start)?;
                    left = p.expr(start, ExprKind::Is { operand: left, pattern });
                    continue;
                }
                let Some(bop) = BinaryOp::from_text(op) else {
                    return Ok(left);
                };
                // The right operand sits one level below the new node; `??`'s frame already is that level.
                let coalesce = op == "??";
                let (right, reached) = p.measure(|p| {
                    if coalesce {
                        p.nested(|p| p.parse_binary(prec))
                    } else {
                        p.parse_binary(prec + 1)
                    }
                });
                let right = right?;
                height = p.link(height, if coalesce { reached } else { reached + 1 }, start)?;
                let (la, ra) = (p.is_arithmetic(left), p.is_arithmetic(right));
                left = p.expr(start, ExprKind::Binary { op: bop, left, right });
                if op == "??" && (la || ra) {
                    let span = p.ast[left].span;
                    p.error(
                        COALESCE_ARITHMETIC,
                        "`??` next to arithmetic needs parentheses.".into(),
                        "Write `(a ?? b) + c` or `a ?? (b + c)`.",
                        span.start,
                        span.end,
                        Vec::new(),
                    );
                }
            }
        }
    }

    /// `**` is right-associative and binds looser than the prefix operators.
    fn parse_pow(&mut self) -> R<ExprId> {
        let base = self.parse_prefix()?;
        let t = self.tok().clone();
        if !(t.kind == Kind::Punct && t.text == "**") || self.brk(&t) {
            return Ok(base);
        }
        let base_start = self.expr_start(base);
        if matches!(self.ast[base].kind, ExprKind::Unary { op: UnaryOp::Neg, .. }) {
            return self.fail(
                NEGATED_POWER,
                "A minus directly on a `**` base is unclear.".into(),
                "Write `-(2 ** 2)` or `(-2) ** 2`.",
                base_start,
                t.end,
            );
        }
        self.next();
        let right = self.nested(|p| p.parse_pow())?;
        Ok(self.expr(
            base_start,
            ExprKind::Binary {
                op: BinaryOp::Pow,
                left: base,
                right,
            },
        ))
    }

    fn parse_prefix(&mut self) -> R<ExprId> {
        self.nested(|p| {
            let t = p.tok().clone();
            if t.kind == Kind::Kw && t.text == "try" {
                p.next();
                let operand = p.parse_prefix()?;
                return Ok(p.expr(t.start, ExprKind::Try(operand)));
            }
            let op = match (t.kind, t.text) {
                (Kind::Punct, "-") => Some(UnaryOp::Neg),
                (Kind::Punct, "!") => Some(UnaryOp::Not),
                (Kind::Punct, "~") => Some(UnaryOp::BitNot),
                _ => None,
            };
            if let Some(op) = op {
                p.next();
                let n = p.tok().clone();
                if op == UnaryOp::Neg && (n.kind == Kind::Int || n.kind == Kind::Float) {
                    let after = p.peek(1);
                    let postfix = after.kind == Kind::Punct && matches!(after.text, "." | "?." | "[" | "(" | "**");
                    if !postfix {
                        p.next();
                        let (value, raw) = (-num(&n), format!("-{}", n.text));
                        let kind = if n.kind == Kind::Int {
                            ExprKind::Int { value, raw }
                        } else {
                            ExprKind::Float { value, raw }
                        };
                        return Ok(p.expr(t.start, kind));
                    }
                }
                let operand = p.parse_prefix()?;
                return Ok(p.expr(t.start, ExprKind::Unary { op, operand }));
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

    fn parse_postfix(&mut self) -> R<ExprId> {
        let (e, reached) = self.measure(|p| p.parse_primary());
        let mut e = e?;
        let mut height = reached;
        loop {
            let t = self.tok().clone();
            if t.kind != Kind::Punct {
                return Ok(e);
            }
            let text = t.text;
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
                let start = self.expr_start(e);
                height = self.link(height, 0, start)?;
                e = self.expr(
                    start,
                    ExprKind::Member {
                        object: e,
                        name: name.text.to_string(),
                        optional: text == "?.",
                    },
                );
                continue;
            }
            if self.brk(&t) {
                return Ok(e);
            }
            if text == "(" {
                self.next();
                let (args, reached) = self.measure(|p| p.parse_args());
                let args = args?;
                let start = self.expr_start(e);
                height = self.link(height, reached, start)?;
                e = self.expr(start, ExprKind::Call { callee: e, args });
                continue;
            }
            if text == "[" {
                self.next();
                let (parts, reached) = self.measure(|p| {
                    p.within(false, false, |p| {
                        let index = p.parse_expr()?;
                        let mut default = None;
                        if p.is_p(",") {
                            p.next();
                            if !(p.tok().kind == Kind::Ident && p.tok().text == "default" && p.is_p_at(":", 1)) {
                                return p.unexpected("`default:`", None);
                            }
                            p.next();
                            p.next();
                            default = Some(p.parse_expr()?);
                        }
                        Ok((index, default))
                    })
                });
                let (index, default) = parts?;
                self.expect_p("]")?;
                let start = self.expr_start(e);
                height = self.link(height, reached, start)?;
                e = self.expr(
                    start,
                    ExprKind::Index {
                        object: e,
                        index,
                        default,
                    },
                );
                continue;
            }
            return Ok(e);
        }
    }

    /// After the `(` of a call: arguments up to and including `)`.
    pub fn parse_args(&mut self) -> R<Vec<Arg>> {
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
                if matches!(t.kind, Kind::Ident | Kind::Kw) && p.is_p_at(":", 1) {
                    label = Some(t.text.to_string());
                    p.next();
                    p.next();
                    if p.is_p("&") {
                        let amp = p.tok().clone();
                        let next = p.peek(1).clone();
                        let place = if next.kind == Kind::Ident { next.text } else { "<place>" };
                        return p.fail(
                            UNEXPECTED,
                            format!(
                                "Unexpected `&` after the label `{}:`; `&` marks an `inout` argument only at the start of an argument.",
                                t.text
                            ),
                            &format!("An `inout` argument takes no label: write `&{place}` alone, as in `<f>(&{place})`."),
                            amp.start,
                            amp.end,
                        );
                    }
                }
                // The argument is a tree level between the call and its value.
                let value = if label.as_deref() == Some("in") {
                    p.nested(|p| p.parse_bounds())?
                } else {
                    p.nested(|p| p.parse_expr())?
                };
                args.push(Arg {
                    span: p.span_from(start),
                    label,
                    inout,
                    value,
                });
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
        self.closer_offset()
            .is_some_and(|k| self.is_p_at("=>", k + 1) || self.is_p_at("->", k + 1))
    }

    fn parse_lambda(&mut self) -> R<ExprId> {
        let start = self.next().start;
        let mut params = Vec::new();
        self.within(false, false, |p| {
            while !p.is_p(")") {
                let t = p.expect_ident("a parameter name")?;
                let mut param_type = None;
                if p.is_p(":") {
                    p.next();
                    // The parameter is a tree level between the lambda and its type.
                    param_type = Some(p.nested(|p| p.parse_type())?);
                }
                params.push(LambdaParam {
                    span: p.span_from(t.start),
                    name: t.text.to_string(),
                    param_type,
                });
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
        let body = if self.is_p("{") {
            Body::Block(self.parse_block()?)
        } else {
            Body::Expr(self.parse_expr()?)
        };
        Ok(self.expr(start, ExprKind::Lambda { params, ret, body }))
    }

    fn parse_string(&mut self, t: &Token<'_>) -> R<ExprId> {
        self.next();
        let mut parts: Vec<StringPart> = Vec::new();
        if let Some(src_parts) = &t.parts {
            for part in src_parts.iter() {
                if !part.is_expr {
                    parts.push(StringPart::Text {
                        span: Span::new(part.start, part.end),
                        value: part.value.clone(),
                    });
                    continue;
                }
                let src = self.src;
                let sub = lex(src, part.start, part.end);
                self.diags.extend(sub.diagnostics);
                if sub.tokens[0].kind == Kind::Eof {
                    return self.fail(
                        UNEXPECTED,
                        "An interpolation is empty.".into(),
                        "Put an expression between the braces, or write \\{ for a brace.",
                        part.open,
                        part.close + 1,
                    );
                }
                // Parse the interpolation with this parser's cursor swapped for a fresh one.
                let first_start = sub.tokens[0].start;
                let saved_tokens = self.swap_tokens(sub.tokens);
                let (si, ss, sa, sl) = (self.i, self.sig, self.arm, self.last_end);
                self.i = 0;
                self.sig = false;
                self.arm = false;
                self.last_end = first_start;
                // The interpolation is a tree level between the string and its expression.
                let r = self.nested(|p| p.parse_interp_expr());
                self.restore_tokens(saved_tokens);
                self.i = si;
                self.sig = ss;
                self.arm = sa;
                self.last_end = sl;
                let expr = r?;
                parts.push(StringPart::Interp {
                    span: Span::new(part.open, part.close + 1),
                    expr,
                    format: part.format.clone(),
                });
            }
        }
        Ok(self.expr_to(t.start, t.end, ExprKind::String(parts)))
    }

    fn parse_interp_expr(&mut self) -> R<ExprId> {
        let expr = self.parse_expr()?;
        if self.tok().kind != Kind::Eof {
            return self.unexpected("`}` to end the interpolation", None);
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> R<ExprId> {
        let t = self.tok().clone();
        let start = t.start;
        match t.kind {
            Kind::Int => {
                self.next();
                Ok(self.expr(
                    start,
                    ExprKind::Int {
                        value: num(&t),
                        raw: t.text.to_string(),
                    },
                ))
            }
            Kind::Float => {
                self.next();
                Ok(self.expr(
                    start,
                    ExprKind::Float {
                        value: num(&t),
                        raw: t.text.to_string(),
                    },
                ))
            }
            Kind::Char => {
                self.next();
                Ok(self.expr(start, ExprKind::Char(char_value(&t))))
            }
            Kind::Str => self.parse_string(&t),
            Kind::Ident => {
                if t.text == "_" {
                    return self.fail(
                        UNEXPECTED,
                        "`_` is the wildcard, not a value.".into(),
                        "Name the value, or leave it out.",
                        t.start,
                        t.end,
                    );
                }
                if t.text == "Set" && self.is_p_at("<", 1) {
                    return self.parse_collection();
                }
                self.next();
                Ok(self.expr(start, ExprKind::Ident(t.text.to_string())))
            }
            Kind::Kw => self.parse_keyword_primary(&t),
            Kind::Punct => self.parse_punct_primary(&t),
            Kind::Eof => self.unexpected("an expression", None),
        }
    }

    fn parse_keyword_primary(&mut self, t: &Token<'_>) -> R<ExprId> {
        let start = t.start;
        match t.text {
            "true" | "false" => {
                self.next();
                Ok(self.expr(start, ExprKind::Bool(t.text == "true")))
            }
            "none" => {
                self.next();
                Ok(self.expr(start, ExprKind::None))
            }
            "core" => {
                self.next();
                Ok(self.expr(start, ExprKind::Ident("core".into())))
            }
            "fail" => {
                self.next();
                self.expect_p("(")?;
                let arg = self.within(false, false, |p| p.parse_expr())?;
                self.expect_p(")")?;
                Ok(self.expr(start, ExprKind::Fail(arg)))
            }
            "if" => self.parse_if_expr(),
            "match" => {
                self.next();
                let subject = self.parse_expr()?;
                let arms = self.parse_match_body(true)?;
                Ok(self.expr(start, ExprKind::MatchExpr { subject, arms }))
            }
            _ => self.unexpected("an expression", None),
        }
    }

    fn parse_punct_primary(&mut self, t: &Token<'_>) -> R<ExprId> {
        let start = t.start;
        match t.text {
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
                    return Ok(self.expr(start, ExprKind::AnonRecord(args)));
                }
                let name = self.expect_name("a case or member name after `.`")?;
                let mut args = None;
                if self.is_p("(") && !self.brk_here() {
                    self.next();
                    args = Some(self.parse_args()?);
                }
                Ok(self.expr(
                    start,
                    ExprKind::Dot {
                        name: name.text.to_string(),
                        args,
                    },
                ))
            }
            "..." => self.fail(
                STAGE2,
                "`...` is not an expression.".into(),
                "`...` only joins the bounds of a ranged type, `f64 in 0...1`.",
                t.start,
                t.end,
            ),
            _ => self.unexpected("an expression", None),
        }
    }

    fn parse_paren(&mut self) -> R<ExprId> {
        let start = self.next().start;
        let r = self.within(false, false, |p| {
            if p.is_p(")") {
                let end = p.tok().end;
                return p.fail(
                    UNEXPECTED,
                    "`()` is not a value.".into(),
                    "Leave it out; a function that returns nothing returns no value.",
                    start,
                    end,
                );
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
            Paren::Many(items) => self.expr(start, ExprKind::Tuple(items)),
            Paren::One(first) => self.expr(start, ExprKind::Paren(first)),
        })
    }

    /// `[T]()`: a `]` followed by `()`.
    fn is_collection_ahead(&self) -> bool {
        self.closer_offset()
            .is_some_and(|k| self.is_p_at("(", k + 1) && self.is_p_at(")", k + 2))
    }

    /// An empty-collection constructor: `[T]()`, `[K: V]()`, `Set<T>()`.
    fn parse_collection(&mut self) -> R<ExprId> {
        let start = self.tok().start;
        let collection_type = self.parse_type()?;
        self.expect_p("(")?;
        self.expect_p(")")?;
        Ok(self.expr(start, ExprKind::Collection(collection_type)))
    }

    fn parse_list_or_map(&mut self) -> R<ExprId> {
        let start = self.next().start;
        let (items, entries) = self.within(false, false, |p| {
            let mut items: Vec<ExprId> = Vec::new();
            let mut entries: Vec<(ExprId, ExprId)> = Vec::new();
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
        if entries.is_empty() {
            Ok(self.expr(start, ExprKind::List(items)))
        } else {
            Ok(self.expr(start, ExprKind::Map(entries)))
        }
    }

    /// `if` as an expression: one expression per branch, and an else.
    fn parse_if_expr(&mut self) -> R<ExprId> {
        let start = self.next().start;
        self.refuse_if_let(start)?;
        let cond = self.parse_expr()?;
        let then = self.parse_branch()?;
        if !self.is_kw("else") {
            let t = self.tok().clone();
            return self.fail(
                UNEXPECTED,
                "An if expression needs its else.".into(),
                "Write `if c { a } else { b }`.",
                t.start,
                t.end,
            );
        }
        self.check_else();
        self.next();
        let otherwise = if self.is_kw("if") {
            self.nested(|p| p.parse_if_expr())?
        } else {
            self.parse_branch()?
        };
        Ok(self.expr(start, ExprKind::IfExpr { cond, then, otherwise }))
    }

    fn parse_branch(&mut self) -> R<ExprId> {
        self.expect_p("{")?;
        let e = self.within(false, false, |p| p.parse_expr())?;
        self.expect_p("}")?;
        Ok(e)
    }

    /// `else` must follow `}` on the same line.
    pub fn check_else(&mut self) {
        let t = self.tok().clone();
        if t.nl {
            self.error(
                ELSE_NEWLINE,
                "`else` must follow `}` on the same line.".into(),
                "Write `} else {` on one line.",
                t.start,
                t.end,
                Vec::new(),
            );
        }
    }
}
