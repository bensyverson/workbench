//! Blocks, statements, `match` bodies and patterns.

use crate::ast::*;
use crate::codes::*;
use crate::core::*;
use crate::lexer::{Kind, Token, Val};
use wb_base::Edit;

/// Operators that cannot start a statement: a line starting with one is a refused continuation.
fn is_leading_operator(op: &str) -> bool {
    matches!(
        op,
        "&&" | "||"
            | "+"
            | "*"
            | "/"
            | "%"
            | "|"
            | "^"
            | "??"
            | "=="
            | "!="
            | "<="
            | ">="
            | "**"
            | "<<"
            | ">>"
            | "+%"
            | "-%"
            | "*%"
            | "+|"
            | "-|"
    )
}

/// The tip for a refused leading operator, written with the author's own lines: the previous line
/// ends with the operator and the operand moves to the line after it.
fn leading_operator_tip(src: &str, start: usize, end: usize, op: &str) -> String {
    let before = &src[..start];
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let prev = before[..line_start].trim_end().rsplit('\n').next().unwrap_or("").trim();
    let rest_end = src[end..].find('\n').map_or(src.len(), |i| end + i);
    let rest = src[end..rest_end].trim();
    // Quoting is only right when the operator opens its line and the line before is code that continues: a comment
    // would swallow the operator, and `;` ends a statement.
    let first_on_line = before[line_start..].trim().is_empty();
    if !first_on_line || prev.is_empty() || rest.is_empty() || prev.contains("//") || prev.ends_with(';') {
        return format!("End the previous line with `{op}` and continue the expression on this line.");
    }
    format!(
        "End the previous line with the operator: `{prev} {op}`, then start the next line with the operand: `{rest}`."
    )
}

impl Parser<'_> {
    /// A block is a tree level of its own, so it counts toward the depth cap.
    pub fn parse_block(&mut self) -> R<BlockId> {
        self.nested(Self::block)
    }

    fn block(&mut self) -> R<BlockId> {
        let start = self.expect_p("{")?.start;
        let mut stmts: Vec<StmtId> = Vec::new();
        self.within(true, false, |p| {
            while !p.is_p("}") && p.tok().kind != Kind::Eof {
                let before = p.i;
                let saved = p.save();
                // The statement is kept even when its ending is refused, as in the JS parser.
                let r = p.parse_statement().and_then(|s| {
                    stmts.push(s);
                    p.end_of_statement()
                });
                if let Err(Bail) = r {
                    p.restore(saved);
                    p.skip_line(before);
                    if p.i == before {
                        p.next();
                    }
                }
            }
            Ok(())
        })?;
        self.expect_p("}")?;
        Ok(self.ast.add_block(Block {
            span: self.span_from(start),
            stmts,
        }))
    }

    /// A statement ends at a newline, a `}` or the end.
    fn end_of_statement(&mut self) -> R<()> {
        let t = self.tok().clone();
        if t.kind == Kind::Punct && t.text == ";" {
            self.error(
                SEMICOLON,
                "Bench has no semicolons.".into(),
                "Delete the `;`; a newline ends a statement.",
                t.start,
                t.end,
                vec![Edit {
                    range: wb_base::Span::new(t.start, t.end),
                    text: String::new(),
                }],
            );
            self.next();
            return Ok(());
        }
        if t.nl || t.kind == Kind::Eof || (t.kind == Kind::Punct && t.text == "}") {
            return Ok(());
        }
        if t.kind == Kind::Kw && t.text == "catch" {
            return self.refuse(
                &t,
                "`catch` does not exist.".into(),
                "A failure is passed up with `try <call>`, or handled with `match <call> { .ok(v) => … .failed(e) => … }`.",
            );
        }
        // `and` and `or` are not Bench's: an author who writes one meant a logic operator.
        let tip = if t.kind == Kind::Ident && matches!(t.text, "and" | "or") {
            "Bench's logic operators are `&&` and `||`."
        } else {
            "Start the next statement on a new line; a comma only separates patterns in a match arm."
        };
        self.unexpected("the end of the line", Some(tip))
    }

    fn refuse<T>(&mut self, t: &Token, message: String, tip: &str) -> R<T> {
        self.fail(REFUSED_WORD, message, tip, t.start, t.end)
    }

    pub fn parse_statement(&mut self) -> R<StmtId> {
        self.nested(|p| {
            let t = p.tok().clone();
            if t.kind == Kind::Kw {
                match t.text {
                    "let" | "var" => return p.parse_let(),
                    "if" => return p.parse_if(),
                    "match" => return p.parse_match(),
                    "for" => return p.parse_for(),
                    "while" => {
                        p.next();
                        let cond = p.parse_expr()?;
                        let body = p.parse_block()?;
                        return Ok(p.stmt(t.start, StmtKind::While { cond, body }));
                    }
                    "break" => {
                        p.next();
                        return Ok(p.stmt(t.start, StmtKind::Break));
                    }
                    "continue" => {
                        p.next();
                        return Ok(p.stmt(t.start, StmtKind::Continue));
                    }
                    "return" => return p.parse_return(),
                    "throw" => {
                        return p.refuse(
                            &t,
                            "`throw` does not exist.".into(),
                            "Return the failure with `fail(<message>)`, in a function marked `fails`.",
                        );
                    }
                    "catch" | "do" => {
                        return p.refuse(
                            &t,
                            format!("`{}` does not exist.", t.text),
                            "Pass a failure up with `try <call>`, or handle it with `match <call> { .ok(v) => … .failed(e) => … }`.",
                        );
                    }
                    "guard" => {
                        return p.refuse(
                            &t,
                            "`guard` does not exist.".into(),
                            "Test with `if <x> == none { return … }`; after it `<x>` is plain.",
                        );
                    }
                    "else" => {
                        return p.fail(
                            ELSE_NEWLINE,
                            "`else` must follow `}` on the same line.".into(),
                            "Write `} else {` on one line.",
                            t.start,
                            t.end,
                        );
                    }
                    _ => {}
                }
            }
            if t.kind == Kind::Punct && is_leading_operator(t.text) {
                let tip = leading_operator_tip(p.src, t.start, t.end, t.text);
                return p.fail(
                    LEADING_OPERATOR,
                    format!("A line cannot start with `{}`.", t.text),
                    &tip,
                    t.start,
                    t.end,
                );
            }
            let expr = p.parse_expr()?;
            let op = p.tok().clone();
            if op.kind == Kind::Punct
                && !p.brk(&op)
                && let Some(aop) = AssignOp::from_text(op.text)
            {
                p.next();
                let value = p.parse_expr()?;
                let start = p.expr_start(expr);
                return Ok(p.stmt(start, StmtKind::Assign { op: aop, target: expr, value }));
            }
            let start = p.expr_start(expr);
            Ok(p.stmt(start, StmtKind::Expr(expr)))
        })
    }

    fn parse_binding(&mut self) -> R<BindingPattern> {
        let t = self.tok().clone();
        if t.kind == Kind::Ident {
            self.next();
            return Ok(BindingPattern::Name(Binding {
                span: self.span_from(t.start),
                name: t.text.to_string(),
            }));
        }
        if self.is_p("(") {
            self.next();
            let mut items: Vec<Binding> = Vec::new();
            self.within(false, false, |p| {
                while !p.is_p(")") {
                    let n = p.expect_ident("a name or `_`")?;
                    items.push(Binding {
                        span: p.span_from(n.start),
                        name: n.text.to_string(),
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
            return Ok(BindingPattern::Tuple {
                span: self.span_from(t.start),
                items,
            });
        }
        self.unexpected("a name, `_` or a tuple of names", None)
    }

    fn parse_let(&mut self) -> R<StmtId> {
        let kw = self.next();
        let pattern = self.parse_binding()?;
        let mut decl_type = None;
        if self.is_p(":") {
            self.next();
            decl_type = Some(self.parse_type()?);
        }
        let mut value = None;
        if self.is_p("=") && !self.brk_here() {
            self.next();
            value = Some(self.parse_expr()?);
        }
        Ok(self.stmt(
            kw.start,
            StmtKind::Let {
                mutable: kw.text == "var",
                pattern,
                decl_type,
                value,
            },
        ))
    }

    fn parse_return(&mut self) -> R<StmtId> {
        let kw = self.next();
        let t = self.tok().clone();
        let none = t.nl || t.kind == Kind::Eof || (t.kind == Kind::Punct && matches!(t.text, "}" | ")" | ";"));
        let value = if none { None } else { Some(self.parse_expr()?) };
        Ok(self.stmt(kw.start, StmtKind::Return(value)))
    }

    fn parse_if(&mut self) -> R<StmtId> {
        let kw = self.next();
        self.refuse_if_let(kw.start)?;
        let cond = self.parse_expr()?;
        let then = self.parse_block()?;
        let mut otherwise = None;
        if self.is_kw("else") {
            self.check_else();
            self.next();
            otherwise = Some(if self.is_kw("if") {
                Else::If(self.nested(|p| p.parse_if())?)
            } else {
                Else::Block(self.parse_block()?)
            });
        }
        Ok(self.stmt(kw.start, StmtKind::If { cond, then, otherwise }))
    }

    /// `if let`, refused alike in a statement and an expression. `start` is the `if`'s.
    pub(crate) fn refuse_if_let(&mut self, start: usize) -> R<()> {
        if !self.is_kw("let") {
            return Ok(());
        }
        let end = self.tok().end;
        self.fail(
            REFUSED_WORD,
            "`if let` does not exist.".into(),
            "Test the optional, then use it: `if <x> != none { … }`; inside, `<x>` is plain.",
            start,
            end,
        )
    }

    fn parse_match(&mut self) -> R<StmtId> {
        let kw = self.next();
        let subject = self.parse_expr()?;
        let arms = self.parse_match_body(false)?;
        Ok(self.stmt(kw.start, StmtKind::Match { subject, arms }))
    }

    fn parse_for(&mut self) -> R<StmtId> {
        let kw = self.next();
        let binding = self.parse_binding()?;
        self.expect_kw("in")?;
        let mut iter = self.parse_above_range()?;
        if self.is_p("..<") {
            let start = self.expr_start(iter);
            self.next();
            let end = self.parse_above_range()?;
            iter = self.expr(start, ExprKind::Range { start: iter, end });
        }
        let body = self.parse_block()?;
        Ok(self.stmt(kw.start, StmtKind::For { binding, iter, body }))
    }

    /// The `{ arms }` of a match. In an expression an arm is an expression; in a statement it may be a block.
    pub fn parse_match_body(&mut self, is_expr: bool) -> R<Vec<MatchArm>> {
        self.expect_p("{")?;
        let mut arms: Vec<MatchArm> = Vec::new();
        self.within(true, true, |p| {
            while !p.is_p("}") && p.tok().kind != Kind::Eof {
                // An arm is a tree level of its own, between the match and its body.
                arms.push(p.nested(|p| p.parse_arm(is_expr))?);
                let t = p.tok();
                if !(t.nl || (t.kind == Kind::Punct && t.text == "}") || t.kind == Kind::Eof) {
                    return p.unexpected(
                        "a new line",
                        Some("Match arms are separated by newlines, never commas; a comma only separates the patterns of one arm."),
                    );
                }
            }
            Ok(())
        })?;
        self.expect_p("}")?;
        Ok(arms)
    }

    fn parse_arm(&mut self, is_expr: bool) -> R<MatchArm> {
        let start = self.tok().start;
        let mut patterns = vec![self.parse_pattern()?];
        while self.is_p(",") {
            self.next();
            patterns.push(self.parse_pattern()?);
        }
        if self.is_kw("if") {
            let t = self.tok().clone();
            return self.fail(
                BAD_PATTERN,
                "A match arm has no guard.".into(),
                "Test inside the arm: `.a(x) => if x > 0 { … } else { … }`, or in its block.",
                t.start,
                t.end,
            );
        }
        self.expect_p("=>")?;
        if self.is_kw("return") {
            let t = self.tok().clone();
            let tip = if is_expr {
                "An arm of a match expression is a value; `return` the whole match, or use a match statement with `=> { return <value> }`."
            } else {
                "An arm that returns is a block: write `=> { return <value> }`."
            };
            return self.fail(
                UNEXPECTED,
                "An arm that is a `return` needs a block.".into(),
                tip,
                t.start,
                t.end,
            );
        }
        if self.is_p("{") {
            if is_expr {
                let t = self.tok().clone();
                return self.fail(
                    UNEXPECTED,
                    "An arm of a match expression is an expression, not a block.".into(),
                    "Write one expression, or use a match statement.",
                    t.start,
                    t.end,
                );
            }
            let body = Body::Block(self.parse_block()?);
            return Ok(MatchArm {
                span: self.span_from(start),
                patterns,
                body,
            });
        }
        let expr = self.parse_expr()?;
        // In a statement `match`, an arm may also be one assignment, `.a(k) => out[k] = 1`; it is
        // kept as a block of that one statement.
        let op = self.tok().clone();
        if !is_expr
            && op.kind == Kind::Punct
            && !self.brk(&op)
            && let Some(aop) = AssignOp::from_text(op.text)
        {
            self.next();
            let value = self.parse_expr()?;
            let first = self.expr_start(expr);
            let stmt = self.stmt(
                first,
                StmtKind::Assign {
                    op: aop,
                    target: expr,
                    value,
                },
            );
            let span = self.span_from(first);
            let block = self.ast.add_block(Block {
                span,
                stmts: vec![stmt],
            });
            return Ok(MatchArm {
                span: self.span_from(start),
                patterns,
                body: Body::Block(block),
            });
        }
        let body = Body::Expr(expr);
        Ok(MatchArm {
            span: self.span_from(start),
            patterns,
            body,
        })
    }

    fn bad_pattern<T>(&mut self, what: &str) -> R<T> {
        let t = self.tok().clone();
        self.fail(
            BAD_PATTERN,
            format!("{what} is not a pattern."),
            "A pattern is `.case(binders)`, `Enum.member`, an int, Char or string literal, or `_`; patterns do not nest.",
            t.start,
            t.end,
        )
    }

    pub fn parse_pattern(&mut self) -> R<PatternId> {
        let t = self.tok().clone();
        let start = t.start;
        if t.kind == Kind::Ident && t.text == "_" {
            self.next();
            return Ok(self.pattern(start, PatternKind::Wildcard));
        }
        if t.kind == Kind::Punct && t.text == "." {
            self.next();
            return self.finish_case(start, None);
        }
        if t.kind == Kind::Ident && self.is_p_at(".", 1) {
            let mut qualifier = t.text.to_string();
            self.next();
            while self.is_p(".") && self.peek(1).kind == Kind::Ident && self.is_p_at(".", 2) {
                self.next();
                qualifier.push('.');
                qualifier.push_str(self.next().text);
            }
            self.next();
            return self.finish_case(start, Some(qualifier));
        }
        if let Some(lit) = self.literal_pattern()? {
            if self.is_p("..<") || self.is_p("...") || self.is_p("..") {
                return self.bad_pattern("A range");
            }
            return Ok(lit);
        }
        if t.kind == Kind::Punct && t.text == "(" {
            return self.bad_pattern("A tuple pattern");
        }
        let what = match t.kind {
            Kind::Ident => format!("A bare name `{}`", t.text),
            Kind::Eof => "The end of the file".to_string(),
            _ => format!("`{}`", t.text),
        };
        self.bad_pattern(&what)
    }

    /// An `Int`, `Char` or plain `String` literal, or `-` and an `Int`; `None` (nothing consumed) for anything else.
    fn literal_pattern(&mut self) -> R<Option<PatternId>> {
        let t = self.tok().clone();
        let start = t.start;
        let num = |t: &Token| if let Val::Num(n) = t.value { n } else { 0.0 };
        let value = match t.kind {
            Kind::Int => {
                self.next();
                self.expr(
                    start,
                    ExprKind::Int {
                        value: num(&t),
                        raw: t.text.to_string(),
                    },
                )
            }
            Kind::Char => {
                self.next();
                let c = if let Val::Char(c) = t.value { c } else { None };
                self.expr(start, ExprKind::Char(c))
            }
            Kind::Str => {
                self.next();
                let parts = t.parts.clone().unwrap_or_default();
                if parts.iter().any(|x| x.is_expr) {
                    return self.fail(
                        BAD_PATTERN,
                        "A string pattern has no interpolation.".into(),
                        "Write a plain string literal.",
                        t.start,
                        t.end,
                    );
                }
                let texts = parts
                    .iter()
                    .map(|x| StringPart::Text {
                        span: wb_base::Span::new(x.start, x.end),
                        value: x.value.clone(),
                    })
                    .collect();
                self.expr_to(t.start, t.end, ExprKind::String(texts))
            }
            Kind::Punct if t.text == "-" && self.peek(1).kind == Kind::Int => {
                self.next();
                let n = self.next();
                self.expr(
                    start,
                    ExprKind::Int {
                        value: -num(&n),
                        raw: format!("-{}", n.text),
                    },
                )
            }
            _ => return Ok(None),
        };
        Ok(Some(self.pattern(start, PatternKind::Literal(value))))
    }

    /// After the `.` of a case pattern.
    fn finish_case(&mut self, start: usize, qualifier: Option<String>) -> R<PatternId> {
        let name = self.expect_name("a case name after `.`")?;
        let mut binders = None;
        if self.is_p("(") {
            self.next();
            let mut list: Vec<Binder> = Vec::new();
            self.within(false, false, |p| {
                while !p.is_p(")") {
                    let b = p.tok().clone();
                    if b.kind != Kind::Ident {
                        let what = if p.is_p(".") {
                            "A nested pattern".to_string()
                        } else {
                            format!("`{}`", b.text)
                        };
                        return p.bad_pattern(&what);
                    }
                    p.next();
                    let mut local = b.text.to_string();
                    if p.is_p(":") {
                        p.next();
                        if p.tok().kind != Kind::Ident {
                            let what = if p.is_p(".") {
                                "A nested pattern".to_string()
                            } else {
                                format!("`{}`", p.tok().text)
                            };
                            return p.bad_pattern(&what);
                        }
                        local = p.next().text.to_string();
                    }
                    list.push(Binder {
                        span: p.span_from(b.start),
                        field: b.text.to_string(),
                        local,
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
            binders = Some(list);
        }
        Ok(self.pattern(
            start,
            PatternKind::Case {
                qualifier,
                name: name.text.to_string(),
                binders,
            },
        ))
    }
}
