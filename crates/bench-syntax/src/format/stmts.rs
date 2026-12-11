//! Blocks, statements, match arms and patterns.

use super::doc::{Doc, concat, group, has_hard_break, nest, text};
use super::{Fmt, Kind};
use crate::ast::*;

impl Fmt<'_> {
    /// A block that stays in braces on a line of its own: one statement per line, an empty block `{}`.
    fn broken_block(&mut self, id: BlockId) -> Doc {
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

    /// The block of a declaration: always broken.
    pub(super) fn body(&mut self, id: BlockId) -> Doc {
        self.broken_block(id)
    }

    /// The block of a loop, match arm or lambda: `{ stmt }` on the line when it is one simple
    /// statement and the line fits, else as [`Self::body`].
    pub(super) fn block(&mut self, id: BlockId) -> Doc {
        let Some(d) = self.inline_stmt(id) else {
            return self.broken_block(id);
        };
        let broken = concat(vec![
            text("{"),
            nest(concat(vec![Doc::HardLine, d.clone()])),
            Doc::HardLine,
            text("}"),
        ]);
        Doc::Choice(Box::new(concat(vec![text("{ "), d, text(" }")])), Box::new(broken))
    }

    /// Whether the block is one statement a line can hold beside its braces: a return, break,
    /// continue, assignment, call or `fail`, with no comment inside the braces.
    fn one_liner(&self, id: BlockId) -> bool {
        let b = &self.ast[id];
        let [s] = b.stmts.as_slice() else { return false };
        let simple = match &self.ast[*s].kind {
            StmtKind::Break | StmtKind::Continue | StmtKind::Return(_) | StmtKind::Assign { .. } => true,
            StmtKind::Expr(e) => matches!(self.ast[*e].kind, ExprKind::Call { .. } | ExprKind::Fail(_)),
            _ => false,
        };
        simple && !self.comment_within(b.span.start, b.span.end)
    }

    /// The block's statement, when the block is a one-liner whose statement has no lines of its
    /// own (a block lambda, a match) that could not sit between braces. A comment still waiting
    /// before the block (in a loop's header) rules it out: the statement's argument list would
    /// take that comment into a Doc the flat form then drops.
    fn inline_stmt(&mut self, id: BlockId) -> Option<Doc> {
        if !self.one_liner(id)
            || self
                .comments
                .get(self.next)
                .is_some_and(|c| c.start < self.ast[id].span.start)
        {
            return None;
        }
        let mark = self.next;
        let d = self.stmt(self.ast[id].stmts[0]);
        if has_hard_break(&d) {
            self.next = mark;
            return None;
        }
        Some(d)
    }

    /// An `if` branch: `{ stmt }` while the chain's group is flat, the broken form while it is
    /// not; `None` when the block cannot be a one-liner.
    fn inline_block(&mut self, id: BlockId) -> Option<Doc> {
        let d = self.inline_stmt(id)?;
        Some(concat(vec![
            text("{"),
            Doc::IfBreak(
                Box::new(nest(concat(vec![Doc::HardLine, d.clone()]))),
                Box::new(concat(vec![text(" "), d, text(" ")])),
            ),
            Doc::IfBreak(Box::new(Doc::HardLine), Box::new(Doc::Nil)),
            text("}"),
        ]))
    }

    /// An `if` with its `else` chain, laid out as one: every branch on one line when all are
    /// one-liners and the chain fits, else every branch broken.
    fn if_stmt(&mut self, id: StmtId) -> Doc {
        let span = self.ast[id].span;
        if self.chain_blocks(id).iter().all(|b| self.one_liner(*b)) && !self.comment_within(span.start, span.end) {
            let mark = self.next;
            if let Some(d) = self.if_chain(id, true) {
                return group(d);
            }
            self.next = mark;
        }
        self.if_chain(id, false).unwrap_or(Doc::Nil)
    }

    fn chain_blocks(&self, id: StmtId) -> Vec<BlockId> {
        let mut out = Vec::new();
        let mut cur = id;
        while let StmtKind::If { then, otherwise, .. } = &self.ast[cur].kind {
            out.push(*then);
            match otherwise {
                None => break,
                Some(Else::Block(b)) => {
                    out.push(*b);
                    break;
                }
                Some(Else::If(i)) => cur = *i,
            }
        }
        out
    }

    /// The chain with its blocks inline or broken; `None` for `inline` when a block cannot be.
    fn if_chain(&mut self, id: StmtId, inline: bool) -> Option<Doc> {
        let ast = self.ast;
        let StmtKind::If { cond, then, otherwise } = &ast[id].kind else {
            return None;
        };
        let block = |f: &mut Self, b: BlockId| {
            if inline {
                f.inline_block(b)
            } else {
                Some(f.broken_block(b))
            }
        };
        // The condition's chain hangs one level deeper than the body ([Fmt.deep]).
        self.deep = true;
        let cond = self.expr(*cond);
        self.deep = false;
        let mut out = vec![text("if "), cond, text(" "), block(self, *then)?];
        match otherwise {
            None => {}
            Some(Else::Block(b)) => {
                out.push(text(" else "));
                out.push(block(self, *b)?);
            }
            Some(Else::If(i)) => {
                out.push(text(" else "));
                out.push(self.if_chain(*i, inline)?);
            }
        }
        Some(concat(out))
    }

    /// Whether a comment starts inside `start..end`.
    fn comment_within(&self, start: usize, end: usize) -> bool {
        let at = self.comments.partition_point(|c| c.start < start);
        self.comments.get(at).is_some_and(|c| c.start < end)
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
            StmtKind::If { .. } => self.if_stmt(id),
            StmtKind::Match { subject, arms } => {
                let subj = self.expr(*subject);
                concat(vec![text("match "), subj, text(" "), self.arms(arms, s.span.end)])
            }
            StmtKind::For { binding, iter, body } => {
                // The iteration value's chain hangs one level deeper than the body.
                self.deep = true;
                let iter = self.expr(*iter);
                self.deep = false;
                concat(vec![
                    text(format!("for {} in ", self.binding(binding))),
                    iter,
                    text(" "),
                    self.block(*body),
                ])
            }
            StmtKind::While { cond, body } => {
                self.deep = true;
                let cond = self.expr(*cond);
                self.deep = false;
                concat(vec![text("while "), cond, text(" "), self.block(*body)])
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
