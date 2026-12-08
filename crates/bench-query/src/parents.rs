//! One file's expressions with their parents and the declaration that holds each: what the checked tree does not keep,
//! since a reader walks down and the query looks up.

use bench_check::visit::{Visitor, walk_file};
use bench_check::{Checked, FileId};
use bench_syntax::ast::{Ast, Body, ExprId, ExprKind, StringPart};

/// Every expression reachable from a file's declarations.
pub(crate) struct Index {
    /// The reachable expressions, parents before children.
    pub(crate) exprs: Vec<ExprId>,
    /// By `ExprId::index()`: the declaration holding the expression.
    decl: Vec<Option<usize>>,
    /// By `ExprId::index()`: the expression it is a direct part of.
    parent: Vec<Option<ExprId>>,
}

impl Index {
    pub(crate) fn new(c: &Checked, file: FileId) -> Index {
        let parsed = &c.file(file).parsed;
        let n = parsed.ast.exprs.len();
        let mut w = Walk {
            exprs: Vec::new(),
            decl: vec![None; n],
            current: 0,
        };
        walk_file(parsed, &mut w);
        let mut parent = vec![None; n];
        for &e in &w.exprs {
            for child in children(&parsed.ast, e) {
                if let Some(p) = parent.get_mut(child.index()) {
                    *p = Some(e);
                }
            }
        }
        Index {
            exprs: w.exprs,
            decl: w.decl,
            parent,
        }
    }

    pub(crate) fn decl_of(&self, e: ExprId) -> Option<usize> {
        self.decl.get(e.index()).copied().flatten()
    }

    pub(crate) fn parent(&self, e: ExprId) -> Option<ExprId> {
        self.parent.get(e.index()).copied().flatten()
    }

    /// `e` and the expressions it is part of, innermost first.
    pub(crate) fn ancestors(&self, e: ExprId) -> impl Iterator<Item = ExprId> + '_ {
        std::iter::successors(Some(e), |&x| self.parent(x))
    }
}

struct Walk {
    exprs: Vec<ExprId>,
    decl: Vec<Option<usize>>,
    current: usize,
}

impl Visitor for Walk {
    fn decl(&mut self, index: usize) {
        self.current = index;
    }
    fn expr(&mut self, id: ExprId) {
        if let Some(d) = self.decl.get_mut(id.index()) {
            *d = Some(self.current);
        }
        self.exprs.push(id);
    }
}

/// The expressions directly under `e` (a lambda's block body is statements, not one of them).
pub(crate) fn children(ast: &Ast, e: ExprId) -> Vec<ExprId> {
    match &ast[e].kind {
        ExprKind::String(parts) => parts
            .iter()
            .filter_map(|p| match p {
                StringPart::Interp { expr, .. } => Some(*expr),
                StringPart::Text { .. } => None,
            })
            .collect(),
        ExprKind::Dot { args, .. } => args.iter().flatten().map(|a| a.value).collect(),
        ExprKind::AnonRecord(args) => args.iter().map(|a| a.value).collect(),
        ExprKind::List(items) | ExprKind::Tuple(items) => items.clone(),
        ExprKind::Map(pairs) => pairs.iter().flat_map(|(k, v)| [*k, *v]).collect(),
        ExprKind::Paren(x) | ExprKind::Try(x) | ExprKind::Fail(x) => vec![*x],
        ExprKind::Unary { operand, .. } | ExprKind::Is { operand, .. } => vec![*operand],
        ExprKind::Lambda { body, .. } => match body {
            Body::Expr(x) => vec![*x],
            Body::Block(_) => Vec::new(),
        },
        ExprKind::Binary { left, right, .. } => vec![*left, *right],
        ExprKind::Member { object, .. } => vec![*object],
        ExprKind::Call { callee, args } => std::iter::once(*callee).chain(args.iter().map(|a| a.value)).collect(),
        ExprKind::Index { object, index, default } => {
            [Some(*object), Some(*index), *default].into_iter().flatten().collect()
        }
        ExprKind::IfExpr { cond, then, otherwise } => vec![*cond, *then, *otherwise],
        ExprKind::MatchExpr { subject, arms } => std::iter::once(*subject)
            .chain(arms.iter().filter_map(|a| match a.body {
                Body::Expr(x) => Some(x),
                Body::Block(_) => None,
            }))
            .collect(),
        ExprKind::Range { start, end } => vec![*start, *end],
        ExprKind::Bounds { lo, hi } => vec![*lo, *hi],
        ExprKind::Int { .. }
        | ExprKind::Float { .. }
        | ExprKind::Char(_)
        | ExprKind::Bool(_)
        | ExprKind::None
        | ExprKind::Ident(_)
        | ExprKind::Collection(_) => Vec::new(),
    }
}
