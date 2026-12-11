//! The IR interpreter's own contracts: no host recursion, copy-on-write through borrows, the trace
//! hook, never a panic, and the entry call.

use crate::run_common;

use bench_ir::interp::{Event, Interp, NoTrace, NodeRef, Tracer};
use bench_ir::*;
use bench_rt::{Budget, Engine, Outcome, RunError, Val};
use run_common::*;
use std::time::Instant;

/// Runs `f` on a thread with a `bytes` stack, giving what it returns.
fn on_stack<T: Send>(bytes: usize, f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(bytes)
            .spawn_scoped(s, f)
            .expect("spawns")
            .join()
            .expect("no overflow")
    })
}

const RECURSE: &str = "fn f(n: int) -> int {\n  if n == 0 { return 0 }\n  return 1 + f(n - 1)\n}\n";

#[test]
fn the_full_depth_budget_runs_on_a_256_kib_stack() {
    let src = format!("{RECURSE}fn main() -> int {{ return f(370) }}");
    let c = checked(&src);
    let p = lowered(&c, "main").expect("lowers");
    // main is level 1, f(370) down to f(0) is 371 more: exactly the default depth, 372.
    let got = on_stack(256 << 10, || {
        account(&ir(&c, &p, "main", Vec::new(), Budget::default()))
    });
    assert!(got.starts_with("value 370;") && got.contains("depth 372"), "{got}");
    let want = account(&tree(&c, "main", Vec::new(), Budget::default()));
    assert_eq!(got, want);
}

#[test]
fn one_level_past_the_depth_budget_traps_depth_where_bench_eval_does() {
    let src = format!("{RECURSE}fn main() -> int {{ return f(371) }}");
    let c = checked(&src);
    let p = lowered(&c, "main").expect("lowers");
    let got = on_stack(256 << 10, || {
        account(&ir(&c, &p, "main", Vec::new(), Budget::default()))
    });
    assert!(got.starts_with("trap depth"), "{got}");
    assert_eq!(got, account(&tree(&c, "main", Vec::new(), Budget::default())));
}

#[test]
fn a_depth_budget_of_a_hundred_thousand_is_held_by_the_heap() {
    let src = format!("{RECURSE}fn main() -> int {{ return f(99990) }}");
    let c = checked(&src);
    let p = lowered(&c, "main").expect("lowers");
    let budget = Budget {
        depth: 100_000,
        ..Budget::default()
    };
    let got = on_stack(256 << 10, || account(&ir(&c, &p, "main", Vec::new(), budget)));
    assert!(got.starts_with("value 99990;"), "{got}");
}

#[test]
fn an_expression_two_hundred_thousand_levels_deep_runs_on_a_small_stack() {
    let mut p = Program {
        files: vec!["t.bench".into()],
        ..Program::default()
    };
    let i32_ = p.types.int(IntTy::I32);
    let span = SrcSpan::new(0, 0, 1);
    let mut b = FuncBuilder::new("deep", i32_, span);
    let mut e = b.expr(i32_, ExprKind::Lit(Value::Int(1)));
    for _ in 0..200_000 {
        let one = b.expr(i32_, ExprKind::Lit(Value::Int(1)));
        // Right deep: every pending value waits on the explicit stack.
        e = b.expr(
            i32_,
            ExprKind::Int {
                op: IntOp::Add,
                ity: IntTy::I32,
                a: one,
                b: Some(e),
            },
        );
    }
    let ret = b.stmt(StmtKind::Return(Some(e)));
    b.body(vec![ret]);
    p.funcs.push(b.finish());
    p.entries.push(("deep".into(), FuncId(0)));
    let got = on_stack(256 << 10, || {
        let mut it = Interp::new(&p).expect("builds");
        let ex = it.execute("deep", Vec::new(), Budget::default());
        let r = account(&ex);
        drop(it);
        r
    });
    assert!(got.starts_with("value 200001;"), "{got}");
}

/// The copies `n` pushes onto one list made, counted by the interpreter (a count, so a loaded
/// machine cannot fail it).
fn push_loop_copies(n: usize) -> u64 {
    let src = format!(
        "fn main() -> int {{ var xs: [int] = []\nfor i in 0 ..< {n} {{ xs.push(xs.count) }}\nreturn xs.count }}"
    );
    let c = checked(&src);
    let p = lowered(&c, "main").expect("lowers");
    let budget = Budget {
        steps: 10_000_000,
        depth: 372,
        cells: 10_000_000,
    };
    let (ex, copies) = ir_copies(&c, &p, "main", budget);
    let got = account(&ex);
    assert!(got.starts_with(&format!("value {n};")), "{got}");
    copies
}

#[test]
fn a_hundred_thousand_pushes_in_a_loop_copy_nothing() {
    // A list held once changes in place: no copy at all. A copy per pass would count `n`.
    assert_eq!(push_loop_copies(100_000), 0);
}

#[test]
fn timed_a_list_set_in_a_nested_place_is_not_copied_each_pass() {
    let n = 100_000;
    let src = format!(
        "record B {{ xs: [int] }}\nfn main() -> int {{ var b = B(xs: [])\nfor i in 0 ..< {n} {{ b.xs.push(i)\nb.xs[0] = i }}\nreturn b.xs.count }}"
    );
    let c = checked(&src);
    let p = lowered(&c, "main").expect("lowers");
    let t = Instant::now();
    let got = account(&ir(&c, &p, "main", Vec::new(), Budget::default()));
    assert!(got.starts_with(&format!("value {n};")), "{got}");
    assert!(t.elapsed().as_secs_f64() < 5.0);
}

// ---- the trace hook ----

type Touched = Vec<(String, String)>;

#[derive(Default)]
struct Log {
    events: Vec<(NodeRef, SrcSpan, Touched)>,
}

impl Tracer for Log {
    const ENABLED: bool = true;
    fn node(&mut self, ev: &Event<'_>) {
        let touched = ev
            .touched
            .iter()
            .map(|(l, v)| (format!("l{}", l.0), v.show()))
            .collect();
        self.events.push((ev.node, ev.span, touched));
    }
}

#[test]
fn the_trace_hook_reports_each_node_with_the_locals_it_touched() {
    let c = checked("fn main() -> int {\n  let a = 2\n  var b = a + 3\n  b = b * 2\n  return b\n}");
    let p = lowered(&c, "main").expect("lowers");
    let mut it = Interp::with_tracer(&p, Log::default()).expect("builds");
    let ex = it.execute("main", Vec::new(), Budget::default());
    assert!(account(&ex).starts_with("value 10;"));
    let log = it.into_tracer();
    let stmts: Vec<_> = log.events.iter().filter(|e| matches!(e.0, NodeRef::Stmt(..))).collect();
    // let a, let b, set b, return: in program order, each with the value of the local it names.
    assert_eq!(stmts.len(), 4, "{:?}", log.events);
    assert_eq!(stmts[0].2, vec![("l0".to_string(), "2".to_string())]);
    assert_eq!(stmts[1].2, vec![("l1".to_string(), "5".to_string())]);
    assert_eq!(stmts[2].2, vec![("l1".to_string(), "10".to_string())]);
    assert!(stmts.windows(2).all(|w| w[0].1.range.start <= w[1].1.range.start));
    // An expression event names the local it read.
    assert!(
        log.events
            .iter()
            .any(|e| matches!(e.0, NodeRef::Expr(..)) && e.2 == vec![("l1".to_string(), "10".to_string())])
    );
}

struct Values(Vec<(NodeRef, Option<String>)>);

impl Tracer for Values {
    fn node(&mut self, ev: &Event<'_>) {
        self.0.push((ev.node, ev.value.map(Val::show)));
    }
}

#[test]
fn an_event_carries_the_value_an_expression_computed_and_a_return_gave() {
    let c = checked("fn main() -> int {\n  let a = 2\n  return a * 5\n}");
    let p = lowered(&c, "main").expect("lowers");
    let mut it = Interp::with_tracer(&p, Values(Vec::new())).expect("builds");
    it.execute("main", Vec::new(), Budget::default());
    let log = it.into_tracer().0;
    let is_expr = |e: &&(NodeRef, Option<String>)| matches!(e.0, NodeRef::Expr(..));
    let exprs: Vec<&str> = log.iter().filter(is_expr).filter_map(|e| e.1.as_deref()).collect();
    assert_eq!(exprs, ["2", "2", "5", "10"]);
    assert_eq!(log.iter().filter(is_expr).count(), 4, "every expression has a value");
    // a return reports the value it gave; a `let` reports none (its local is in `touched`)
    let stmts: Vec<_> = log.iter().filter(|e| matches!(e.0, NodeRef::Stmt(..))).collect();
    assert_eq!(stmts[0].1, None);
    assert_eq!(stmts[1].1.as_deref(), Some("10"));
}

#[test]
fn without_a_tracer_the_hook_is_compiled_out() {
    const { assert!(!NoTrace::ENABLED) };
    let c = checked("fn main() -> int { return 1 }");
    let p = lowered(&c, "main").expect("lowers");
    let mut it = Interp::new(&p).expect("builds");
    assert!(matches!(
        it.execute("main", Vec::new(), Budget::default()).result,
        Ok(Outcome::Value(Val::Int(1)))
    ));
}

// ---- never a panic ----

fn one_fn(build: impl FnOnce(&mut FuncBuilder, TypeId, TypeId)) -> Program {
    let mut p = Program {
        files: vec!["t.bench".into()],
        ..Program::default()
    };
    let i32_ = p.types.int(IntTy::I32);
    let opt = p.types.opt(i32_);
    let mut b = FuncBuilder::new("f", i32_, SrcSpan::new(0, 0, 1));
    build(&mut b, i32_, opt);
    p.funcs.push(b.finish());
    p.entries.push(("f".into(), FuncId(0)));
    p
}

fn internal(p: &Program) -> bool {
    let mut it = Interp::new(p).expect("builds");
    matches!(
        it.execute("f", Vec::new(), Budget::default()).result,
        Err(RunError::Internal(_))
    )
}

#[test]
fn an_impossible_state_is_an_internal_error_never_a_panic() {
    // unwrap of none
    let p = one_fn(|b, i32_, opt| {
        let n = b.expr(opt, ExprKind::None);
        let u = b.expr(i32_, ExprKind::Unwrap(n));
        let r = b.stmt(StmtKind::Return(Some(u)));
        b.body(vec![r]);
    });
    assert!(internal(&p));
    // a local that does not exist
    let p = one_fn(|b, i32_, _| {
        let l = b.expr(i32_, ExprKind::Local(LocalId(9)));
        let r = b.stmt(StmtKind::Return(Some(l)));
        b.body(vec![r]);
    });
    assert!(internal(&p));
    // an expression id outside its arena
    let p = one_fn(|b, _, _| {
        let r = b.stmt(StmtKind::Return(Some(ExprId(77))));
        b.body(vec![r]);
    });
    assert!(internal(&p));
    // a switch with no arm for its value and no default
    let p = one_fn(|b, i32_, _| {
        let v = b.expr(i32_, ExprKind::Lit(Value::Int(4)));
        let body = b.block(vec![]);
        let s = b.stmt(StmtKind::Switch {
            on: v,
            arms: vec![Arm {
                pat: Pat::Int(1),
                binds: vec![],
                body,
            }],
            default: None,
        });
        b.body(vec![s]);
    });
    assert!(internal(&p));
    // a call of a function that does not exist
    let p = one_fn(|b, i32_, _| {
        let c = b.expr(
            i32_,
            ExprKind::Call {
                func: FuncId(5),
                args: vec![],
            },
        );
        let r = b.stmt(StmtKind::Return(Some(c)));
        b.body(vec![r]);
    });
    assert!(internal(&p));
}

#[test]
fn the_entry_call_checks_its_name_and_its_arguments() {
    let c = checked("fn add(a: int, b: int) -> int { return a + b }");
    let p = lowered(&c, "add").expect("lowers");
    let mut it = Interp::new(&p).expect("builds");
    let ok = it.execute("add", vec![Val::Int(2), Val::Int(5)], Budget::default());
    assert!(account(&ok).starts_with("value 7;"));
    assert!(matches!(
        it.execute("nope", vec![], Budget::default()).result,
        Err(RunError::NoSuchFunction(_))
    ));
    assert!(matches!(
        it.execute("add", vec![Val::Int(1)], Budget::default()).result,
        Err(RunError::Arity { .. })
    ));
}

/// `[settle.print-word]`: an optional enum shown as text prints its member, as bench-eval does —
/// the value is the plain `Val::Enum`, but the interpolated expression's type is the optional's (the
/// gesture constructors' type parameter; direct interpolation of an optional is A048).
#[test]
fn an_optional_enum_shown_prints_its_member() {
    let src = "use view { over, Over }
enum Hue { red, blue }
fn main() -> [Over] { let c: Hue? = .red
let d: Hue? = none
return [over(c), over(d)] }";
    let (t, i) = both(src, "main", Budget::default()).expect("lowers");
    assert!(
        account(&t).starts_with("value [{\"red\"}, {\"none\"}]"),
        "{}",
        account(&t)
    );
    assert_eq!(account(&t), account(&i));
}
