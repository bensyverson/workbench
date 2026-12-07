//! Warnings: LANGUAGE.md's advice entries, checked on a program that already checks.
//!
//! A warning is advice a blind author can act on, so each one fires only where it is true on
//! the whole program as written, never on a guess:
//!
//! - `W001` (`[inout.read-vs-change]`): an `inout` parameter the function never changes. A
//!   change is an assignment to the parameter or a part of it, or the parameter passed on as
//!   `&<name>` (including the receiver of a core changing call such as `xs.push(1)`).
//! - `W002` (`[fail.prefer-optional]`): a private function that `fails` whose every call is a
//!   `match` subject with a `.failed` arm that never reads the reason. A public function, a
//!   function used by name as a value, a function nobody calls, and one that returns nothing
//!   or an optional already are left alone: the reason may matter to callers this file cannot
//!   see, or an optional would not fit.
//!
//! - `W014` (`[rec.prefer-match-expression]`): a statement `match` whose arms all assign one
//!   place or all return (`advice_match.rs`).
//!
//! Shadowing a core name at its declaration does not warn (`[call.local-shadows]` allows it;
//! `A007` already tips about it where it causes a mismatch).
//!
//! The pass runs only when the program has no errors: advice on code that does not check is
//! noise, and the errors come first.

use crate::advice_match;
use crate::checked::*;
use crate::codes;
use crate::sema::diagnostic;
use crate::ty::{Fails, TyId, UNIT};
use crate::visit::{Visitor, walk_file};
use bench_syntax::ast::*;
use std::collections::{BTreeMap, BTreeSet};
use wb_base::{Applicability, Edit, Span};

/// Whether a place goes through a `m[k, default: v]` entry: passing it `inout` inserts the key
/// even when the callee changes nothing, so dropping the `&` can change the program.
pub(crate) fn through_default_entry(ast: &Ast, mut e: ExprId) -> bool {
    loop {
        match &ast[e].kind {
            ExprKind::Paren(i) => e = *i,
            ExprKind::Member { object, .. } => e = *object,
            ExprKind::Index { default: Some(_), .. } => return true,
            ExprKind::Index { object, .. } => e = *object,
            _ => return false,
        }
    }
}

/// Adds the warnings to `c.diagnostics`; nothing when the program has an error.
pub(crate) fn run(c: &mut Checked) {
    if !c.ok() || !c.diagnostics.is_empty() {
        return;
    }
    let mut out: Vec<FileDiagnostic> = Vec::new();
    for (fi, file) in c.files.iter().enumerate() {
        let id = FileId(fi as u32);
        if id == c.core_file || file.package {
            continue;
        }
        let scan = scan(file, id);
        unchanged_inout(file, id, &scan, &mut out);
        ignored_failures(c, file, id, &scan, &mut out);
        advice_match::run(file, id, &mut out);
    }
    c.diagnostics.extend(out);
    c.diagnostics.sort_by_key(|d| (d.file, d.diagnostic.range.start));
}

/// What one walk of a file finds, keyed by declaration index (local ids are per declaration).
#[derive(Default)]
struct Scan {
    /// Locals changed: assigned, or passed `inout`.
    changed: BTreeSet<(usize, LocalId)>,
    /// How many times each local is named.
    uses: BTreeMap<(usize, LocalId), usize>,
    /// Calls of a function of this file: the callee's declaration index and the call.
    calls: Vec<(u32, ExprId)>,
    /// Functions of this file used by name as a value.
    as_value: BTreeSet<u32>,
    /// Failing calls that are the subject of a `match`, with the declaration they are in and
    /// the locals the `.failed` arms bind.
    matched: BTreeMap<ExprId, (usize, Vec<LocalId>)>,
}

struct Walk<'a> {
    file: &'a CheckedFile,
    id: FileId,
    cur: usize,
    scan: Scan,
    /// Expressions that are the callee of a call: naming a function there is not a value use.
    callees: BTreeSet<ExprId>,
}

impl Walk<'_> {
    fn peel(&self, mut e: ExprId) -> ExprId {
        while let ExprKind::Paren(i) = &self.file.parsed.ast[e].kind {
            e = *i;
        }
        e
    }

    /// The local a place is a part of: `n`, `n.x`, `n[i].x`.
    fn root(&self, e: ExprId) -> Option<LocalId> {
        let e = self.peel(e);
        match &self.file.parsed.ast[e].kind {
            ExprKind::Ident(_) => match self.file.expr(e)?.res {
                Res::Local(l) => Some(l),
                _ => None,
            },
            ExprKind::Member { object, .. } | ExprKind::Index { object, .. } => self.root(*object),
            _ => None,
        }
    }

    fn subject(&mut self, subject: ExprId, arms: &[MatchArm]) {
        let s = self.peel(subject);
        let failing = matches!(
            self.file.expr(s),
            Some(ExprInfo { res: Res::Call(c), .. }) if c.fails.can_fail()
        );
        if !failing {
            return;
        }
        let binders: Vec<LocalId> = arms
            .iter()
            .flat_map(|a| a.patterns.iter())
            .filter_map(|p| match self.file.pattern(*p) {
                Some(PatInfo::Failed(Some(l))) => Some(*l),
                _ => None,
            })
            .collect();
        self.scan.matched.insert(s, (self.cur, binders));
    }
}

impl Visitor for Walk<'_> {
    fn decl(&mut self, index: usize) {
        self.cur = index;
    }

    fn stmt(&mut self, id: StmtId) {
        match &self.file.parsed.ast[id].kind {
            StmtKind::Assign { target, .. } => {
                if let Some(l) = self.root(*target) {
                    self.scan.changed.insert((self.cur, l));
                }
            }
            StmtKind::Match { subject, arms } => self.subject(*subject, arms),
            _ => {}
        }
    }

    fn expr(&mut self, id: ExprId) {
        if let ExprKind::MatchExpr { subject, arms } = &self.file.parsed.ast[id].kind {
            self.subject(*subject, arms);
        }
        if let ExprKind::Call { callee, .. } = &self.file.parsed.ast[id].kind {
            let callee = self.peel(*callee);
            self.callees.insert(callee);
        }
        let Some(info) = self.file.expr(id) else { return };
        match &info.res {
            Res::Local(l) => *self.scan.uses.entry((self.cur, *l)).or_insert(0) += 1,
            Res::Func(d) if d.file == self.id && !self.callees.contains(&id) => {
                self.scan.as_value.insert(d.index);
            }
            Res::Call(call) => {
                for a in call.args.iter().filter(|a| a.inout) {
                    if let Some(l) = self.root(a.expr) {
                        self.scan.changed.insert((self.cur, l));
                    }
                }
                if let CallTarget::Fn(d) = &call.target
                    && d.file == self.id
                {
                    self.scan.calls.push((d.index, id));
                }
            }
            _ => {}
        }
    }
}

fn scan(file: &CheckedFile, id: FileId) -> Scan {
    let mut w = Walk {
        file,
        id,
        cur: 0,
        scan: Scan::default(),
        callees: BTreeSet::new(),
    };
    walk_file(&file.parsed, &mut w);
    w.scan
}

pub(crate) fn warn(
    out: &mut Vec<FileDiagnostic>,
    file: FileId,
    span: Span,
    code: &str,
    message: String,
    tip: &str,
    fix: Option<(Vec<Edit>, Applicability)>,
) {
    let mut diagnostic = diagnostic(code, message, tip, span);
    if let Some((edits, how)) = fix {
        diagnostic.edits = edits;
        diagnostic.applicability = how;
    }
    out.push(FileDiagnostic { file, diagnostic });
}

/// `W001`: an `inout` parameter the function never changes.
fn unchanged_inout(file: &CheckedFile, id: FileId, scan: &Scan, out: &mut Vec<FileDiagnostic>) {
    let ast = &file.parsed.ast;
    for (i, d) in file.parsed.file.decls.iter().enumerate() {
        let Decl::Fn(f) = d else { continue };
        let locals: &[LocalInfo] = file.bodies.get(i).map_or(&[], |b| &b.locals);
        for p in f.params.iter().filter(|p| p.inout) {
            let Some(l) = locals
                .iter()
                .position(|l| l.kind == LocalKind::InoutParam && l.name == p.name)
            else {
                continue;
            };
            if scan.changed.contains(&(i, LocalId(l as u32))) {
                continue;
            }
            // A call site that passes a `default:` place inserts its key, so no fix-it is safe.
            let inserts = scan.calls.iter().filter(|(d, _)| *d == i as u32).any(|(_, e)| {
                matches!(file.expr(*e), Some(ExprInfo { res: Res::Call(c), .. })
                    if c.args.iter().any(|a| a.inout && through_default_entry(ast, a.expr)))
            });
            // The `inout` keyword is the last token before the type; drop it and the space.
            let type_start = ast[p.param_type].span.start;
            let keyword = file
                .parsed
                .tokens
                .iter()
                .rfind(|t| t.start >= p.span.start && t.end <= type_start);
            let fix = keyword.filter(|_| !inserts).map(|k| {
                (
                    vec![Edit {
                        range: Span::new(k.start, type_start),
                        text: String::new(),
                    }],
                    Applicability::Suggested,
                )
            });
            warn(
                out,
                id,
                p.span,
                codes::INOUT_NOT_CHANGED,
                format!("`{}` is `inout`, but `{}` never changes it.", p.name, f.head.name),
                "Pass what a call only reads as a plain value ([inout.read-vs-change]): remove `inout` from the parameter and the `&` at each call. Keep `inout` for what the function changes.",
                fix,
            );
        }
    }
}

/// Whether an optional result would fit where this function gives `ret`.
fn optional_fits(c: &Checked, ret: TyId) -> bool {
    ret != UNIT && c.types.optional_inner(ret).is_none()
}

/// `W002`: a private failing function whose every call ignores why it failed.
fn ignored_failures(c: &Checked, file: &CheckedFile, id: FileId, scan: &Scan, out: &mut Vec<FileDiagnostic>) {
    for (i, d) in file.parsed.file.decls.iter().enumerate() {
        let (Decl::Fn(f), Some(DeclInfo::Fn(sig))) = (d, file.decls.get(i)) else {
            continue;
        };
        if f.head.public || sig.fails == Fails::No || !optional_fits(c, sig.ret) || scan.as_value.contains(&(i as u32))
        {
            continue;
        }
        let calls: Vec<ExprId> = scan
            .calls
            .iter()
            .filter(|(d, _)| *d == i as u32)
            .map(|(_, e)| *e)
            .collect();
        let ignores = |e: &ExprId| {
            scan.matched
                .get(e)
                .is_some_and(|(decl, binders)| binders.iter().all(|b| !scan.uses.contains_key(&(*decl, *b))))
        };
        if calls.is_empty() || !calls.iter().all(ignores) {
            continue;
        }
        warn(
            out,
            id,
            f.head.span,
            codes::FAILS_IGNORED,
            format!("`{}` fails, but every call ignores why.", f.head.name),
            "When the reason does not matter, an optional is simpler ([fail.prefer-optional]): give `<T>?`, write `return none` where it fails, and call it with `??` or `match` on `none`. Keep `fails` where a caller needs the reason.",
            None,
        );
    }
}
