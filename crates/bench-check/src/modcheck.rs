//! The build-time helpers of `check` (MODULES.md "Checks and problems"): `site(<path>)` and
//! `reads(<f>, <Name>)`, and the rule that `reads` is only for build-time code.

use crate::checked::*;
use crate::codes;
use crate::cx::Cx;
use crate::expr::Out;
use crate::scope::Lookup;
use crate::sema::{Sema, decl_of};
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

impl Cx<'_> {
    /// `site(<path>)`: where in the Program a value was written (`[check.site]`). The path starts at
    /// a builder value and goes down by fields and indexes, which the checker can see.
    pub(crate) fn site_call(&mut self, args: &[Arg], span: Span) -> Out {
        let site = self.kit_site();
        let [a] = args else {
            self.loose_args(args);
            self.err(
                span,
                codes::ARITY,
                "`site` takes one path.".to_string(),
                "Write `site(<p>.<field>[<i>])`.",
            );
            return Out::plain(site);
        };
        if a.label.is_some() || a.inout {
            self.loose_args(args);
            self.err(
                span,
                codes::ARITY,
                "`site` takes one path, with no label.".to_string(),
                "Write `site(<p>.<field>[<i>])`.",
            );
            return Out::plain(site);
        }
        self.expr(a.value, None);
        self.note_build_only(span, BuildOnly::Site);
        let call = Res::Call(Box::new(CallInfo {
            target: CallTarget::Site,
            args: vec![CallArg {
                expr: a.value,
                inout: false,
            }],
            ufcs: false,
            type_args: Vec::new(),
            fails: Fails::No,
        }));
        if !self.is_site_path(a.value) {
            self.err(
                self.span(a.value),
                codes::SITE_PATH,
                "`site` takes a path from a builder value, not a computed value.".to_string(),
                "Name the value by where it sits: `site(<p>.<field>[<i>])` or `site(<p>.<field>[<n>].<field>)`.",
            );
        }
        Out::new(site, call)
    }

    fn kit_site(&mut self) -> TyId {
        match self.src.scopes[self.sema.core_file.0 as usize].lookup("Site") {
            Lookup::One(d) => {
                self.sema.types.name_nominal(d, "Site");
                self.sema.types.intern(TyKind::Record(d))
            }
            _ => ERROR,
        }
    }

    /// A chain of fields and indexes down from a local that is a builder value, stopping at a union
    /// item, a tuple, a lambda and a param (`[settle.site-paths]`).
    fn is_site_path(&self, e: ExprId) -> bool {
        let stops = |t: TyId| match self.sema.types.kind(t) {
            TyKind::Func { .. } | TyKind::Union(_) | TyKind::Tuple(_) => true,
            TyKind::Record(d) => d.file == self.sema.core_file,
            _ => false,
        };
        let mut cur = e;
        loop {
            match &self.ast()[cur].kind {
                ExprKind::Member {
                    object,
                    optional: false,
                    ..
                } => cur = *object,
                ExprKind::Index {
                    object, default: None, ..
                } => cur = *object,
                ExprKind::Paren(inner) => cur = *inner,
                ExprKind::Ident(_) => {
                    return match self.info(cur).map(|i| (i.res.clone(), i.ty)) {
                        Some((Res::Local(_), t)) => {
                            matches!(self.kind_of(t), Some(TyKind::Record(d)) if matches!(decl_of(self.src, d), Decl::Builder { .. }))
                        }
                        _ => false,
                    };
                }
                _ => return false,
            }
            if self.info(cur).is_none_or(|i| stops(i.ty)) {
                return false;
            }
        }
    }

    /// Something only build-time code may do: fine in `check` and `describe`, refused in a run-time hook, and
    /// elsewhere judged by who calls the function (`check_build_only`).
    fn note_build_only(&mut self, span: Span, what: BuildOnly) {
        match self.sema.current_hook {
            Some("check" | "describe") => {}
            Some(_) => self.err(
                span,
                codes::BUILD_ONLY,
                format!(
                    "`{}` is for build-time code, and this hook runs while the Program plays.",
                    what.name()
                ),
                what.tip(),
            ),
            None if self.sema.program_lambda => self.err(
                span,
                codes::BUILD_ONLY,
                format!(
                    "`{}` is for build-time code, and a lambda in a Program's `let` runs while it plays.",
                    what.name()
                ),
                what.tip(),
            ),
            None => self.sema.reads_sites.push((self.decl, self.file, span, what)),
        }
    }

    /// A use of the `host` declaration `d` that makes a destination (`[host.destination]`): an `Endpoint`, a `Secret`,
    /// a `Model` or a `Tool` record made or written. The package's own code is judged at its callers.
    pub(crate) fn note_destination(&mut self, d: DeclRef, span: Span) {
        let host = |f: FileId| self.src.files[f.0 as usize].pkg.as_deref() == Some("host");
        if !host(d.file) || host(self.file) {
            return;
        }
        let what = match crate::sema::decl_name(self.src, d) {
            "Endpoint" => BuildOnly::Endpoint,
            "Secret" => BuildOnly::Secret,
            "Model" => BuildOnly::Model,
            "Tool" => BuildOnly::Tool,
            _ => return,
        };
        self.note_build_only(span, what);
    }

    fn kind_of(&self, t: TyId) -> Option<TyKind> {
        Some(self.sema.types.kind(t).clone())
    }

    /// `reads(<f>, <Name>)`: the names of kind `<Name>` a function's body reads, in the order written
    /// (`[check.reads]`). Build-time code only (`[check.build-only]`).
    pub(crate) fn reads_call(&mut self, args: &[Arg], span: Span) -> Out {
        let ok = args.len() == 2 && args.iter().all(|a| a.label.is_none() && !a.inout);
        if !ok {
            self.loose_args(args);
            self.err(
                span,
                codes::ARITY,
                "`reads` takes a function and a kind of name.".to_string(),
                "Write `reads(<f>, <Name>)`.",
            );
            return Out::plain(ERROR);
        }
        let ft = self.expr(args[0].value, None);
        if ft != ERROR && !matches!(self.sema.types.kind(ft), TyKind::Func { .. }) {
            let shown = self.show(ft);
            self.err(
                self.span(args[0].value),
                codes::MISMATCH,
                format!("`reads` looks into a function, found `{shown}`."),
                "Give a function a builder holds: a field, a map value, a case's field.",
            );
        }
        let kind = match &self.ast()[args[1].value].kind {
            ExprKind::Ident(n) => match self.src.scopes[self.file.0 as usize].lookup(n) {
                Lookup::One(d) if matches!(decl_of(self.src, d), Decl::Name { .. }) => Some(d),
                _ => None,
            },
            _ => None,
        };
        let Some(k) = kind else {
            self.err(
                self.span(args[1].value),
                codes::NAME_KIND,
                "The second argument of `reads` is a kind of name.".to_string(),
                "Write the kind as declared: `reads(<f>, <Name>)`.",
            );
            return Out::plain(ERROR);
        };
        let kt = self.sema.types.intern(TyKind::NameKind(k));
        self.record(args[1].value, kt, Res::None);
        self.note_build_only(span, BuildOnly::Reads);
        let call = Res::Call(Box::new(CallInfo {
            target: CallTarget::Reads(k),
            args: vec![CallArg {
                expr: args[0].value,
                inout: false,
            }],
            ufcs: false,
            type_args: Vec::new(),
            fails: Fails::No,
        }));
        Out::new(self.sema.types.list(kt), call)
    }
}

/// What only build-time code may do (`[decide.build-only-code]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BuildOnly {
    Reads,
    Site,
    Endpoint,
    Secret,
    Model,
    Tool,
}

impl BuildOnly {
    fn name(self) -> &'static str {
        match self {
            BuildOnly::Reads => "reads",
            BuildOnly::Site => "site",
            BuildOnly::Endpoint => "Endpoint",
            BuildOnly::Secret => "Secret",
            BuildOnly::Model => "Model",
            BuildOnly::Tool => "Tool",
        }
    }

    fn tip(self) -> &'static str {
        match self {
            BuildOnly::Reads | BuildOnly::Site => "Call it from `check` or `describe`, or from a function they call.",
            BuildOnly::Endpoint | BuildOnly::Secret | BuildOnly::Model | BuildOnly::Tool => {
                "Make it in a top-level `let` and use that name (a builder field's default too)."
            }
        }
    }
}

/// `[check.build-only]`: `reads` is called by `check` or by a function `check` calls, and by nothing
/// else.
pub(crate) fn check_build_only(src: &crate::source::Sources, sema: &mut Sema) {
    // `through_lets`: whether what a `let` calls counts.
    let close = |sema: &Sema, mut reach: Vec<DeclRef>, through_lets: bool| {
        let mut i = 0;
        while i < reach.len() {
            if through_lets || !matches!(decl_of(src, reach[i]), Decl::Const { .. }) {
                for n in sema.deps.get(&reach[i]).cloned().unwrap_or_default() {
                    if !reach.contains(&n) {
                        reach.push(n);
                    }
                }
            }
            i += 1;
        }
        reach
    };
    // A top-level `let` is computed at build time too (`[decide.build-only-code]`).
    let mut roots = sema.check_deps.clone();
    for &d in sema.deps.keys() {
        if matches!(decl_of(src, d), Decl::Const { .. }) && !roots.contains(&d) {
            roots.push(d);
        }
    }
    let build = close(sema, roots, true);
    // `reads` and `site` count everything a `let` run-time code reads was made with: a builder it holds may carry one
    // of those functions, to be called while the Program plays.
    let run = close(sema, sema.run_deps.clone(), true);
    // A destination is the reverse: `step` reads the `let` that made it, and calls nothing that made it. One a builder's
    // function makes anyway equals no built constant, so no place calls it (`[host.destination]`).
    let run_reading_lets = close(sema, sema.run_deps.clone(), false);
    for (d, file, span, what) in sema.reads_sites.clone() {
        let (name, tip) = (what.name(), what.tip());
        let is_const = matches!(decl_of(src, d), Decl::Const { .. });
        let at_run_time = match what {
            BuildOnly::Reads | BuildOnly::Site => run.contains(&d),
            BuildOnly::Endpoint | BuildOnly::Secret | BuildOnly::Model | BuildOnly::Tool => {
                !is_const && run_reading_lets.contains(&d)
            }
        };
        if at_run_time {
            sema.err(
                file,
                codes::BUILD_ONLY,
                span,
                format!("`{name}` is for build-time code, and this function is also called while the Program plays."),
                match what {
                    BuildOnly::Reads | BuildOnly::Site => "Keep it in functions only `check` and `describe` call.",
                    BuildOnly::Endpoint | BuildOnly::Secret | BuildOnly::Model | BuildOnly::Tool => tip,
                },
            );
        } else if !is_const && !build.contains(&d) {
            sema.err(
                file,
                codes::BUILD_ONLY,
                span,
                format!("`{name}` is for build-time code: `check`, `describe`, and the functions they call."),
                tip,
            );
        }
    }
}
