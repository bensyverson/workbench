//! The stage 2 dogfood legs (`scripts/bench-pkg-dogfood/legs/`) on the LIR engine: bench-ir's
//! `parity_packages.rs` scripts, with each hook also run compiled and held to bench-eval (the
//! value or failure, the trap's kind, file, span and function, the step, depth and cell counts and
//! every `inout`'s final value), no block live after a result is read out. The Rig and the legs
//! are bench-ir's (`package_common`, included by path); each call still agrees on the IR
//! interpreter first. A hook the lowering refuses is run by the other engines alone and counted by
//! form (printed; `a_leg_compiles_what_it_can` holds the count).

use crate::package_common;

use bench_eval::HookRun;
use bench_ir::interp::Interp;
use bench_lir::lower::LirEngine;
use bench_rt::{Budget, Engine, Outcome, RunError, Val};
use package_common::*;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Mutex;

/// Hooks the lowering compiled and ones it refused (by form), over every test in this binary.
static STATS: Mutex<(usize, BTreeMap<String, usize>)> = Mutex::new((0, BTreeMap::new()));

fn list(items: Vec<Val>) -> Val {
    Val::List(Rc::new(items))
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

fn line_lir(r: &Result<Outcome, RunError>, inouts: &[(usize, Val)]) -> String {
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

/// The LIR engine's account of `hook`, or `None` when the hook is not compiled.
fn lir_account(rig: &mut Rig, hook: &str, args: &[Val]) -> Option<String> {
    let (ck, budget, marker) = (rig.ck, rig.budget, rig.p());
    let prog = rig.lowering(hook).as_ref().unwrap_or_else(|e| panic!("{hook}: {e}"));
    let ir_p = Interp::new(prog)
        .expect("builds")
        .with_checked(ck)
        .program_value()
        .expect("the Program's value");
    let engine = LirEngine::new(prog, &[hook]);
    let mut e = match engine {
        Ok(e) => e.with_checked(ck),
        Err(n) => {
            *STATS.lock().expect("stats").1.entry(n.form.clone()).or_default() += 1;
            return None;
        }
    };
    STATS.lock().expect("stats").0 += 1;
    let bound: Vec<Val> = args
        .iter()
        .map(|a| {
            if a.show() == marker.show() {
                ir_p.clone()
            } else {
                a.clone()
            }
        })
        .collect();
    let ex = e.execute(hook, bound, budget);
    if let Some(live) = e.live_blocks() {
        assert_eq!(live, 0, "{hook}: {live} block(s) live after the result was read out");
    }
    Some(account(line_lir(&ex.result, e.inouts()), ex.counts))
}

/// Runs `hook` on bench-eval and the IR interpreter (which must agree), then on the LIR engine.
fn try_run(rig: &mut Rig, hook: &str, args: Vec<Val>) -> Result<HookRun, RunError> {
    let tree = rig.try_run(hook, args.clone());
    let counts = rig.eval.counts();
    let want = account(line_tree(&tree), counts);
    if let Some(got) = lir_account(rig, hook, &args)
        && want != got
    {
        let at = want.bytes().zip(got.bytes()).take_while(|(a, b)| a == b).count();
        let around = |t: &str| t[at.saturating_sub(120)..(at + 200).min(t.len())].to_string();
        panic!(
            "{hook}: tree vs lir differ at byte {at}:\n  tree {:?}\n  lir  {:?}",
            around(&want),
            around(&got)
        );
    }
    tree
}

fn run(rig: &mut Rig, hook: &str, args: Vec<Val>) -> HookRun {
    try_run(rig, hook, args).expect("the tree ran")
}

fn langplay_script(leg: &str) {
    let mut rig = Rig::new(leg);
    let p = rig.p();
    let ev = rig.param_ty("step", 2);
    run(&mut rig, "clock", vec![p.clone()]);
    let init = run(&mut rig, "init", vec![p.clone()]);
    let mut st = match init.outcome {
        Outcome::Value(v) => v,
        other => panic!("init gave {other:?}"),
    };
    run(&mut rig, "text", vec![st.clone(), p.clone()]);
    let steps = vec![
        vec![],
        vec![
            rig.case(ev, "source", vec![s("1 + 2")]),
            rig.case(ev, "select", vec![Val::Int(3)]),
            rig.case(ev, "depth", vec![Val::F64(100.4)]),
        ],
        vec![
            rig.case(ev, "pick", vec![s("json"), Val::Int(99)]),
            rig.case(ev, "grammar", vec![s("start = 'x'")]),
            rig.case(ev, "simplify", vec![Val::Bool(false)]),
            rig.case(
                ev,
                "pick",
                vec![s(if leg.ends_with("haiku") { "nolang" } else { "bf" }), Val::Int(0)],
            ),
            rig.case(ev, "depth", vec![Val::F64(f64::NAN)]),
            rig.case(ev, "depth", vec![Val::F64(0.5)]),
        ],
    ];
    for events in steps {
        let r = run(&mut rig, "step", vec![st.clone(), p.clone(), list(events)]);
        st = r.inouts.into_iter().next().expect("the state");
        run(&mut rig, "text", vec![st.clone(), p.clone()]);
    }
}

#[test]
fn langplay_sonnet_hooks_agree() {
    langplay_script("langplay-sonnet");
}

#[test]
fn langplay_haiku_hooks_agree() {
    langplay_script("langplay-haiku");
}

fn describe_script(leg: &str, broken: &str) {
    let mut rig = Rig::loose(leg, broken);
    let p = rig.eval_p();
    let found = rig.eval.hook("check", vec![p]).expect("check runs");
    let Outcome::Value(Val::List(found)) = &found.outcome else {
        panic!("check gave {:?}", found.outcome)
    };
    assert!(!found.is_empty(), "{leg}/{broken} has a problem to describe");
    for problem in found.iter() {
        run(&mut rig, "describe", vec![problem.clone()]);
    }
}

#[test]
fn langplay_describe_agrees() {
    for leg in ["langplay-sonnet", "langplay-haiku"] {
        describe_script(leg, "broken-example.bench");
    }
}

fn has_hook(rig: &Rig, hook: &str) -> bool {
    rig.ck.languages.iter().any(|l| l.hooks.iter().any(|h| h.name == hook))
}

fn data_script(leg: &str) {
    let mut rig = Rig::new(leg);
    let p = rig.p();
    let ev = rig.param_ty("step", 2);
    if has_hook(&rig, "clock") {
        run(&mut rig, "clock", vec![p.clone()]);
    }
    let init = run(&mut rig, "init", vec![p.clone()]);
    let mut st = match init.outcome {
        Outcome::Value(v) => v,
        other => panic!("init gave {other:?}"),
    };
    run(&mut rig, "text", vec![st.clone(), p.clone()]);
    let steps = vec![
        vec![],
        vec![rig.record(ev, vec![s("monthly"), Val::Int(0)])],
        vec![
            rig.record(ev, vec![s("big"), Val::Int(2)]),
            rig.record(ev, vec![s("orders"), Val::Int(1)]),
            rig.record(ev, vec![s("monthly"), Val::Int(9999)]),
            rig.record(ev, vec![s("monthly"), Val::Int(-1)]),
            rig.record(ev, vec![s("monthly"), Val::Int(3)]),
        ],
    ];
    for events in steps {
        let r = run(&mut rig, "step", vec![st.clone(), p.clone(), list(events)]);
        st = r.inouts.into_iter().next().expect("the state");
        run(&mut rig, "text", vec![st.clone(), p.clone()]);
    }
}

#[test]
fn data_sonnet_hooks_agree() {
    data_script("data-sonnet");
}

#[test]
fn data_haiku_hooks_agree() {
    data_script("data-haiku");
}

#[test]
fn data_describe_agrees() {
    for leg in ["data-sonnet", "data-haiku"] {
        for broken in [
            "broken-chart.bench",
            "broken-cycle.bench",
            "broken-header.bench",
            "broken-step.bench",
            "broken-unused.bench",
        ] {
            describe_script(leg, broken);
        }
    }
}

/// Every hook of a leg, run under budgets that run out at each place along the way.
fn cut_budgets(leg: &str) {
    let mut traps = 0;
    let mut budgets = Vec::new();
    for steps in 0..14 {
        budgets.push(Budget {
            steps,
            ..Budget::default()
        });
    }
    for depth in 0..4 {
        budgets.push(Budget {
            depth,
            ..Budget::default()
        });
    }
    for cells in (0..120).step_by(7) {
        budgets.push(Budget {
            cells,
            ..Budget::default()
        });
    }
    for b in budgets {
        let mut rig = Rig::new(leg).with_budget(b);
        let p = rig.p();
        let ev = rig.param_ty("step", 2);
        let events = list(vec![
            rig.case(ev, "source", vec![s("1 + 2")]),
            rig.case(ev, "simplify", vec![Val::Bool(false)]),
        ]);
        let mut full = Rig::new(leg);
        let fp = full.p();
        let st = match run(&mut full, "init", vec![fp]).outcome {
            Outcome::Value(v) => v,
            other => panic!("{other:?}"),
        };
        for (hook, args) in [
            ("init", vec![p.clone()]),
            ("step", vec![st.clone(), p.clone(), events]),
            ("text", vec![st.clone(), p.clone()]),
            ("clock", vec![p.clone()]),
        ] {
            if try_run(&mut rig, hook, args).is_err() {
                traps += 1;
            }
        }
    }
    assert!(traps > 20, "{leg}: the budgets cut {traps} runs short");
}

#[test]
fn langplay_hooks_trap_alike_under_cut_budgets() {
    cut_budgets("langplay-sonnet");
    cut_budgets("langplay-haiku");
}

#[test]
fn data_hooks_trap_alike_under_cut_budgets() {
    for leg in ["data-sonnet", "data-haiku"] {
        let mut full = Rig::new(leg);
        let fp = full.p();
        let st = match run(&mut full, "init", vec![fp]).outcome {
            Outcome::Value(v) => v,
            other => panic!("{other:?}"),
        };
        let mut budgets = Vec::new();
        for steps in [0, 1, 2, 3, 5, 8, 13, 40, 120, 400, 1000, 1700, 2400, 3000, 3200, 3290] {
            budgets.push(Budget {
                steps,
                ..Budget::default()
            });
        }
        for depth in 0..8 {
            budgets.push(Budget {
                depth,
                ..Budget::default()
            });
        }
        for cells in (0..7600).step_by(397) {
            budgets.push(Budget {
                cells,
                ..Budget::default()
            });
        }
        let (mut traps, mut ran) = (0, 0);
        for b in budgets {
            let Some(mut rig) = Rig::new(leg).try_with_budget(b) else {
                continue;
            };
            let p = rig.p();
            let ev = rig.param_ty("step", 2);
            let events = list(vec![
                rig.record(ev, vec![s("monthly"), Val::Int(1)]),
                rig.record(ev, vec![s("big"), Val::Int(0)]),
            ]);
            for (hook, args) in [
                ("init", vec![p.clone()]),
                ("step", vec![st.clone(), p.clone(), events]),
                ("text", vec![st.clone(), p.clone()]),
            ] {
                ran += 1;
                if try_run(&mut rig, hook, args).is_err() {
                    traps += 1;
                }
            }
        }
        assert!(ran > 30 && traps > 30, "{leg}: {traps} of {ran} runs were cut short");
    }
}

/// `[typed.value]`: two values a kind of five types holds, read by one name from two rows, order as
/// their type does (`false` first for bools) on the LIR engine as on bench-eval.
#[test]
fn typed_name_values_of_every_form_order_alike_compiled() {
    let module = "name Col<T in int, f64, Char, bool, String> shared
pub type Cells = [Col<T>: T]
pub union Decl { a(c: new Col<int>), b(c: new Col<bool>), f(c: new Col<String>), g(c: new Col<f64>), h(c: new Col<Char>) }
record State { row: Cells, two: Cells, n: String }
pub builder Sheet { column: [Decl min 1] }
fn declared(d: Decl) -> Col {
  return match d {
    .a(c) => c
    .b(c) => c
    .f(c) => c
    .g(c) => c
    .h(c) => c
  }
}
pub language Sheet {
  fn init(p: Sheet) -> State {
    var row: Cells = []
    var two: Cells = []
    for d in p.column {
      match d {
        .a(c) => { row[c] = 7
          two[c] = 9 }
        .b(c) => { row[c] = true
          two[c] = false }
        .f(c) => { row[c] = \"s\"
          two[c] = \"r\" }
        .g(c) => { row[c] = 7.0
          two[c] = -1.5 }
        .h(c) => { row[c] = 'z'
          two[c] = 'a' }
      }
    }
    return State(row: row, two: two, n: \"\")
  }
  fn step(st: inout State, p: Sheet, ks: [int max 8]) {
    let cols = p.column.map(declared)
    var out = \"\"
    for i in ks {
      let c = cols[i]
      let a = st.row[c]
      let b = st.two[c]
      if a != none && b != none {
        out += \"{i}:{a == b}{a < b}{a <= b}{b < a}{b <= a}{a == a} \"
      }
    }
    st.n = out
  }
  fn text(st: State, p: Sheet) -> String { return st.n }
}
";
    let progs = "use \"m.bench\" { Sheet }\npub let a = Sheet().a(w).b(x).f(y).g(z).h(q)\n";
    let mut rig = Rig::source(progs, &[("m.bench", module)]);
    rig.name = "a".to_string();
    let p = rig.p();
    let Outcome::Value(st) = run(&mut rig, "init", vec![p.clone()]).outcome else {
        panic!("init failed")
    };
    let ks = Val::List(Rc::new((0..5).map(Val::Int).collect()));
    let h = run(&mut rig, "step", vec![st, p.clone(), ks]);
    let st = h.inouts.into_iter().next().expect("state");
    let Outcome::Value(out) = run(&mut rig, "text", vec![st, p]).outcome else {
        panic!("text failed")
    };
    let text = out.show();
    assert!(text.contains("1:falsefalsefalsetruetruetrue"), "{text}");
    assert!(text.contains("0:falsetruetruefalsefalsetrue"), "{text}");
}

/// `{<v>}` of a typed name's value prints its payload, whatever its type, and a value written under
/// an untyped name that carries another type traps `name-type`: compiled as on bench-eval, at the
/// default budget and with cells cut one short.
#[test]
fn typed_name_values_print_and_are_checked_on_write_compiled() {
    let module = "name Col<T in int, f64, Char, bool, String> shared
pub type Cells = [Col<T>: T]
pub union Decl { a(c: new Col<int>), b(c: new Col<bool>), f(c: new Col<String>), g(c: new Col<f64>), h(c: new Col<Char>) }
record State { row: Cells, n: String }
pub builder Sheet { column: [Decl min 1] }
fn declared(d: Decl) -> Col {
  return match d {
    .a(c) => c
    .b(c) => c
    .f(c) => c
    .g(c) => c
    .h(c) => c
  }
}
pub language Sheet {
  fn init(p: Sheet) -> State {
    var row: Cells = []
    for d in p.column {
      match d {
        .a(c) => { row[c] = -7 }
        .b(c) => { row[c] = true }
        .f(c) => { row[c] = \"s\" }
        .g(c) => { row[c] = 0.1 }
        .h(c) => { row[c] = 'z' }
      }
    }
    return State(row: row, n: \"\")
  }
  fn step(st: inout State, p: Sheet, ks: [int max 8]) {
    let cols = p.column.map(declared)
    var out = \"\"
    for i in ks {
      if i < 5 {
        let v = st.row[cols[i]]
        if v != none { out += \"{v};\" }
      } else {
        let w = st.row[cols[i - 5]]
        if w != none { st.row[cols[0]] = w }
      }
    }
    st.n = out
  }
  fn text(st: State, p: Sheet) -> String { return st.n }
}
";
    let progs = "use \"m.bench\" { Sheet }\npub let a = Sheet().a(w).b(x).f(y).g(z).h(q)\n";
    let mut rig = Rig::source(progs, &[("m.bench", module)]);
    rig.name = "a".to_string();
    let p = rig.p();
    let Outcome::Value(st) = run(&mut rig, "init", vec![p.clone()]).outcome else {
        panic!("init failed")
    };
    let keys = |ks: &[i64]| list(ks.iter().map(|k| Val::Int(*k)).collect());
    let h = run(&mut rig, "step", vec![st.clone(), p.clone(), keys(&[0, 1, 2, 3, 4, 5])]);
    let after = h.inouts.into_iter().next().expect("state");
    let Outcome::Value(out) = run(&mut rig, "text", vec![after, p.clone()]).outcome else {
        panic!("text failed")
    };
    assert_eq!(out.show(), "\"-7;true;s;0.1;z;\"");
    // A `bool`, a string, a float or a character under the `int` column's name traps.
    for k in 6..10 {
        let got = try_run(&mut rig, "step", vec![st.clone(), p.clone(), keys(&[k])]);
        assert!(
            trap_line(&got.expect_err("a name-type trap")).starts_with("trap name-type"),
            "{k}"
        );
    }
    let (budget, cells) = (rig.budget, rig.eval.counts().cells);
    rig = rig.with_budget(Budget {
        cells: cells.saturating_sub(1),
        ..budget
    });
    let _ = try_run(&mut rig, "step", vec![st, p.clone(), keys(&[0, 1, 2, 3, 4])]);
}

/// Runs last by name: what the other tests in this binary compiled and refused is printed (run
/// the binary with `--nocapture --test-threads=1` for the whole count).
#[test]
fn zz_a_leg_compiles_what_it_can() {
    langplay_script("langplay-sonnet");
    data_script("data-sonnet");
    let stats = STATS.lock().expect("stats");
    println!("hooks compiled {}; refused by form: {:?}", stats.0, stats.1);
    assert!(stats.0 > 0, "no hook of any leg compiled: {:?}", stats.1);
    // Every hook of these two scripts compiles (696 across the binary when this was written): a
    // refusal here would silently turn a compiled-vs-eval comparison into a no-op.
    assert!(stats.1.is_empty(), "hooks the lowering refused: {:?}", stats.1);
}
