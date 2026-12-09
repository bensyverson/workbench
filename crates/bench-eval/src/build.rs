//! The build (MODULES.md "Build time and run time", `[settle.build-errors]`): every top-level
//! `let` once (Program chains included), then each Program's `check` and `describe`. A trap, or
//! a problem at `.error`, stops the build at the place it names. Then the run-time hooks.

use crate::{Program, run_error, with_stack};
use bench_check::{DeclInfo, DeclRef, FileId, HookInfo, LanguageInfo, TyKind};
use bench_rt::value::Val;
use bench_rt::{Budget, Flow, Outcome, RunError, default_stack_bytes};
use bench_syntax::ast::Decl;
use wb_base::Span;

/// How bad a problem is (`[check.describe]`'s `Level`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// The Program does not build.
    Error,
    /// It builds, and the warning is shown.
    Warning,
}

/// One problem `check` found, as `describe` says it (`[check.describe]`, `[check.code]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// The Program's name: its `let`'s.
    pub program: String,
    /// The problem's case (or enum member) name.
    pub code: String,
    pub level: Level,
    pub message: String,
    pub tip: Option<String>,
    /// The report's `at`, or the Program's `let` when it has none (`[check.no-site]`).
    pub file: FileId,
    pub span: Span,
}

/// Why a build stopped.
#[derive(Debug)]
pub enum BuildError {
    /// A trap while computing a `let` or in `check` or `describe`, or a program that does not check.
    Run(RunError),
    /// Every problem `check` found, when at least one is an error.
    Problems(Vec<Problem>),
}

/// A built workbench: the Program values, ready to run, and the warnings to show.
pub struct Built<'a> {
    pub program: Program<'a>,
    pub warnings: Vec<Problem>,
}

/// What a hook gave, and the final value of each `inout` parameter (`step`'s state) by position.
#[derive(Debug)]
pub struct HookRun {
    pub outcome: Outcome,
    pub inouts: Vec<Val>,
}

/// The Programs of a checked program, in file and declaration order: each top-level `pub let`
/// whose type is a `language`'s root builder (`[settle.program-def]`), or any such `let` of a
/// workbench file. Public so bench-ir lowers the same list the tree engine runs.
pub fn find_programs(ck: &bench_check::Checked) -> Vec<(String, DeclRef)> {
    let mut out = Vec::new();
    for (fi, f) in ck.files.iter().enumerate() {
        if FileId(fi as u32) == ck.core_file {
            continue;
        }
        for (di, d) in f.parsed.file.decls.iter().enumerate() {
            let Decl::Const { head, .. } = d else { continue };
            let Some(DeclInfo::Const { ty }) = f.decls.get(di) else {
                continue;
            };
            let is_root = matches!(ck.types.kind(*ty), TyKind::Record(b) if ck.languages.iter().any(|l| l.root == *b));
            // In a workbench file every top-level `let` of a root builder is a Program, `pub` or not
            // (`[wb.part-let]`).
            let workbench_file = f.parsed.file.uses.iter().any(|u| !u.is_file && u.path == "workbench");
            if (head.public || workbench_file) && is_root {
                let d = DeclRef {
                    file: FileId(fi as u32),
                    index: di as u32,
                };
                out.push((head.name.clone(), d));
            }
        }
    }
    out
}

impl<'a> Program<'a> {
    /// Builds: `Program::new` (every top-level `let`, in dependency order), then `check` and
    /// `describe` on each Program. Problems at `.warning` come back with the built program.
    pub fn build(checked: &'a bench_check::Checked, budget: Budget) -> Result<Built<'a>, BuildError> {
        Program::build_with_params(checked, budget, &[])
    }

    /// `build` with params taking the numbers given (`Program::new_with_params`).
    pub fn build_with_params(
        checked: &'a bench_check::Checked,
        budget: Budget,
        params: &[(DeclRef, Val)],
    ) -> Result<Built<'a>, BuildError> {
        let mut program = Program::new_with_params(checked, budget, params).map_err(BuildError::Run)?;
        let mut problems = Vec::new();
        for (name, d) in program.programs.clone() {
            problems.extend(program.check_one(&name, d).map_err(BuildError::Run)?);
        }
        if problems.iter().any(|p| p.level == Level::Error) {
            return Err(BuildError::Problems(problems));
        }
        Ok(Built {
            program,
            warnings: problems,
        })
    }

    /// The Programs' names, in file and declaration order.
    pub fn programs(&self) -> Vec<String> {
        self.programs.iter().map(|(n, _)| n.clone()).collect()
    }

    /// A Program's builder value: what the hooks get as `p`.
    pub fn program_value(&self, name: &str) -> Option<&Val> {
        let (_, d) = self.programs.iter().find(|(n, _)| n == name)?;
        self.m.consts.get(d)
    }

    /// The root builder of the Program `name`'s language: the scope its views, frames, panels and actions are named in
    /// (`Program::ui_items_of`).
    pub fn root_of(&self, name: &str) -> Option<DeclRef> {
        self.language_of(self.program_decl(name)?).map(|l| l.root)
    }

    /// The `let` of the Program `name`.
    pub fn program_decl(&self, name: &str) -> Option<DeclRef> {
        self.programs.iter().find(|(n, _)| n == name).map(|(_, d)| *d)
    }

    /// Where a chain item was written: the file and span a builder value's site id names (the
    /// hidden item-sites field of a builder value, `[value.fields]`). `None` for the `-1` a chain
    /// built at run time gets.
    pub fn site_span(&self, id: i64) -> Option<(FileId, Span)> {
        usize::try_from(id).ok().and_then(|i| self.m.sites.get(i)).copied()
    }

    /// Calls the hook `hook` of the language whose `language` block is `language`, where `hook`
    /// finds the first language that has it. A composition reads each part's own `clock`.
    pub fn hook_of(&mut self, language: DeclRef, hook: &str, args: Vec<Val>) -> Result<HookRun, RunError> {
        let ck = self.m.ck;
        let found = ck
            .languages
            .iter()
            .find(|l| l.decl == language)
            .and_then(|l| l.hooks.iter().find(|h| h.name == hook).map(|h| (l, h)));
        let Some((lang, h)) = found else {
            return Err(RunError::NoSuchFunction(hook.to_string()));
        };
        self.hook_full(lang, h, args)
    }

    fn language_of(&self, d: DeclRef) -> Option<&'a LanguageInfo> {
        let ck = self.m.ck;
        let Some(DeclInfo::Const { ty }) = ck.decl(d) else {
            return None;
        };
        let TyKind::Record(b) = ck.types.kind(*ty) else {
            return None;
        };
        ck.languages.iter().find(|l| l.root == *b)
    }

    /// Runs `check`, then `describe` on each problem, for one Program.
    fn check_one(&mut self, name: &str, d: DeclRef) -> Result<Vec<Problem>, RunError> {
        let ck = self.m.ck;
        let Some(lang) = self.language_of(d) else {
            return Ok(Vec::new());
        };
        let Some(check) = lang.hooks.iter().find(|h| h.name == "check") else {
            return Ok(Vec::new());
        };
        let describe = lang.hooks.iter().find(|h| h.name == "describe");
        let p = self.m.consts.get(&d).cloned().unwrap_or(Val::Unit);
        let at_let = (d.file, ck.file(d.file).parsed.file.decls[d.index as usize].head().span);
        let found = match &self.hook_in(lang, check, vec![p])? {
            Outcome::Value(Val::List(xs)) => xs.clone(),
            _ => return Ok(Vec::new()),
        };
        let mut out = Vec::new();
        for e in found.iter() {
            let code = match e {
                Val::Case(r) => match ck.decl(r.decl) {
                    Some(DeclInfo::Union { cases }) => cases[r.index as usize].name.clone(),
                    _ => String::new(),
                },
                Val::Enum(decl, i) => match ck.decl(*decl) {
                    Some(DeclInfo::Enum { members }) => members[*i as usize].clone(),
                    _ => String::new(),
                },
                _ => String::new(),
            };
            let mut problem = Problem {
                program: name.to_string(),
                code: code.clone(),
                level: Level::Error,
                message: code,
                tip: None,
                file: at_let.0,
                span: at_let.1,
            };
            if let Some(h) = describe
                && let Outcome::Value(Val::Record(report)) = &self.hook_in(lang, h, vec![e.clone()])?
            {
                // `record Report { level, message, tip, at }` (`[check.describe]`).
                let f = &report.fields;
                if matches!(f.first(), Some(Val::Enum(_, 1))) {
                    problem.level = Level::Warning;
                }
                if let Some(Val::Str(m)) = f.get(1) {
                    problem.message = m.to_string();
                }
                if let Some(Val::Str(t)) = f.get(2) {
                    problem.tip = Some(t.to_string());
                }
                if let Some(Val::Record(site)) = f.get(3)
                    && let Some(&(file, span)) = usize::try_from(site.fields[0].as_int())
                        .ok()
                        .and_then(|i| self.m.sites.get(i))
                {
                    (problem.file, problem.span) = (file, span);
                }
            }
            out.push(problem);
        }
        Ok(out)
    }

    /// Calls a hook of the (first) language that has it: `init`, `step`, `text`, `clock`, or the
    /// build-time `check` and `describe`. Each call starts with the full budget.
    pub fn hook(&mut self, hook: &str, args: Vec<Val>) -> Result<HookRun, RunError> {
        let ck = self.m.ck;
        let found = ck
            .languages
            .iter()
            .find_map(|l| l.hooks.iter().find(|h| h.name == hook).map(|h| (l, h)));
        let Some((lang, h)) = found else {
            return Err(RunError::NoSuchFunction(hook.to_string()));
        };
        self.hook_full(lang, h, args)
    }

    fn hook_in(&mut self, lang: &LanguageInfo, h: &HookInfo, args: Vec<Val>) -> Result<Outcome, RunError> {
        self.hook_full(lang, h, args).map(|r| r.outcome)
    }

    fn hook_full(&mut self, lang: &LanguageInfo, h: &HookInfo, args: Vec<Val>) -> Result<HookRun, RunError> {
        if args.len() != h.sig.params.len() {
            return Err(RunError::Arity {
                expected: h.sig.params.len(),
                got: args.len(),
            });
        }
        let budget = self.budget;
        let bytes = self.declared.unwrap_or_else(|| default_stack_bytes(&budget));
        let site = (lang.decl.file, Span::new(0, 0));
        let r = with_stack(bytes, || {
            self.m.reset(budget);
            self.m.set_stack_bytes(bytes);
            let called = self.m.call_hook(lang.decl, h, args, site);
            let inouts = called.inouts.into_iter().map(|(_, v)| v).collect();
            match called.r {
                Ok(v) => Ok(HookRun {
                    outcome: Outcome::Value(v),
                    inouts,
                }),
                Err(Flow::Fail(v) | Flow::Raise(v)) => Ok(HookRun {
                    outcome: Outcome::Failed(v),
                    inouts,
                }),
                Err(f) => Err(run_error(f)),
            }
        });
        r.map_err(|e| self.named(e))
    }
}
