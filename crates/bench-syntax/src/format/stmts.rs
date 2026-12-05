//! Blocks, statements, match arms and patterns.

use super::doc::{Doc, concat, nest, text};
use super::{Fmt, Kind};
use crate::ast::*;

impl Fmt<'_> {
    /// `{`, one statement per line, `}`; an empty block is `{}`.
    pub(super) fn block(&mut self, id: BlockId) -> Doc {
        let ast = self.ast;
        let b = &ast[id];
        let entries = self.entries(
            &b.stmts,
            |s| (ast[*s].span.start, ast[*s].span.end),
            |f, s| (f.stmt(*s), Kind::Stmt),
            b.span.end,
        );
        if entries.is_empty() {
            return text("{}");
        }
        concat(vec![
            text("{"),
            nest(concat(vec![Doc::HardLine, self.join(entries, false)])),
            Doc::HardLine,
            text("}"),
        ])
    }

    pub(super) fn stmt(&mut self, id: StmtId) -> Doc {
        let ast = self.ast;
        let s = &ast[id];
        match &s.kind {
            StmtKind::Let {
                mutable,
                pattern,
                decl_type,
                value,
            } => {
                let mut head = format!("{} {}", if *mutable { "var" } else { "let" }, self.binding(pattern));
                if let Some(t) = decl_type {
                    head.push_str(&format!(": {}", self.ty(*t)));
                }
                match value {
                    None => text(head),
                    Some(v) => concat(vec![text(format!("{head} = ")), self.expr(*v)]),
                }
            }
            StmtKind::Assign { op, target, value } => {
                let t = self.expr(*target);
                concat(vec![t, text(format!(" {} ", op.as_str())), self.expr(*value)])
            }
            StmtKind::If { cond, then, otherwise } => {
                let mut out = vec![text("if "), self.expr(*cond), text(" "), self.block(*then)];
                match otherwise {
                    None => {}
                    Some(Else::Block(b)) => {
                        out.push(text(" else "));
                        out.push(self.block(*b));
                    }
                    Some(Else::If(i)) => {
                        out.push(text(" else "));
                        out.push(self.stmt(*i));
                    }
                }
                concat(out)
            }
            StmtKind::Match { subject, arms } => {
                let subj = self.expr(*subject);
                concat(vec![text("match "), subj, text(" "), self.arms(arms, s.span.end)])
            }
            StmtKind::For { binding, iter, body } => concat(vec![
                text(format!("for {} in ", self.binding(binding))),
                self.expr(*iter),
                text(" "),
                self.block(*body),
            ]),
            StmtKind::While { cond, body } => {
                concat(vec![text("while "), self.expr(*cond), text(" "), self.block(*body)])
            }
            StmtKind::Break => text("break"),
            StmtKind::Continue => text("continue"),
            StmtKind::Return(None) => text("return"),
            StmtKind::Return(Some(v)) => concat(vec![text("return "), self.expr(*v)]),
            StmtKind::Expr(e) => self.expr(*e),
        }
    }

    fn binding(&self, b: &BindingPattern) -> String {
        match b {
            BindingPattern::Name(n) => n.name.clone(),
            BindingPattern::Tuple { items, .. } => {
                let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
                format!("({})", names.join(", "))
            }
        }
    }

    /// `{`, one arm per line, `}`. `limit` is the end of the match.
    pub(super) fn arms(&mut self, arms: &[MatchArm], limit: usize) -> Doc {
        let entries = self.entries(
            arms,
            |a| (a.span.start, a.span.end),
            |f, a| {
                let pats: Vec<String> = a.patterns.iter().map(|p| f.pattern(*p)).collect();
                let body = match a.body {
                    Body::Expr(e) => f.expr(e),
                    Body::Block(b) => f.block(b),
                };
                (concat(vec![text(format!("{} => ", pats.join(", "))), body]), Kind::Stmt)
            },
            limit,
        );
        if entries.is_empty() {
            return text("{}");
        }
        concat(vec![
            text("{"),
            nest(concat(vec![Doc::HardLine, self.join(entries, false)])),
            Doc::HardLine,
            text("}"),
        ])
    }

    pub(super) fn pattern(&self, id: PatternId) -> String {
        match &self.ast[id].kind {
            PatternKind::Wildcard => "_".to_string(),
            PatternKind::Literal(e) => {
                let span = self.ast[*e].span;
                match &self.ast[*e].kind {
                    ExprKind::Int { raw, .. } => raw.clone(),
                    _ => self.src[span.start..span.end].to_string(),
                }
            }
            PatternKind::Case {
                qualifier,
                name,
                binders,
            } => {
                let mut s = match qualifier {
                    Some(q) => format!("{q}.{name}"),
                    None => format!(".{name}"),
                };
                if let Some(bs) = binders {
                    let items: Vec<String> = bs
                        .iter()
                        .map(|b| {
                            if b.field == b.local {
                                b.field.clone()
                            } else {
                                format!("{}: {}", b.field, b.local)
                            }
                        })
                        .collect();
                    s.push_str(&format!("({})", items.join(", ")));
                }
                s
            }
        }
    }
}
