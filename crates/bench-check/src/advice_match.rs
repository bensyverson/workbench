//! `W014` (`[rec.prefer-match-expression]`): a statement `match` whose every arm is one
//! assignment to the same place (with the same operator), or one `return <value>`, is a `match`
//! expression. The fix-it writes `<place> <op> match …` or `return match …`, an arm at a time
//! replacing `{ <place> = <v> }` with `<v>`; when a `let <x>: <T>` with no value is the
//! statement just before and the place is `<x>`, it writes `let <x>: <T> = match …` instead.
//!
//! No warning where the expression form cannot say the same thing: an arm of more than one
//! statement, a place that names an arm's own binding or calls something (the order the place
//! and the subject run in could differ), or a comment inside the text the fix-it would replace.

use crate::advice::warn;
use crate::checked::*;
use crate::codes;
use crate::visit::{Visitor, walk_expr, walk_file};
use bench_syntax::ast::*;
use bench_syntax::lexer::TokenKind;
use wb_base::{Applicability, Edit, Span};

pub(crate) fn run(file: &CheckedFile, id: FileId, out: &mut Vec<FileDiagnostic>) {
    let mut f = Finder {
        file,
        id,
        out,
        prev: None,
    };
    walk_file(&file.parsed, &mut f);
}

/// What every arm of the match does.
enum Shape {
    /// `<place> <op> <value>`: the place's text and the operator.
    Assign {
        place: String,
        op: AssignOp,
    },
    Return,
}

struct Finder<'a, 'o> {
    file: &'a CheckedFile,
    id: FileId,
    out: &'o mut Vec<FileDiagnostic>,
    /// The statement visited just before: the let a match follows, when nothing lies between.
    prev: Option<StmtId>,
}

impl Visitor for Finder<'_, '_> {
    fn stmt(&mut self, id: StmtId) {
        if let StmtKind::Match { subject, arms } = &self.file.parsed.ast[id].kind {
            self.check(id, *subject, arms);
        }
        self.prev = Some(id);
    }
}

impl Finder<'_, '_> {
    fn text(&self, span: Span) -> &str {
        &self.file.text[span.start..span.end]
    }

    /// The one statement of an arm that is a block of exactly one.
    fn only_stmt(&self, arm: &MatchArm) -> Option<(StmtId, Span)> {
        let Body::Block(b) = arm.body else { return None };
        let block = &self.file.parsed.ast[b];
        match block.stmts.as_slice() {
            [s] => Some((*s, block.span)),
            _ => None,
        }
    }

    /// Whether a comment lies in `body` outside `keep`.
    fn comment_in(&self, body: Span, keep: Span) -> bool {
        self.file.parsed.tokens.iter().any(|t| {
            matches!(t.kind, TokenKind::Comment | TokenKind::DocComment)
                && t.start >= body.start
                && t.end <= body.end
                && !(t.start >= keep.start && t.end <= keep.end)
        })
    }

    /// A place made of locals, fields and indexes by names, numbers and arithmetic: the locals it
    /// names in order, or `None` when it is anything else (a call has effects, a path through an
    /// optional or a `default:` key may differ).
    fn place_locals(&self, e: ExprId, into: &mut Vec<LocalId>) -> bool {
        let ast = &self.file.parsed.ast;
        match &ast[e].kind {
            ExprKind::Ident(_) => match self.file.expr(e).map(|i| &i.res) {
                Some(Res::Local(l)) => {
                    into.push(*l);
                    true
                }
                _ => false,
            },
            ExprKind::Int { .. } | ExprKind::Bool(_) => true,
            ExprKind::Paren(i) => self.place_locals(*i, into),
            ExprKind::Member {
                object,
                optional: false,
                ..
            } => self.place_locals(*object, into),
            ExprKind::Index {
                object,
                index,
                default: None,
            } => self.place_locals(*object, into) && self.place_locals(*index, into),
            ExprKind::Unary { operand, .. } => self.place_locals(*operand, into),
            ExprKind::Binary { left, right, .. } => self.place_locals(*left, into) && self.place_locals(*right, into),
            _ => false,
        }
    }

    fn check(&mut self, id: StmtId, subject: ExprId, arms: &[MatchArm]) {
        let ast = &self.file.parsed.ast;
        if arms.is_empty() {
            return;
        }
        let mut shape: Option<Shape> = None;
        let mut locals: Option<Vec<LocalId>> = None;
        // Each arm's body range and the value text that replaces it.
        let mut replace: Vec<(Span, Span)> = Vec::new();
        for arm in arms {
            let Some((s, block)) = self.only_stmt(arm) else { return };
            let (this, value) = match &ast[s].kind {
                StmtKind::Assign { op, target, value } => {
                    let mut l = Vec::new();
                    if !self.place_locals(*target, &mut l) {
                        return;
                    }
                    let place = self.text(ast[*target].span).to_string();
                    if locals.get_or_insert_with(|| l.clone()) != &l {
                        return;
                    }
                    (Shape::Assign { place, op: *op }, *value)
                }
                StmtKind::Return(Some(v)) => (Shape::Return, *v),
                _ => return,
            };
            match (&shape, &this) {
                (None, _) => shape = Some(this),
                (Some(Shape::Return), Shape::Return) => {}
                (Some(Shape::Assign { place: p, op: o }), Shape::Assign { place, op }) if p == place && o == op => {}
                _ => return,
            }
            let value_span = ast[value].span;
            if self.comment_in(block, value_span) {
                return;
            }
            replace.push((block, value_span));
        }
        let Some(shape) = shape else { return };
        // The place is evaluated after the subject in the expression form: a place that is more
        // than a name could read what the subject's call changed.
        if let Shape::Assign { place, .. } = &shape
            && !place.chars().all(|c| c.is_alphanumeric() || c == '_')
            && contains_call(&self.file.parsed, subject)
        {
            return;
        }
        let stmt = &ast[id];
        let mut edits: Vec<Edit> = Vec::new();
        let (what, merged) = match &shape {
            Shape::Return => {
                edits.push(insert(stmt.span.start, "return "));
                ("returns".to_string(), false)
            }
            Shape::Assign { place, op } => {
                let merged = self.merge_let(place, *op, stmt.span.start);
                match merged {
                    Some(range) => edits.push(Edit {
                        range,
                        text: " = ".into(),
                    }),
                    None => edits.push(insert(stmt.span.start, &format!("{place} {} ", op.as_str()))),
                }
                (format!("assigns `{place}`"), merged.is_some())
            }
        };
        for (block, value) in replace {
            edits.push(Edit {
                range: block,
                text: self.text(value).to_string(),
            });
        }
        let form = match (&shape, merged) {
            (Shape::Return, _) => "`return match <v> { … }`".to_string(),
            (Shape::Assign { place, .. }, true) => format!("`let {place}: <T> = match <v> {{ … }}`"),
            (Shape::Assign { place, op }, false) => format!("`{place} {} match <v> {{ … }}`", op.as_str()),
        };
        warn(
            self.out,
            self.id,
            Span::new(stmt.span.start, ast[subject].span.end),
            codes::MATCH_AS_EXPRESSION,
            format!("Every arm of this `match` only {what}."),
            &format!(
                "A `match` is also an expression ([rec.prefer-match-expression]): write {form} with one value per arm."
            ),
            Some((edits, Applicability::Safe)),
        );
    }

    /// The range between a `let <place>: <T>` with no value and the statement at `at`, when that
    /// let is the statement just before, only whitespace lies between and the match assigns with
    /// `=`: replaced by ` = `, the match becomes the let's value.
    fn merge_let(&self, place: &str, op: AssignOp, at: usize) -> Option<Span> {
        if op != AssignOp::Set {
            return None;
        }
        let prev = &self.file.parsed.ast[self.prev?];
        let StmtKind::Let {
            pattern: BindingPattern::Name(b),
            decl_type: Some(_),
            value: None,
            ..
        } = &prev.kind
        else {
            return None;
        };
        let between = self.file.text.get(prev.span.end..at)?;
        (b.name == place && between.trim().is_empty()).then(|| Span::new(prev.span.end, at))
    }
}

fn insert(at: usize, text: &str) -> Edit {
    Edit {
        range: Span::new(at, at),
        text: text.into(),
    }
}

/// Whether any call lies in `e`.
fn contains_call(parsed: &bench_syntax::Parsed, e: ExprId) -> bool {
    struct Calls<'a>(&'a Ast, bool);
    impl Visitor for Calls<'_> {
        fn expr(&mut self, id: ExprId) {
            if matches!(self.0[id].kind, ExprKind::Call { .. }) {
                self.1 = true;
            }
        }
    }
    let mut v = Calls(&parsed.ast, false);
    walk_expr(parsed, e, &mut v);
    v.1
}
