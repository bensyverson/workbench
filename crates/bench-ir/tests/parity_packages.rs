//! The stage 2 dogfood legs (`scripts/bench-pkg-dogfood/legs/`) through both engines: each leg is
//! built by bench-eval (`Program::build`), then its hooks run on bench-eval (`Program::hook`) and
//! on the IR interpreter, on the Program's builder value and on scripted event inputs, and every
//! run must agree exactly: the value or failure, the trap (kind, file, span, function), the
//! step, depth and cell counts, and the final value of each `inout` (a step's state).

#[path = "package_common/mod.rs"]
mod package_common;

use bench_rt::Val;
use package_common::*;
use std::rc::Rc;

fn list(items: Vec<Val>) -> Val {
    Val::List(Rc::new(items))
}

/// One leg of the playground task: a clock, `init`, empty and busy `step`s, `text` after each.
fn langplay_script(leg: &str) {
    let mut rig = Rig::new(leg);
    let p = rig.p();
    let ev = rig.param_ty("step", 2);
    rig.run("clock", vec![p.clone()]);
    let init = rig.run("init", vec![p.clone()]);
    let mut st = match init.outcome {
        bench_rt::Outcome::Value(v) => v,
        other => panic!("init gave {other:?}"),
    };
    rig.run("text", vec![st.clone(), p.clone()]);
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
            // The sonnet leg's `pick` holds a `Lang`: a host never sends a name the data lacks.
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
        let r = rig.run("step", vec![st.clone(), p.clone(), list(events)]);
        st = r.inouts.into_iter().next().expect("the state");
        rig.run("text", vec![st.clone(), p.clone()]);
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

/// `describe` turns each problem `check` found into a `Report`: run on the problems of the
/// leg's broken Program (`check` itself holds `site`, which is build-time only: below).
fn describe_script(leg: &str, broken: &str) {
    let mut rig = Rig::loose(leg, broken);
    let p = rig.eval_p();
    let run = rig.eval.hook("check", vec![p]).expect("check runs");
    let bench_rt::Outcome::Value(Val::List(found)) = &run.outcome else {
        panic!("check gave {:?}", run.outcome)
    };
    assert!(!found.is_empty(), "{leg}/{broken} has a problem to describe");
    for problem in found.iter() {
        rig.run("describe", vec![problem.clone()]);
    }
}

#[test]
fn langplay_describe_agrees() {
    for leg in ["langplay-sonnet", "langplay-haiku"] {
        describe_script(leg, "broken-example.bench");
    }
}

#[test]
fn check_hooks_that_read_sites_are_build_time_only() {
    for leg in ["langplay-sonnet", "langplay-haiku"] {
        let mut rig = Rig::new(leg);
        let e = rig.lowering("check").clone().expect_err("`site` is build-time only");
        assert!(!e.internal && e.message.contains("site"), "{leg}: {e}");
        // The hooks that run are not refused for it.
        assert!(rig.lowering("init").is_ok(), "{leg}: init lowers");
    }
}

/// The data legs do not lower yet, and every hook is refused for the same first form, never as an
/// internal error: their builder holds lambdas inside union cases (`derive(make)`, `filter(test)`,
/// `group(made)`) that a hook reads at run time, `Cells = [Col<T>: T]` holds values of several
/// types, and `check` reads `site` and `reads` (see the README). This test records the state; a
/// leg that starts to lower fails it, and moves to the agreement tests above.
#[test]
fn data_legs_are_refused_for_a_lambda_held_in_a_union_case() {
    for leg in ["data-sonnet", "data-haiku"] {
        let mut rig = Rig::new(leg);
        for hook in ["init", "step", "text", "check", "describe"] {
            let e = rig.lowering(hook).clone().expect_err("the data legs do not lower yet");
            assert!(
                !e.internal && e.message.contains("function value held in a record, a union case"),
                "{leg} {hook}: {e}"
            );
        }
    }
}

/// Every hook of a leg, run under budgets that run out at each place along the way: the trap's
/// kind, file, span and function and the counts at it agree.
fn cut_budgets(leg: &str) {
    use bench_rt::Budget;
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
        // The state to step is the one a full-budget init gives, as bench-eval holds it.
        let mut full = Rig::new(leg);
        let fp = full.p();
        let st = match full.run("init", vec![fp]).outcome {
            bench_rt::Outcome::Value(v) => v,
            other => panic!("{other:?}"),
        };
        for (hook, args) in [
            ("init", vec![p.clone()]),
            ("step", vec![st.clone(), p.clone(), events]),
            ("text", vec![st.clone(), p.clone()]),
            ("clock", vec![p.clone()]),
        ] {
            if rig.try_run(hook, args).is_err() {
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
