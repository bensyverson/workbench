//! A walk over every node reachable from a file's declarations, for readers of the checked
//! tree (the flow pass, the interpreter's setup, tests). Ids cannot be made outside
//! `bench-syntax`, so a reader finds them by walking from the root.

use bench_syntax::{Parsed, ast::*};

/// Called for each node, parents before children, in source order.
pub trait Visitor {
    fn expr(&mut self, _id: ExprId) {}
    fn stmt(&mut self, _id: StmtId) {}
    fn pattern(&mut self, _id: PatternId) {}
    /// A declaration, before its parts.
    fn decl(&mut self, _index: usize) {}
}

/// Walks every declaration of `parsed`.
pub fn walk_file(parsed: &Parsed, v: &mut dyn Visitor) {
    let mut w = Walker { ast: &parsed.ast, v };
    for (i, d) in parsed.file.decls.iter().enumerate() {
        w.v.decl(i);
        w.decl(d);
    }
}

/// Walks `e` and everything under it.
pub fn walk_expr(parsed: &Parsed, e: ExprId, v: &mut dyn Visitor) {
    Walker { ast: &parsed.ast, v }.expr(e);
}

/// Walks a block and everything under it, as `walk_file` does a file.
pub fn walk_block(parsed: &Parsed, b: BlockId, v: &mut dyn Visitor) {
    Walker { ast: &parsed.ast, v }.block(b);
}

struct Walker<'a> {
    ast: &'a Ast,
    v: &'a mut dyn Visitor,
}

impl Walker<'_> {
    fn decl(&mut self, d: &Decl) {
        match d {
            Decl::Fn(f) => {
                for p in &f.params {
                    if let Some(e) = p.default {
                        self.expr(e);
                    }
                }
                self.block(f.body);
            }
            Decl::Record { fields, .. } => self.fields(fields),
            Decl::Union { cases, .. } => {
                for c in cases {
                    self.fields(&c.fields);
                }
            }
            Decl::Const { value, .. } => self.expr(*value),
            Decl::Builder { fields, .. } => self.fields(fields),
            Decl::Language { hooks, .. } => {
                for f in hooks {
                    self.block(f.body);
                }
            }
            Decl::Ui { entries, .. } => {
                for e in entries {
                    match e {
                        UiEntry::Fn(f) | UiEntry::Frame(f) | UiEntry::Action(f) => self.block(f.body),
                        UiEntry::Preview { f, old_args } => {
                            for e in old_args {
                                self.expr(*e);
                            }
                            self.block(f.body);
                        }
                        UiEntry::Control { value, .. } | UiEntry::Page { value, .. } => self.expr(*value),
                        UiEntry::Unknown { .. } => {}
                    }
                }
            }
            Decl::Enum { .. } | Decl::Alias { .. } | Decl::Name { .. } | Decl::File { .. } | Decl::Frame { .. } => {}
        }
    }

    fn fields(&mut self, fields: &[Field]) {
        for f in fields {
            if let Some(e) = f.default {
                self.expr(e);
            }
        }
    }

    fn block(&mut self, b: BlockId) {
        for &s in &self.ast[b].stmts {
            self.stmt(s);
        }
    }

    fn body(&mut self, b: Body) {
        match b {
            Body::Expr(e) => self.expr(e),
            Body::Block(b) => self.block(b),
        }
    }

    fn arms(&mut self, arms: &[MatchArm]) {
        for a in arms {
            for &p in &a.patterns {
                self.pattern(p);
            }
            self.body(a.body);
        }
    }

    fn pattern(&mut self, p: PatternId) {
        self.v.pattern(p);
        if let PatternKind::Literal(e) = &self.ast[p].kind {
            self.expr(*e);
        }
    }

    fn stmt(&mut self, s: StmtId) {
        self.v.stmt(s);
        match &self.ast[s].kind {
            StmtKind::Let { value, .. } => {
                if let Some(e) = value {
                    self.expr(*e);
                }
            }
            StmtKind::Assign { target, value, .. } => {
                self.expr(*target);
                self.expr(*value);
            }
            StmtKind::If { cond, then, otherwise } => {
                self.expr(*cond);
                self.block(*then);
                match otherwise {
                    Some(Else::Block(b)) => self.block(*b),
                    Some(Else::If(i)) => self.stmt(*i),
                    None => {}
                }
            }
            StmtKind::Match { subject, arms } => {
                self.expr(*subject);
                self.arms(arms);
            }
            StmtKind::For { iter, body, .. } => {
                self.expr(*iter);
                self.block(*body);
            }
            StmtKind::While { cond, body } => {
                self.expr(*cond);
                self.block(*body);
            }
            StmtKind::Return(Some(e)) | StmtKind::Expr(e) => self.expr(*e),
            StmtKind::Return(None) | StmtKind::Break | StmtKind::Continue => {}
        }
    }

    fn expr(&mut self, e: ExprId) {
        self.v.expr(e);
        match &self.ast[e].kind {
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::Char(_)
            | ExprKind::Bool(_)
            | ExprKind::None
            | ExprKind::Ident(_)
            | ExprKind::Collection(_) => {}
            ExprKind::String(parts) => {
                for p in parts {
                    if let StringPart::Interp { expr, .. } = p {
                        self.expr(*expr);
                    }
                }
            }
            ExprKind::Dot { args, .. } => {
                for a in args.iter().flatten() {
                    self.expr(a.value);
                }
            }
            ExprKind::AnonRecord(args) => {
                for a in args {
                    self.expr(a.value);
                }
            }
            ExprKind::List(items) | ExprKind::Tuple(items) => {
                for &i in items {
                    self.expr(i);
                }
            }
            ExprKind::Map(items) => {
                for &(k, v) in items {
                    self.expr(k);
                    self.expr(v);
                }
            }
            ExprKind::Paren(i) | ExprKind::Try(i) | ExprKind::Fail(i) => self.expr(*i),
            ExprKind::Lambda { body, .. } => self.body(*body),
            ExprKind::Unary { operand, .. } => self.expr(*operand),
            ExprKind::Binary { left, right, .. } => {
                self.expr(*left);
                self.expr(*right);
            }
            ExprKind::Is { operand, pattern } => {
                self.expr(*operand);
                self.pattern(*pattern);
            }
            ExprKind::Member { object, .. } => self.expr(*object),
            ExprKind::Call { callee, args } => {
                self.expr(*callee);
                for a in args {
                    self.expr(a.value);
                }
            }
            ExprKind::Index { object, index, default } => {
                self.expr(*object);
                self.expr(*index);
                if let Some(d) = default {
                    self.expr(*d);
                }
            }
            ExprKind::IfExpr { cond, then, otherwise } => {
                self.expr(*cond);
                self.expr(*then);
                self.expr(*otherwise);
            }
            ExprKind::MatchExpr { subject, arms } => {
                self.expr(*subject);
                self.arms(arms);
            }
            ExprKind::Range { start, end } | ExprKind::Bounds { lo: start, hi: end } => {
                self.expr(*start);
                self.expr(*end);
            }
        }
    }
}
