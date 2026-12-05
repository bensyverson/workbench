#![allow(dead_code)]
//! The stage 2 dogfood legs (`scripts/bench-pkg-dogfood/legs/`) as checked packages, built by
//! bench-eval, with the hooks' inputs the tests script.

use bench_check::{Checked, DeclInfo, MemorySources, TyId, TyKind, check};
use bench_eval::{Budget, HookRun, Program as EvalProgram};
use bench_ir::interp::Interp;
use bench_ir::{LowerError, lower_program, verify};
use bench_rt::{Engine, Outcome, RunError, Val};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub const LEGS: [&str; 4] = ["langplay-sonnet", "langplay-haiku", "data-sonnet", "data-haiku"];

pub fn leg_dir(leg: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/bench-pkg-dogfood/legs")
        .join(leg)
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// A leg's files as the checker's provider: its `.bench` files, its `data/`, and `packages/*/`
/// as the manifest packages `use "<name>"` finds.
pub fn sources(leg: &str) -> MemorySources {
    let dir = leg_dir(leg);
    let mut m = MemorySources::new();
    for e in std::fs::read_dir(&dir).expect("leg dir") {
        let p = e.expect("entry").path();
        if p.extension().is_some_and(|x| x == "bench") {
            let name = p.file_name().and_then(|n| n.to_str()).expect("name").to_string();
            m = m.with_file(&name, &read(&p));
        }
    }
    if let Ok(rd) = std::fs::read_dir(dir.join("data")) {
        let mut files: Vec<PathBuf> = rd.map(|e| e.expect("entry").path()).collect();
        files.sort();
        for p in files {
            let name = p.file_name().and_then(|n| n.to_str()).expect("name");
            m = m.with_data_file(&format!("data/{name}"), &std::fs::read(&p).expect("read"));
        }
    }
    if let Ok(rd) = std::fs::read_dir(dir.join("packages")) {
        for e in rd {
            let pd = e.expect("entry").path();
            let pname = pd.file_name().and_then(|n| n.to_str()).expect("name").to_string();
            let mut files: Vec<(String, String)> = Vec::new();
            for f in std::fs::read_dir(&pd).expect("pkg") {
                let fp = f.expect("entry").path();
                if fp.extension().is_some_and(|x| x == "bench") {
                    let fname = fp.file_name().and_then(|n| n.to_str()).expect("name").to_string();
                    files.push((fname, read(&fp)));
                }
            }
            let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
            m = m.with_package_files(&pname, &refs);
        }
    }
    m
}

/// A leg's Program file, checked. Leaked: bench-eval's program borrows it.
pub fn checked_leg(leg: &str, entry: &str) -> &'static Checked {
    let text = read(&leg_dir(leg).join(entry));
    let ck = check(entry, &text, &sources(leg));
    assert!(
        ck.ok(),
        "{leg}/{entry} does not check: {:?}",
        ck.diagnostics
            .iter()
            .map(|d| d.diagnostic.message.clone())
            .collect::<Vec<_>>()
    );
    Box::leak(Box::new(ck))
}

/// A leg's Program file.
pub fn program_file(leg: &str) -> &'static str {
    if leg.starts_with("langplay") {
        "playground.bench"
    } else {
        "sales.bench"
    }
}

/// A leg built by bench-eval, and its hooks lowered one entry at a time (a hook that does not
/// lower says so, and the others still run).
pub struct Rig {
    pub ck: &'static Checked,
    pub eval: EvalProgram<'static>,
    pub name: String,
    /// The budget each hook runs under, on both engines.
    pub budget: Budget,
    lowered: HashMap<String, Result<bench_ir::Program, LowerError>>,
}

impl Rig {
    pub fn new(leg: &str) -> Rig {
        let ck = checked_leg(leg, program_file(leg));
        let built = EvalProgram::build(ck, Budget::default())
            .ok()
            .unwrap_or_else(|| panic!("{leg} does not build"));
        let name = built.program.programs().remove(0);
        Rig {
            ck,
            eval: built.program,
            name,
            budget: Budget::default(),
            lowered: HashMap::new(),
        }
    }

    /// The same workbench with every hook run under `budget` (bench-eval's lets are computed
    /// again under it, with no check run).
    pub fn with_budget(mut self, budget: Budget) -> Rig {
        self.eval = EvalProgram::new(self.ck, budget).expect("lets compute under the budget");
        self.budget = budget;
        self
    }

    /// Like [`Rig::with_budget`]; `None` when the budget is too small to compute the lets.
    pub fn try_with_budget(mut self, budget: Budget) -> Option<Rig> {
        self.eval = EvalProgram::new(self.ck, budget).ok()?;
        self.budget = budget;
        Some(self)
    }

    /// A workbench written in the test: the entry file's text and the files beside it, built by
    /// bench-eval (the entry's first Program is the one run).
    pub fn source(entry: &str, files: &[(&str, &str)]) -> Rig {
        Rig::source_data(entry, files, &[])
    }

    /// Like [`Rig::source`], with data files (`data/<name>`) beside them.
    pub fn source_data(entry: &str, files: &[(&str, &str)], data: &[(&str, &str)]) -> Rig {
        let mut m = MemorySources::new();
        for (p, t) in data {
            m = m.with_data_file(p, t.as_bytes());
        }
        for (p, t) in files {
            m = m.with_file(p, &format!("bench 1\n{t}\n"));
        }
        let ck = check("main.bench", &format!("bench 1\n{entry}\n"), &m);
        assert!(
            ck.ok(),
            "does not check: {:?}",
            ck.diagnostics
                .iter()
                .map(|d| d.diagnostic.message.clone())
                .collect::<Vec<_>>()
        );
        let ck: &'static Checked = Box::leak(Box::new(ck));
        let Ok(built) = EvalProgram::build(ck, Budget::default()) else {
            panic!("the workbench does not build")
        };
        let name = built.program.programs().remove(0);
        Rig {
            ck,
            eval: built.program,
            name,
            budget: Budget::default(),
            lowered: HashMap::new(),
        }
    }

    /// A leg's other Program file (a `broken-*.bench`), its lets computed but its `check` not
    /// run by the build, so a test can run `check` and `describe` on the problems it finds.
    pub fn loose(leg: &str, file: &str) -> Rig {
        let ck = checked_leg(leg, file);
        let eval = EvalProgram::new(ck, Budget::default()).expect("lets compute");
        let name = eval.programs().remove(0);
        Rig {
            ck,
            eval,
            name,
            budget: Budget::default(),
            lowered: HashMap::new(),
        }
    }

    /// A stand-in for the Program's builder value in the arguments of `run`: each engine is
    /// given its own (bench-eval's, hidden parts and function fields included; the IR's, as the
    /// lowered program holds it).
    pub fn p(&self) -> Val {
        s(P_MARKER)
    }

    /// bench-eval's own builder value, for a call made on bench-eval alone.
    pub fn eval_p(&self) -> Val {
        self.eval.program_value(&self.name).expect("program value").clone()
    }

    /// The IR of one hook, lowered alone (and verified).
    pub fn lowering(&mut self, hook: &str) -> &Result<bench_ir::Program, LowerError> {
        let ck = self.ck;
        let name = self.name.clone();
        self.lowered.entry(hook.to_string()).or_insert_with(|| {
            let p = lower_program(ck, &name, &[hook])?;
            let found = verify(&p);
            assert!(
                found.is_empty(),
                "verifier on {hook}: {:?}",
                found.iter().map(|f| f.to_string()).collect::<Vec<_>>()
            );
            Ok(p)
        })
    }

    /// The type of hook `hook`'s parameter `i`.
    pub fn param_ty(&self, hook: &str, i: usize) -> TyId {
        let h = self
            .ck
            .languages
            .iter()
            .find_map(|l| l.hooks.iter().find(|h| h.name == hook))
            .expect("hook");
        h.sig.params[i].ty
    }

    /// A case of the union that is the item of the list type `list_ty`, by case name.
    pub fn case(&self, list_ty: TyId, case: &str, fields: Vec<Val>) -> Val {
        let TyKind::List { elem, .. } = self.ck.types.kind(list_ty) else {
            panic!("not a list type")
        };
        let TyKind::Union(d) = self.ck.types.kind(*elem) else {
            panic!("not a union")
        };
        let Some(DeclInfo::Union { cases }) = self.ck.decl(*d) else {
            panic!("no cases")
        };
        let index = cases.iter().position(|c| c.name == case).expect("case") as u32;
        Val::Case(Rc::new(bench_rt::value::Rec {
            decl: *d,
            index,
            fields,
        }))
    }

    /// An item of the list type `list_ty` that is a record, from its fields in declaration order.
    pub fn record(&self, list_ty: TyId, fields: Vec<Val>) -> Val {
        let TyKind::List { elem, .. } = self.ck.types.kind(list_ty) else {
            panic!("not a list type")
        };
        let TyKind::Record(d) = self.ck.types.kind(*elem) else {
            panic!("not a record")
        };
        Val::Record(Rc::new(bench_rt::value::Rec {
            decl: *d,
            index: 0,
            fields,
        }))
    }

    /// Runs `hook` on both engines and fails on any difference: the value or failure, the trap
    /// (kind, file, span, function), the step, depth and cell counts, and every `inout`'s final
    /// value (a value compares by its debug form, which tells `-0.0` from `0.0`). Returns
    /// bench-eval's run, whose `inouts` are the next call's state.
    pub fn run(&mut self, hook: &str, args: Vec<Val>) -> HookRun {
        self.try_run(hook, args).expect("the tree ran")
    }

    /// Like [`Rig::run`], and a trap or error both engines gave is returned.
    pub fn try_run(&mut self, hook: &str, args: Vec<Val>) -> Result<HookRun, RunError> {
        let eval_p = self.eval.program_value(&self.name).expect("program value").clone();
        let bind = |p: &Val| -> Vec<Val> {
            args.iter()
                .map(|a| match a {
                    Val::Str(t) if t.as_str() == P_MARKER => p.clone(),
                    other => other.clone(),
                })
                .collect()
        };
        let tree = self.eval.hook(hook, bind(&eval_p));
        let counts = self.eval.counts();
        let ck = self.ck;
        let budget = self.budget;
        let p = match self.lowering(hook) {
            Ok(p) => p,
            Err(e) => panic!("{hook} does not lower: {e}"),
        };
        let mut it = Interp::new(p).expect("builds").with_checked(ck);
        let ir_p = it
            .program_value()
            .expect("a program lowered for a Program holds its value");
        let ex = it.execute(hook, bind(&ir_p), budget);
        let want = account(line_tree(&tree), counts);
        let got = account(line_ir(&ex.result, it.inouts()), ex.counts);
        assert_eq!(want, got, "{hook}: tree vs ir");
        tree
    }
}

fn outcome(o: &Outcome) -> String {
    match o {
        Outcome::Value(v) => format!("value {v:?}"),
        Outcome::Failed(v) => format!("failed {v:?}"),
    }
}

fn trap_line(e: &RunError) -> String {
    match e {
        RunError::Trap(t) => format!("trap {} {:?} {:?} in `{}`", t.kind.code(), t.file, t.span, t.function),
        other => format!("error {other:?}"),
    }
}

fn line_tree(r: &Result<HookRun, RunError>) -> String {
    match r {
        Ok(h) => format!("{}; inouts {:?}", outcome(&h.outcome), h.inouts),
        Err(e) => trap_line(e),
    }
}

fn line_ir(r: &Result<Outcome, RunError>, inouts: &[(usize, Val)]) -> String {
    match r {
        Ok(o) => format!(
            "{}; inouts {:?}",
            outcome(o),
            inouts.iter().map(|(_, v)| v).collect::<Vec<_>>()
        ),
        Err(e) => trap_line(e),
    }
}

fn account(line: String, c: bench_rt::Counts) -> String {
    format!("{line}; steps {} depth {} cells {}", c.steps, c.depth, c.cells)
}

const P_MARKER: &str = "\u{0}the Program";

pub fn s(text: &str) -> Val {
    Val::Str(Rc::new(text.to_string()))
}
