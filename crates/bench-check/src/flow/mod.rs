//! The flow pass: what the typing cannot see because it depends on the path through the code.
//!
//! Narrowing of optionals (`[absent.narrowing]`), definite assignment of `let x: T`
//! (`[settle.definite]`), all-paths-return (`[absent.returning-block]`), the marks on failing
//! calls (`[fail.must-mark]`), and the `inout` rules that need two arguments or a lifetime
//! (`[inout.one-place]`). It reads the checked tree's seams
//! (`CheckedFile::narrow_uses`, `LocalInfo::late_init`, `CallInfo::fails`, `LambdaInfo::captures`)
//! and adds findings; it changes nothing else.
//!
//! One walk per function, in source order, carrying a [`State`]: the places known not to be
//! `none`, the `let`s known assigned, and whether the path has ended. A branch walks on a copy
//! and the paths join afterwards.
//!
//! A declaration that already has a type finding is skipped: the finding would leave its locals
//! and calls half known, and a second finding for the same mistake would be noise.

mod expr;
mod inout;
mod place;
mod state;
mod stmt;

use crate::checked::*;
use crate::codes;
use crate::sema::diagnostic;
use crate::ty::{ERROR, Fails, NEVER, UNIT};
use bench_syntax::ast::*;
use place::Place;
use state::State;
use std::collections::{BTreeMap, BTreeSet};
use wb_base::Span;

/// Runs the pass over every user file and adds its findings to `c.diagnostics`.
pub(crate) fn run(c: &mut Checked) {
    let mut out: Vec<FileDiagnostic> = Vec::new();
    for (fi, file) in c.files.iter().enumerate() {
        let id = FileId(fi as u32);
        if id == c.core_file {
            continue;
        }
        let refused: Vec<Span> = c
            .diagnostics
            .iter()
            .filter(|d| d.file == id)
            .map(|d| d.diagnostic.range)
            .collect();
        flow_file(file, id, &refused, &c.languages, &c.uis, &mut out);
    }
    c.diagnostics.extend(out);
    // Findings that start together (`try` edits of nested calls) go outer first, so the edits
    // insert in the order that reads right.
    c.diagnostics.sort_by_key(|d| {
        (
            d.file,
            d.diagnostic.range.start,
            std::cmp::Reverse(d.diagnostic.range.end),
        )
    });
}

fn flow_file(
    file: &CheckedFile,
    id: FileId,
    refused: &[Span],
    languages: &[LanguageInfo],
    uis: &[UiInfo],
    out: &mut Vec<FileDiagnostic>,
) {
    let mut uses = vec![false; file.parsed.ast.exprs.len()];
    for u in &file.narrow_uses {
        if let Some(slot) = uses.get_mut(u.index()) {
            *slot = true;
        }
    }
    let mut cx = Cx::new(file, id, uses, out);
    let ast = &file.parsed.ast;
    let clean = |s: Span| !refused.iter().any(|r| r.start >= s.start && r.start <= s.end);
    for (i, d) in file.parsed.file.decls.iter().enumerate() {
        let locals: &[LocalInfo] = file.bodies.get(i).map_or(&[], |b| &b.locals);
        match (d, file.decls.get(i)) {
            (Decl::Fn(f), Some(DeclInfo::Fn(sig))) => {
                if clean(f.head.span.join(ast[f.body].span)) {
                    cx.begin(locals);
                    cx.function(f, sig);
                }
            }
            (Decl::Const { value, .. }, Some(DeclInfo::Const { .. })) => {
                if clean(ast[*value].span) {
                    cx.begin(locals);
                    cx.expr(*value);
                }
            }
            (Decl::Language { hooks, .. }, _) => {
                // The hooks share the block's locals; each is walked as the function it is.
                let Some(lang) = languages
                    .iter()
                    .find(|l| l.decl.file == id && l.decl.index as usize == i)
                else {
                    continue;
                };
                for h in &lang.hooks {
                    let Some(f) = hooks.get(h.index as usize) else { continue };
                    if clean(f.head.span.join(ast[f.body].span)) {
                        cx.begin(locals);
                        cx.function(f, &h.sig);
                    }
                }
            }
            (Decl::Ui { entries, .. }, _) => {
                // The entries share the block's locals; each function is walked as the function it is.
                let Some(ui) = uis.iter().find(|u| u.decl.file == id && u.decl.index as usize == i) else {
                    continue;
                };
                for e in &ui.entries {
                    let f = match entries.get(e.index as usize) {
                        Some(UiEntry::Fn(f) | UiEntry::Frame(f)) => f,
                        _ => continue,
                    };
                    let Some(sig) = &e.sig else { continue };
                    if clean(f.head.span.join(ast[f.body].span)) {
                        cx.begin(locals);
                        cx.function(f, sig);
                    }
                }
            }
            (Decl::Record { fields, .. }, Some(DeclInfo::Record { .. })) => cx.defaults(fields, locals, &clean),
            (Decl::Union { cases, .. }, Some(DeclInfo::Union { .. })) => {
                for c in cases {
                    cx.defaults(&c.fields, locals, &clean);
                }
            }
            _ => {}
        }
    }
}

pub(crate) struct Cx<'a> {
    pub(crate) f: &'a CheckedFile,
    file: FileId,
    out: &'a mut Vec<FileDiagnostic>,
    /// Indexed by expression: typed `T?` and used as a `T` (`CheckedFile::narrow_uses`).
    uses: Vec<bool>,
    locals: &'a [LocalInfo],
    st: State,
    /// Failing calls that stand under a `try` or as a `match` subject.
    marked: BTreeSet<ExprId>,
    /// Expressions that are the object of a `.`, `?.` or `[`: a `try` there needs parentheses.
    in_chain: BTreeSet<ExprId>,
    /// What the function or lambda being walked may fail with.
    cur_fails: Fails,
    loop_depth: u32,
    /// The loop depth each `let x: T` was declared at.
    decl_depth: BTreeMap<u32, u32>,
    /// `let`s already refused once: one mistake, one finding.
    poisoned: BTreeSet<u32>,
    /// Every place changed so far, so a branch can tell what a part of a condition changed.
    kill_log: Vec<Place>,
    /// Places already refused as `none`: one finding each, until a test opens the place again.
    refused: Vec<Place>,
}

impl<'a> Cx<'a> {
    fn new(f: &'a CheckedFile, file: FileId, uses: Vec<bool>, out: &'a mut Vec<FileDiagnostic>) -> Cx<'a> {
        Cx {
            f,
            file,
            out,
            uses,
            locals: &[],
            st: State::default(),
            marked: BTreeSet::new(),
            in_chain: BTreeSet::new(),
            cur_fails: Fails::No,
            loop_depth: 0,
            decl_depth: BTreeMap::new(),
            poisoned: BTreeSet::new(),
            kill_log: Vec::new(),
            refused: Vec::new(),
        }
    }

    /// Adds what a test opens, and lets the places it opens be refused again later.
    pub(crate) fn open(&mut self, places: &[Place]) {
        self.refused.retain(|r| !places.contains(r));
        self.st.add_facts(places);
    }

    /// Starts a declaration: nothing is known yet.
    fn begin(&mut self, locals: &'a [LocalInfo]) {
        self.locals = locals;
        self.st = State::default();
        self.cur_fails = Fails::No;
        self.loop_depth = 0;
        self.kill_log.clear();
        self.refused.clear();
        // Local ids are per declaration.
        self.poisoned.clear();
        self.decl_depth.clear();
    }

    pub(crate) fn ast(&self) -> &'a Ast {
        &self.f.parsed.ast
    }

    pub(crate) fn local(&self, id: LocalId) -> Option<&'a LocalInfo> {
        self.locals.get(id.0 as usize)
    }

    pub(crate) fn err(&mut self, span: Span, code: &str, message: String, tip: &str) {
        self.err_edits(span, code, message, tip, Vec::new(), wb_base::Applicability::Safe);
    }

    pub(crate) fn err_edits(
        &mut self,
        span: Span,
        code: &str,
        message: String,
        tip: &str,
        edits: Vec<wb_base::Edit>,
        how: wb_base::Applicability,
    ) {
        let mut diagnostic = diagnostic(code, message, tip, span);
        diagnostic.edits = edits;
        diagnostic.applicability = how;
        self.out.push(FileDiagnostic {
            file: self.file,
            diagnostic,
        });
    }

    fn defaults(&mut self, fields: &[bench_syntax::ast::Field], locals: &'a [LocalInfo], clean: &dyn Fn(Span) -> bool) {
        for fd in fields {
            if let Some(e) = fd.default
                && clean(self.ast()[e].span)
            {
                self.begin(locals);
                self.expr(e);
            }
        }
    }

    fn function(&mut self, f: &FnDecl, sig: &FnSig) {
        self.cur_fails = sig.fails;
        for p in &f.params {
            if let Some(d) = p.default {
                self.begin(self.locals);
                self.cur_fails = Fails::No;
                self.expr(d);
            }
        }
        self.begin(self.locals);
        self.cur_fails = sig.fails;
        self.block(f.body);
        self.must_return(sig.ret, &f.head.span);
    }

    /// A function or lambda that gives a value must end on a returning path.
    pub(crate) fn must_return(&mut self, ret: crate::ty::TyId, at: &Span) {
        if !self.st.dead && ret != UNIT && ret != ERROR && ret != NEVER {
            self.err(
                *at,
                codes::MISSING_RETURN,
                "Some path through this function ends without a `return`.".to_string(),
                "End every path with `return <value>`, `fail(...)`, or a `match` whose every arm returns; a loop never ends a path.",
            );
        }
    }
}
