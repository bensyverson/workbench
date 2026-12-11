//! Expressions.

use super::doc::{Doc, concat, group, indent, text};
use super::{Fmt, Style};
use crate::ast::*;
use crate::lexer::TokenKind;

impl Fmt<'_> {
    fn raw(&self, span: wb_base::Span) -> String {
        self.src[span.start..span.end].to_string()
    }

    pub(super) fn expr(&mut self, id: ExprId) -> Doc {
        let ast = self.ast;
        let e = &ast[id];
        match &e.kind {
            ExprKind::Int { raw, .. } | ExprKind::Float { raw, .. } => text(raw.clone()),
            ExprKind::String(_) | ExprKind::Char(_) => text(self.raw(e.span)),
            ExprKind::Bool(b) => text(if *b { "true" } else { "false" }),
            ExprKind::None => text("none"),
            ExprKind::Ident(n) => text(n.clone()),
            ExprKind::Dot { name, args } => {
                let head = text(format!(".{name}"));
                match args {
                    None => head,
                    Some(a) => concat(vec![head, self.args(a, e.span.end)]),
                }
            }
            ExprKind::AnonRecord(a) => concat(vec![text("."), self.args(a, e.span.end)]),
            ExprKind::List(items) => self.exprs_list(("[", "]"), false, items, e.span.end),
            ExprKind::Map(entries) => self.list(
                ("[", "]"),
                false,
                Style::Plain,
                false,
                entries,
                |(k, v)| (ast[*k].span.start, ast[*v].span.end),
                |f, (k, v)| concat(vec![f.expr(*k), text(": "), f.expr(*v)]),
                e.span.end,
            ),
            ExprKind::Collection(t) => text(format!("{}()", self.ty(*t))),
            ExprKind::Tuple(items) => self.exprs_list(("(", ")"), items.len() == 1, items, e.span.end),
            ExprKind::Paren(inner) => concat(vec![text("("), self.expr(*inner), text(")")]),
            ExprKind::Lambda { params, ret, body } => {
                let ps: Vec<String> = params
                    .iter()
                    .map(|p| match p.param_type {
                        Some(t) => format!("{}: {}", p.name, self.ty(t)),
                        None => p.name.clone(),
                    })
                    .collect();
                let mut out = vec![text(format!("({})", ps.join(", ")))];
                if let Some(r) = ret {
                    out.push(text(format!(" -> {}", self.ty(*r))));
                }
                out.push(text(" => "));
                out.push(match body {
                    Body::Expr(x) => self.expr(*x),
                    Body::Block(b) => self.block(*b),
                });
                concat(out)
            }
            ExprKind::Unary { op, operand } => {
                let space = *op == UnaryOp::Neg && self.starts_with_minus(*operand);
                concat(vec![
                    text(op.as_str()),
                    text(if space { " " } else { "" }),
                    self.expr(*operand),
                ])
            }
            ExprKind::Try(x) => concat(vec![text("try "), self.expr(*x)]),
            ExprKind::Binary { op, left, right } => {
                let l = self.expr(*left);
                let r = self.expr(*right);
                concat(vec![l, text(format!(" {} ", op.as_str())), r])
            }
            ExprKind::Is { operand, pattern } => concat(vec![
                self.expr(*operand),
                text(format!(" is {}", self.pattern(*pattern))),
            ]),
            ExprKind::Member { object, name, optional } => concat(vec![
                self.expr(*object),
                text(format!("{}{name}", if *optional { "?." } else { "." })),
            ]),
            ExprKind::Call { callee, args } => {
                if let Some(d) = self.chain(id) {
                    return d;
                }
                let c = self.expr(*callee);
                concat(vec![c, self.args(args, e.span.end)])
            }
            ExprKind::Index { object, index, default } => {
                let mut out = vec![self.expr(*object), text("["), self.expr(*index)];
                if let Some(d) = default {
                    out.push(text(", default: "));
                    out.push(self.expr(*d));
                }
                out.push(text("]"));
                concat(out)
            }
            ExprKind::Fail(x) => concat(vec![text("fail("), self.expr(*x), text(")")]),
            ExprKind::IfExpr { .. } => self.if_expr(id),
            ExprKind::MatchExpr { subject, arms } => {
                let s = self.expr(*subject);
                let a = self.arms(arms, e.span.end);
                concat(vec![text("match "), s, text(" "), a])
            }
            ExprKind::Range { start, end } => concat(vec![self.expr(*start), text(" ..< "), self.expr(*end)]),
            ExprKind::Bounds { lo, hi } => concat(vec![self.expr(*lo), text("..."), self.expr(*hi)]),
        }
    }

    /// A builder chain: the head call with the `.step(args)` calls stacked on it, each step a
    /// call whose callee is a `.name` (or `?.name`) access on a call. One line when it fits, else
    /// the head keeps the first line and each step a line of its own, one indent deeper; the
    /// grammar continues a statement at a line starting with `.` or `?.` ([lines.statements]), so
    /// the broken form parses back to the same tree. A comment written between two steps keeps its
    /// place between them, which breaks the chain (a `//` runs to the line's end).
    fn chain(&mut self, id: ExprId) -> Option<Doc> {
        let ast = self.ast;
        // Peel the spine, outermost step first: a step needs a call under it, so `a.b()` is the
        // head of `a.b().c()`, not a step of it.
        let mut steps: Vec<(&str, bool, &[Arg], usize)> = Vec::new();
        let mut cur = id;
        while let ExprKind::Call { callee, args } = &ast[cur].kind {
            let ExprKind::Member { object, name, optional } = &ast[*callee].kind else {
                break;
            };
            if !matches!(ast[*object].kind, ExprKind::Call { .. }) {
                break;
            }
            steps.push((name.as_str(), *optional, args.as_slice(), ast[cur].span.end));
            cur = *object;
        }
        if steps.is_empty() {
            return None;
        }
        steps.reverse();
        // Where each step's `.` stands: a postfix node's span starts at the head, so a step's own
        // span does not say; the separators are the `.` and `?.` tokens at depth 0 of the chain,
        // after the head's own separators (`a.b().c()`: the head `a.b()` has one).
        let head = cur;
        let head_end = ast[head].span.end;
        let mut seps: Vec<usize> = Vec::new();
        let mut depth = 0usize;
        let first = self.tokens.partition_point(|t| t.start < ast[head].span.start);
        for t in &self.tokens[first..] {
            if t.end > ast[id].span.end {
                break;
            }
            if matches!(t.kind, TokenKind::Comment | TokenKind::DocComment) {
                continue;
            }
            match &self.src[t.start..t.end] {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                "." | "?." if depth == 0 => seps.push(t.start),
                _ => {}
            }
        }
        let head_seps = seps.iter().filter(|s| **s < head_end).count();
        let mut parts = vec![self.expr(head)];
        let mut forced = false;
        for (j, (name, optional, args, end)) in steps.into_iter().enumerate() {
            let mut inner = vec![Doc::SoftLine];
            // The comments written between the previous step and this step's `.`; the step's own
            // argument list takes only what stands inside its parentheses.
            if let Some(&sep) = seps.get(head_seps + j) {
                while let Some(c) = self.take_before(sep) {
                    inner.push(text(c.text.clone()));
                    inner.push(Doc::HardLine);
                    forced = true;
                }
            }
            let mut step = text(if optional {
                format!("?.{name}")
            } else {
                format!(".{name}")
            });
            step = concat(vec![step, self.args(args, end)]);
            inner.push(step);
            parts.push(indent(concat(inner)));
        }
        Some(if forced {
            Doc::Group(Box::new(concat(parts)), true)
        } else {
            group(concat(parts))
        })
    }

    /// Whether the expression is a call or a literal that has brackets to break at.
    fn has_brackets(&self, id: ExprId) -> bool {
        matches!(
            self.ast[id].kind,
            ExprKind::Call { .. }
                | ExprKind::List(_)
                | ExprKind::Map(_)
                | ExprKind::AnonRecord(_)
                | ExprKind::Dot { args: Some(_), .. }
        )
    }

    /// Whether printing the expression starts with a `-`, which a prefix `-` must not touch.
    fn starts_with_minus(&self, id: ExprId) -> bool {
        match &self.ast[id].kind {
            ExprKind::Int { raw, .. } | ExprKind::Float { raw, .. } => raw.starts_with('-'),
            ExprKind::Unary { op, .. } => *op == UnaryOp::Neg,
            _ => false,
        }
    }

    fn exprs_list(&mut self, brackets: (&str, &str), always_comma: bool, items: &[ExprId], limit: usize) -> Doc {
        let ast = self.ast;
        self.list(
            brackets,
            false,
            Style::Plain,
            always_comma,
            items,
            |x| (ast[*x].span.start, ast[*x].span.end),
            |f, x| f.expr(*x),
            limit,
        )
    }

    /// The arguments of a call, `(a, label: b, &c)`.
    pub(super) fn args(&mut self, args: &[Arg], limit: usize) -> Doc {
        let hug = args.len() == 1 && self.has_brackets(args[0].value);
        self.list(
            ("(", ")"),
            false,
            if hug { Style::Hug } else { Style::Plain },
            false,
            args,
            |a| (a.span.start, a.span.end),
            |f, a| {
                let mut out = Vec::new();
                if a.inout {
                    out.push(text("&"));
                }
                if let Some(l) = &a.label {
                    out.push(text(format!("{l}: ")));
                }
                out.push(f.expr(a.value));
                concat(out)
            },
            limit,
        )
    }

    /// `if c { a } else { b }`, one group for the whole `else if` chain: on one line when it
    /// fits, else each branch on lines of its own.
    fn if_expr(&mut self, id: ExprId) -> Doc {
        let ast = self.ast;
        let mut out = Vec::new();
        let mut cur = id;
        while let ExprKind::IfExpr { cond, then, otherwise } = &ast[cur].kind {
            out.push(text("if "));
            out.push(self.expr(*cond));
            out.push(text(" {"));
            out.push(indent(concat(vec![Doc::Line, self.expr(*then)])));
            out.push(Doc::Line);
            out.push(text("} else "));
            if matches!(ast[*otherwise].kind, ExprKind::IfExpr { .. }) {
                cur = *otherwise;
                continue;
            }
            out.push(text("{"));
            out.push(indent(concat(vec![Doc::Line, self.expr(*otherwise)])));
            out.push(Doc::Line);
            out.push(text("}"));
            break;
        }
        group(concat(out))
    }
}
