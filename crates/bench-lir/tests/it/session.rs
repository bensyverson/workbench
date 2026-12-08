//! Resident sessions on the LIR interpreter (leaf `efz4L8`): a Program's hooks lowered as entries
//! of one module, the state kept in the session's region and hashed by the layout reader. Held to
//! bench-eval: the stage 2 legs' scripted runs, generated states of every type kind (maps, sets,
//! boxes, names, typed-name values, held Params, derived fields), a steady-state run of 10,000
//! steps, and a trapped call.

use crate::package_common::{Rig, s};
use crate::rt_common::Gen;
use bench_check::{Checked, TyId};
use bench_ir::lower_program_with;
use bench_lir::LirSession;
use bench_lir::session::CallError;
use bench_rt::{Budget, Outcome, RunError, Val, binary::state_hash};
use std::rc::Rc;

fn list(items: Vec<Val>) -> Val {
    Val::List(Rc::new(items))
}

fn open(rig: &Rig, hooks: &[&str]) -> LirSession {
    let ir = lower_program_with(rig.ck, &rig.name, hooks, &rig.eval).expect("the hooks lower");
    assert!(bench_ir::verify(&ir).is_empty(), "verifies");
    LirSession::open(Rc::new(ir), hooks).unwrap_or_else(|e| panic!("opens: {e}"))
}

fn hooks_of(rig: &Rig) -> Vec<&'static str> {
    ["clock", "init", "step", "text"]
        .into_iter()
        .filter(|h| rig.ck.languages.iter().any(|l| l.hooks.iter().any(|x| x.name == *h)))
        .collect()
}

fn same(ck: &Checked, ty: TyId, sess: &LirSession, tree: &Val, what: &str) {
    let want = state_hash(ck, ty, tree).expect("tree hash");
    let got = sess.hash(ck, ty).unwrap_or_else(|e| panic!("{what}: {e}"));
    assert_eq!(
        got, want,
        "{what}: the layout reader's hash differs from the Val reader's"
    );
    let state = sess.state().expect("a state");
    assert_eq!(format!("{state:?}"), format!("{tree:?}"), "{what}: state read out");
}

/// One leg: its `init`, then each step's events, on bench-eval (through the Rig, which holds the
/// IR interpreter to it) and on the session; the hash and the state read out agree after each.
fn leg(name: &str, steps: Vec<Vec<Val>>) {
    let mut rig = Rig::new(name);
    let hooks = hooks_of(&rig);
    let mut sess = open(&rig, &hooks);
    let (p, st_ty) = (rig.p(), rig.param_ty("step", 0));
    let init = rig.run("init", vec![p.clone()]);
    let Outcome::Value(mut st) = init.outcome else {
        panic!("init failed")
    };
    let b = Budget::default();
    let done = sess.call("init", vec![], b, Some(rig.ck));
    assert!(done.result.is_ok(), "{name}: init {:?}", done.result.err());
    same(rig.ck, st_ty, &sess, &st, &format!("{name} after init"));
    for (n, events) in steps.into_iter().enumerate() {
        let r = rig.run("step", vec![st.clone(), p.clone(), list(events.clone())]);
        st = r.inouts.into_iter().next().expect("the state");
        let done = sess.call("step", vec![list(events)], b, Some(rig.ck));
        assert!(done.result.is_ok(), "{name}: step {n}: {:?}", done.result.err());
        same(rig.ck, st_ty, &sess, &st, &format!("{name} after step {n}"));
        let want = rig.run("text", vec![st.clone(), p.clone()]);
        let got = sess.call("text", vec![], b, Some(rig.ck)).result.expect("text").value;
        let Outcome::Value(want) = want.outcome else { panic!() };
        assert_eq!(format!("{got:?}"), format!("{want:?}"), "{name}: text after step {n}");
        // Between calls the region holds nothing but the homes' blocks: a reading leaves none.
        assert!(sess.live_blocks() > 0, "{name}: the state's blocks are live");
    }
}

fn langplay(name: &str) {
    let rig = Rig::new(name);
    let ev = rig.param_ty("step", 2);
    let pick = if name.ends_with("haiku") { "nolang" } else { "bf" };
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
            rig.case(ev, "pick", vec![s(pick), Val::Int(0)]),
            rig.case(ev, "depth", vec![Val::F64(f64::NAN)]),
        ],
    ];
    leg(name, steps);
}

fn data(name: &str) {
    let rig = Rig::new(name);
    let ev = rig.param_ty("step", 2);
    let pick = |t: &str, row: i64| rig.record(ev, vec![s(t), Val::Int(row)]);
    let steps = vec![
        vec![],
        vec![pick("monthly", 0)],
        vec![
            pick("big", 2),
            pick("orders", 1),
            pick("monthly", 9999),
            pick("monthly", -1),
            pick("monthly", 3),
        ],
    ];
    leg(name, steps);
}

#[test]
fn the_langplay_legs_hash_alike_from_the_region() {
    langplay("langplay-sonnet");
    langplay("langplay-haiku");
}

#[test]
fn the_data_legs_hash_alike_from_the_region() {
    data("data-sonnet");
    data("data-haiku");
}

/// A state with a map, a set, a recursive union (boxes), a held `Param`, a derived field, a
/// vector, an optional, a tuple, bytes and a record.
const SOURCE: &str = r#"
union Tree { leaf(n: int), node(l: Tree, r: Tree) }
record Osc { level: f64, xs: [int] }
let boost = param(10, in: 0...100)
name Voice
name Key<T in f64, int, String> shared
pub builder B { x: int = 0, voice: [Voice: f64], bag: [Key<f64>: f64], ints: [Key<int>: int] }
record State {
  osc: Osc,
  n: int = 0,
  out gain = osc.level,
  held: Param<int>,
  tree: Tree = .leaf(n: 0),
  seen: Set<int> = Set<int>(),
  counts: [String: int] = [String: int](),
  pos: vec3 = vec3(0.0, 1.0, 2.0),
  pair: (int, String) = (1, "a"),
  maybe: int? = none,
  raw: Bytes = Bytes([1, 2, 3]),
  names: [String] = [String](),
  cur: Voice,
  table: [Key<T>: T],
}
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State {
    var t: [Key<T>: T] = []
    for (k, v) in p.bag { t[k] = v }
    for (k, v) in p.ints { t[k] = v }
    return State(osc: Osc(level: 1.5, xs: [int]()), held: boost, cur: p.voice.keys[0], table: t)
  }
  fn step(st: inout State, p: B, t: Time) {
    st.n += 1
    st.osc.level += 0.5
    st.osc.xs = [st.n, st.n + 1]
    st.seen.insert(st.n % 5)
    st.counts["k{st.n % 4}"] = st.n
    st.tree = .node(l: .leaf(n: st.n), r: .leaf(n: 1))
    st.pair = (st.n, "n{st.n % 3}")
    st.maybe = st.n
    st.names = ["x{st.n % 2}", "y"]
  }
  fn text(st: State, p: B) -> String { return "n {st.n} gain {st.held.value}" }
}
pub let b = B().voice(lead, 1.0).voice(pad, 2.0).bag(gain, 0.5).ints(count, 3)
"#;

fn rig() -> Rig {
    Rig::source(SOURCE, &[])
}

fn step_ty(rig: &Rig) -> TyId {
    rig.param_ty("step", 0)
}

#[test]
fn generated_states_of_every_kind_hash_alike() {
    // The custom state and the legs' own: names, typed-name values, maps of both.
    let mut cases: Vec<(Rig, &str)> = vec![(rig(), "kinds")];
    for leg in ["data-sonnet", "langplay-sonnet", "langplay-haiku", "data-haiku"] {
        cases.push((Rig::new(leg), leg));
    }
    for (rig, name) in cases {
        let hooks = hooks_of(&rig);
        let mut sess = open(&rig, &hooks);
        let ty = step_ty(&rig);
        assert!(
            sess.call("init", vec![], Budget::default(), Some(rig.ck))
                .result
                .is_ok(),
            "{name}"
        );
        for seed in 0..120 {
            let v = Gen::new(rig.ck, seed).value(ty, 0);
            assert!(sess.set_state(&v), "{name} seed {seed}: the state is written");
            same(rig.ck, ty, &sess, &v, &format!("{name} seed {seed}"));
        }
    }
}

/// A `Time` value at `now` of a 0.25 s clock: the kit's `Time` record, `(now, dt)`.
fn time(rig: &Rig, now: f64) -> Val {
    let ty = rig.param_ty("step", 2);
    let bench_check::TyKind::Record(decl) = rig.ck.types.kind(ty).clone() else {
        panic!("Time is a record")
    };
    Val::Record(Rc::new(bench_rt::value::Rec {
        decl,
        index: 0,
        fields: vec![Val::F64(now), Val::F64(0.25)],
    }))
}

#[test]
fn a_steady_state_run_keeps_the_live_block_count() {
    let mut rig = rig();
    let mut sess = open(&rig, &hooks_of(&rig));
    let (p, ty, b) = (rig.eval_p(), step_ty(&rig), Budget::default());
    let Outcome::Value(mut tree) = rig.eval.hook("init", vec![p.clone()]).expect("init").outcome else {
        panic!()
    };
    assert!(sess.call("init", vec![], b, Some(rig.ck)).result.is_ok());
    let mut live = Vec::new();
    for n in 0..10_000u32 {
        let t = time(&rig, f64::from(n) * 0.25);
        let r = rig
            .eval
            .hook("step", vec![tree, p.clone(), t.clone()])
            .expect("tree step");
        tree = r.inouts.into_iter().next().expect("state");
        let done = sess.call("step", vec![t], b, Some(rig.ck));
        assert!(done.result.is_ok(), "step {n}: {:?}", done.result.err());
        live.push(sess.live_blocks());
        if n % 2_500 == 0 || n == 9_999 {
            same(rig.ck, ty, &sess, &tree, &format!("step {n}"));
        }
    }
    let settled = live[10];
    assert!(
        live[10..].iter().all(|n| *n == settled),
        "live blocks {:?}",
        &live[..16]
    );
    assert!(settled > 0);
}

#[test]
fn a_trapped_call_discards_the_session_and_the_next_one_agrees() {
    let rig = rig();
    let hooks = hooks_of(&rig);
    let mut sess = open(&rig, &hooks);
    assert!(
        sess.call("init", vec![], Budget::default(), Some(rig.ck))
            .result
            .is_ok()
    );
    // The step stores into a map, which charges a cell: none left traps there.
    let tight = Budget {
        cells: 0,
        ..Budget::default()
    };
    let done = sess.call("step", vec![time(&rig, 0.0)], tight, Some(rig.ck));
    assert!(
        matches!(done.result, Err(CallError::Run(RunError::Trap(_)))),
        "{:?}",
        done.result.err()
    );
    assert!(sess.discarded());
    assert_eq!(sess.state().map(|_| ()), None, "a discarded session reads no state");
    let again = sess.call("step", vec![time(&rig, 0.0)], Budget::default(), Some(rig.ck));
    assert!(matches!(again.result, Err(CallError::Discarded)));
    // A new session on the same program starts clean and runs.
    let mut next = open(&rig, &hooks);
    assert!(
        next.call("init", vec![], Budget::default(), Some(rig.ck))
            .result
            .is_ok()
    );
    assert!(
        next.call("step", vec![time(&rig, 0.0)], Budget::default(), Some(rig.ck))
            .result
            .is_ok()
    );
}

#[test]
fn counters_start_over_each_call_and_a_checkpoint_restores() {
    let rig = rig();
    let mut sess = open(&rig, &hooks_of(&rig));
    let (ty, b) = (step_ty(&rig), Budget::default());
    assert!(sess.call("init", vec![], b, Some(rig.ck)).result.is_ok());
    let mut counts = Vec::new();
    let mut hashes = Vec::new();
    let mut saved = None;
    for n in 0..40u32 {
        let done = sess.call("step", vec![time(&rig, f64::from(n) * 0.25)], b, Some(rig.ck));
        counts.push(done.counts);
        hashes.push(sess.hash(rig.ck, ty).expect("hash"));
        if n == 19 {
            saved = sess.state();
        }
    }
    // A steady step counts what the one before it did: the run block's counters were reset.
    assert!(counts[10..].windows(2).all(|w| w[0] == w[1]), "{counts:?}");
    assert!(counts[10].steps > 0 && counts[10].cells > 0);
    // Writing the checkpoint in and stepping again gives the same later hashes.
    assert!(sess.set_state(&saved.expect("a checkpoint")));
    assert_eq!(sess.hash(rig.ck, ty).expect("hash"), hashes[19]);
    for n in 20..40u32 {
        sess.call("step", vec![time(&rig, f64::from(n) * 0.25)], b, Some(rig.ck))
            .result
            .expect("step");
        assert_eq!(sess.hash(rig.ck, ty).expect("hash"), hashes[n as usize], "step {n}");
    }
}

/// wb-run's seeded scenario (`tests/seeded/mod.rs`): its state type is held to the Val reader
/// through generated states, with `clock`, `init` and `text` opened (its `step`, which draws from
/// the `Rng`, runs in wb-run's `engines.rs`).
#[test]
fn the_seeded_scenarios_state_hashes_alike() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../wb-run/tests/seeded/mod.rs");
    let text = std::fs::read_to_string(file).expect("the seeded scenario");
    let start = text.find("pub const SOURCE: &str = r#\"").expect("its source") + "pub const SOURCE: &str = r#\"".len();
    let end = start + text[start..].find("\"#;").expect("its end");
    let body = text[start..end].strip_prefix("bench 1\n").expect("a bench file");
    let rig = Rig::source(body, &[]);
    let mut sess = open(&rig, &["clock", "init", "text"]);
    let ty = rig.param_ty("step", 0);
    assert!(
        sess.call("init", vec![], Budget::default(), Some(rig.ck))
            .result
            .is_ok()
    );
    for seed in 0..100 {
        let v = Gen::new(rig.ck, seed).value(ty, 0);
        assert!(sess.set_state(&v));
        same(rig.ck, ty, &sess, &v, &format!("seeded seed {seed}"));
    }
}

/// A checkpoint that cannot be written (a value of the wrong shape, standing for a region out of
/// room) may have written blocks before it failed, and there is no telling which of them are whole:
/// the session is discarded, its region freed with them, instead of leaking them beside the old
/// state (leaf `PbAbwX`). A new session on the same program then runs.
#[test]
fn a_failed_checkpoint_write_discards_the_session_instead_of_leaking_blocks() {
    let rig = rig();
    let hooks = hooks_of(&rig);
    let (ty, b) = (step_ty(&rig), Budget::default());
    for seed in 0..10 {
        let mut sess = open(&rig, &hooks);
        assert!(sess.call("init", vec![], b, Some(rig.ck)).result.is_ok());
        let v = Gen::new(rig.ck, seed).value(ty, 0);
        let Val::Record(rec) = &v else {
            panic!("the state is a record")
        };
        // The last field is the wrong shape, so the fields before it have been written when the
        // write fails.
        let mut bad = (**rec).clone();
        *bad.fields.last_mut().expect("fields") = Val::Unit;
        assert!(
            !sess.set_state(&Val::Record(Rc::new(bad))),
            "seed {seed}: a bad state is refused"
        );
        assert!(
            sess.discarded(),
            "seed {seed}: the partial write is let go with the region"
        );
        assert!(sess.state().is_none() && sess.hash(rig.ck, ty).is_err(), "seed {seed}");
        let mut next = open(&rig, &hooks);
        assert!(next.call("init", vec![], b, Some(rig.ck)).result.is_ok());
        assert!(next.set_state(&v), "seed {seed}: a good state still writes");
    }
}

/// A lowering bug must not reach the interpreter: an LIR program that does not verify is refused
/// at open with the rule it breaks, so wb-run falls back along the chain with that as the reason
/// (the compiled engine verifies before it encodes).
#[test]
fn a_lowered_program_that_does_not_verify_is_refused_at_open_with_the_rule_it_breaks() {
    use bench_lir::session::OpenError;
    use bench_lir::verify::Rule;
    use bench_lir::{Callee, FuncId, Stmt};
    let rig = rig();
    let hooks = hooks_of(&rig);
    let ir = Rc::new(lower_program_with(rig.ck, &rig.name, &hooks, &rig.eval).expect("the hooks lower"));
    let lir = bench_lir::lower::lower(&ir, &hooks).expect("the hooks lower to LIR");
    assert!(
        LirSession::open_lowered(ir.clone(), lir.clone(), &hooks).is_ok(),
        "the program as lowered opens"
    );
    // a lowering bug, made by hand: the entry wrapper calls a function the program does not hold
    let mut bad = lir;
    let entry = bad.find_func("entry$init").expect("an entry wrapper");
    let f = &mut bad.funcs[entry.0 as usize];
    let body = f.body.0 as usize;
    f.blocks[body].insert(
        0,
        Stmt::Call {
            dsts: vec![],
            callee: Callee::Func(FuncId(u32::MAX)),
            args: vec![],
        },
    );
    match LirSession::open_lowered(ir, bad, &hooks) {
        Err(OpenError::Unverified(found)) => {
            assert!(found.iter().any(|f| f.rule == Rule::BadId), "{found:?}");
            let why = OpenError::Unverified(found).to_string();
            assert!(why.contains("does not verify"), "{why}");
        }
        Err(other) => panic!("refused for another reason: {other}"),
        Ok(_) => panic!("an unverifiable program opened"),
    }
}
