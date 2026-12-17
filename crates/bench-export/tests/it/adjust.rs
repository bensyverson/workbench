//! `<p>_adjust_<control>` in C (the live `to:` Controls design, project/2026-12-16-live-to-controls-design.md):
//! applied to the builder at once, to the state at the next instant, logged there once per target, and held to
//! `wb-run`'s run of the same `target` entries through the record's replay.

use crate::cc::compilers;
use crate::fixtures::Fixture;
use crate::record::{SAN, read, replays};
use crate::session::{build, compile_driver};
use bench_rt::Budget;
use std::path::PathBuf;
use std::process::Command;
use wb_base::{canonical, parse};
use wb_run::{Input, Run, RunOptions, RunRecord, Seconds};

/// A demand Program with a step, a kept field and a value input, its Controls over every target kind the C
/// run adjusts: a ranged number, an int, a toggle, a text, an optional, an enum, a vector, a nested field, a
/// list item's field and a map entry's. Not a game.
const DESK: &str = "
use view { Node, View, el, text }
enum Align { left, ragged }
record Look { zoom: f64 in 1.0...8.0 = 2.0, chars: String = \"ab\" }
record Item { r: int in 0...99 = 1 }
record Note { n: int in 0...9 }
record State {
  keep strokes: int = 0,
  starts: int = 0,
  words: String = \"\",
  total: f64 = 0.0,
  sum: int = 0,
}
pub builder Desk {
  scale: f64 in 0.0...100.0 = 10.0,
  count: int in 0...20 = 3,
  flag: bool = false,
  title: String = \"t\",
  cap: f64?,
  align: Align = Align.left,
  tint: vec3 = vec3(1.0, 0.0, 0.0),
  look: Look = Look(),
  items: [Item max 4],
}
pub language Desk {
  fn init(p: Desk) -> State {
    var sum = 0
    for it in p.items { sum += it.r }
    return State(words: \"{p.title} {p.look.chars}\", total: p.scale * f64(p.count), sum: sum)
  }
  fn step(st: inout State, p: Desk, note: [Note max 4]) {
    for n in note { st.strokes += n.n }
    st.starts += 1
    st.total = st.total + (p.cap ?? 1.0)
  }
  fn text(st: State, p: Desk) -> String {
    let z = if p.flag { p.look.zoom } else { p.tint.x }
    return \"{st.words} {st.total:.3} {st.sum} {st.strokes} {st.starts} {z:.3} {p.align == Align.ragged}\"
  }
}
pub ui Desk {
  fn face(st: State, p: Desk, v: View) -> Node { return el(.div, .(), [text(st.words)]) }
  control scale = .number(to: (p) => p.scale)
  control count = .number(to: (p) => p.count)
  control flag = .toggle(to: (p) => p.flag)
  control title = .text(max: 40, to: (p) => p.title)
  control cap = .number(to: (p) => p.cap)
  control align = .choice(to: (p) => p.align)
  control tint = .vector(to: (p) => p.tint)
  control zoom = .number(to: (p) => p.look.zoom)
  control chars = .text(max: 8, to: (p) => p.look.chars)
  control second = .number(to: (p) => p.items[1].r)
}
pub let desk = Desk().cap(none).items(1).items(1)
";

const COMMON: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "@P@.c"
static int sink(void *ctx, const char *t, size_t n) { return fwrite(t, 1, n, (FILE *)ctx) == n ? 0 : 1; }
static void show(@P@_run *run, const char *tag) {
  wb_text t;
  if (@P@_text(run, &t) == WB_OK) printf("%s text %.*s\n", tag, (int)t.len, t.utf8);
}
#define S(x) printf(#x " %d\n", (int)(x))
extern uint32_t @P@_test_live(const @P@_run *run);
int main(int argc, char **argv) {
  size_t size = argc > 2 ? (size_t)strtoull(argv[2], NULL, 10) : (size_t)1 << 24;
  void *buf = malloc(size);
  FILE *rec = fopen(argv[1], "wb");
  wb_options o;
  @P@_run *run = NULL;
  memset(&o, 0, sizeof o);
  o.record = sink;
  o.record_ctx = rec;
  S(@P@_open(buf, size, NULL, &o, &run));
  (void)show;
@BODY@
  S(@P@_close(run));
  printf("live %u\n", (unsigned)@P@_test_live(run));
  fclose(rec);
  free(buf);
  return 0;
}
"#;

/// Builds `fix` with `body` as the middle of a main, runs it in a buffer of `size` bytes: its output and the
/// record it wrote.
fn drive(fix: &mut Fixture, body: &str, size: usize) -> Option<(String, RunRecord)> {
    let (_, exe) = compilers().into_iter().next()?;
    let b = build(fix);
    let main = COMMON.replace("@BODY@", body).replace("@P@", &b.prefix);
    let mut flags = SAN.to_vec();
    flags.push("-DWB_TEST_HOOKS");
    let bin = compile_driver(&b, &main, &exe, &flags);
    let record: PathBuf = b.dir.join("record.json");
    let out = Command::new(bin)
        .arg(&record)
        .arg(size.to_string())
        .output()
        .expect("runs");
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(
        out.status.success(),
        "{:?}\n{text}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let (_, rec) = read(&record);
    Some((text, rec))
}

fn ms(n: i64) -> Seconds {
    Seconds::new(n, 1000).expect("a time")
}

/// The record `wb-run` writes of the same run: each `target` at its instant, then every instant run.
fn oracle(fix: &Fixture, targets: &[(i64, &str, &str)]) -> RunRecord {
    let mut run = Run::start(fix.ck, &fix.program, RunOptions::default()).expect("a run");
    for (t, name, value) in targets {
        run.input(Input::target(ms(*t), name, parse(value).expect("json")))
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    }
    while run.step().expect("steps").is_some() {}
    let _ = Budget::default();
    run.record()
}

fn inputs(rec: &RunRecord) -> String {
    canonical(&rec.log.to_json())
}

/// The instants, each with the hash the record keeps for it.
fn same_hashes(got: &RunRecord, want: &RunRecord) {
    assert_eq!(got.init, want.init, "init");
    let t = |r: &RunRecord| r.hashes.iter().map(|h| h.t).collect::<Vec<_>>();
    assert_eq!(t(got), t(want), "the instants");
    for (g, w) in got.hashes.iter().zip(&want.hashes) {
        if let Some(h) = g.hash {
            assert_eq!(Some(h), w.hash, "the hash at {}", g.t.text());
        }
    }
    assert!(
        got.hashes.iter().all(|h| h.hash.is_some()),
        "an instant that took a target keeps its hash"
    );
}

fn loan() -> Fixture {
    Fixture::example_program("loan-explorer", "loan-explorer.bench", Some("first"))
}

#[test]
fn the_loan_explorer_takes_an_adjust_through_first_step_once() {
    let mut fix = loan();
    let body = r#"
  S(first_step(run));
  S(first_adjust_principal(run, first_builder(run).principal + 10));
  S(first_adjust_principal(run, first_builder(run).principal + 10));
  printf("principal %.1f\n", first_builder(run).principal);
  S(first_step(run));
  S(first_step(run));
  S(first_adjust_payment(run, true, 2500.0));
  S(first_adjust_years(run, 15));
  S(first_adjust_biweekly(run, true));
  S(first_step(run));
  show(run, "after");
  S(first_adjust_payment(run, false, -1.0));
  S(first_step(run));
"#;
    let Some((out, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    for want in ["principal 350020.0", "live 0"] {
        assert!(out.contains(want), "{want} in\n{out}");
    }
    let statuses: Vec<&str> = out.lines().filter(|l| l.starts_with("first_step")).collect();
    assert_eq!(
        statuses,
        [
            "first_step(run) 1",
            "first_step(run) 0",
            "first_step(run) 1",
            "first_step(run) 0",
            "first_step(run) 0"
        ]
    );
    assert_eq!(rec.log.inputs.len(), 5, "one entry for two presses: {:?}", inputs(&rec));
    let want = oracle(
        &fix,
        &[
            (1, "principal", "350020.0"),
            (2, "years", "15"),
            (2, "biweekly", "true"),
            (2, "payment", "2500.0"),
            (3, "payment", "null"),
        ],
    );
    assert_eq!(inputs(&rec), inputs(&want));
    same_hashes(&rec, &want);
    replays(&fix, &rec);
}

#[test]
fn a_value_outside_the_range_is_refused_and_nothing_is_logged() {
    let mut fix = loan();
    let body = r#"
  S(first_adjust_principal(run, 999.0));
  S(first_adjust_principal(run, 1.0 / 0.0));
  S(first_adjust_years(run, 41));
  S(first_adjust_payment(run, true, 0.0 / 0.0));
  printf("principal %.1f years %d\n", first_builder(run).principal, (int)first_builder(run).years);
  S(first_step(run));
"#;
    let Some((out, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    assert_eq!(out.matches(") 3\n").count(), 4, "{out}");
    assert!(out.contains("principal 350000.0 years 30"), "{out}");
    assert!(out.contains("first_step(run) 1"), "{out}");
    assert!(rec.log.inputs.is_empty() && rec.hashes.is_empty());
}

/// Its `init` builds a list as long as `n`, so an adjust can need far more memory than the built values.
const GROW: &str = "
use view { Node, View, el, text }
record State { rows: [f64 max 40000], sum: f64 = 0.0 }
pub builder Grow { n: int in 1...40000 = 10 }
pub language Grow {
  fn init(p: Grow) -> State {
    var rows: [f64 max 40000] = []
    for i in 0..<p.n { rows.push(f64(i)) }
    return State(rows: rows, sum: f64(p.n))
  }
  fn text(st: State, p: Grow) -> String { return \"{st.sum:.0}\" }
}
pub ui Grow {
  fn face(st: State, p: Grow, v: View) -> Node { return el(.div, .(), [text(\"\")]) }
  control n = .number(to: (p) => p.n)
}
pub let grow = Grow()
";

#[test]
fn memory_min_is_for_the_built_values_and_an_adjust_past_it_traps_memory() {
    let mut fix = Fixture::source("grow", GROW);
    fix.program = "grow".to_string();
    let header = bench_export::header::header(fix.ck, &mut fix.eval, "grow").expect("header");
    let (min, more) = (header.memory_min, header.memory.adjust);
    assert!(min < 100_000, "MEMORY_MIN {min} is for the built values");
    assert!(more > 300_000, "an adjust to 40000 rows needs {more} more");
    assert!(
        header.text.contains(&format!("#define GROW_MEMORY_ADJUST {more}u")),
        "{}",
        header.text
    );
    let body = r#"
  S(grow_adjust_n(run, 40000));
  S(grow_step(run));
  printf("trap %s\n", grow_trap(run).name);
"#;
    let Some((out, _)) = drive(&mut fix, body, min as usize + 16) else {
        return;
    };
    assert!(out.contains("grow_step(run) 2\ntrap memory"), "{out}");
    let Some((out, rec)) = drive(&mut fix, body, (min + more) as usize + 16) else {
        return;
    };
    assert!(out.contains("grow_step(run) 0\ntrap \n"), "{out}");
    assert_eq!(rec.hashes.len(), 1);
}

#[test]
fn the_two_memory_figures_hold_the_loan_explorer_at_forty_years() {
    let mut fix = loan();
    let body = r#"
  S(first_adjust_years(run, 40));
  S(first_step(run));
  S(first_adjust_years(run, 39));
  S(first_step(run));
  S(first_adjust_years(run, 40));
  S(first_step(run));
  show(run, "end");
"#;
    let header = bench_export::header::header(fix.ck, &mut fix.eval, "first").expect("header");
    let size = header.memory_min + header.memory.adjust;
    let Some((out, rec)) = drive(&mut fix, body, size as usize + 16) else {
        return;
    };
    assert_eq!(out.matches("first_step(run) 0").count(), 3, "{out}");
    assert!(out.contains("end text"), "{out}");
    assert_eq!(rec.hashes.len(), 3);
}

#[test]
fn every_kind_of_target_agrees_with_wb_run_and_leaks_nothing() {
    let mut fix = Fixture::source("desk", DESK);
    fix.program = "desk".to_string();
    let h = bench_export::header::header(fix.ck, &mut fix.eval, "desk").expect("header");
    assert_eq!(h.not_adjustable(), [], "every Control adjusts");
    let body = r#"
  S(desk_give_note(run, 2));
  S(desk_step(run));
  S(desk_adjust_scale(run, 4.5));
  S(desk_adjust_count(run, 7));
  S(desk_adjust_flag(run, true));
  S(desk_adjust_title(run, "a title"));
  S(desk_adjust_cap(run, true, 2.5));
  S(desk_adjust_align(run, desk_Align_ragged));
  S(desk_adjust_tint(run, (desk_vec3){0.25, 0.5, 0.75}));
  S(desk_adjust_zoom(run, 3.0));
  S(desk_adjust_chars(run, "xyz"));
  S(desk_adjust_second(run, 40));
  S(desk_step(run));
  show(run, "one");
  S(desk_adjust_title(run, "again"));
  S(desk_adjust_title(run, "and again"));
  S(desk_give_note(run, 3));
  S(desk_step(run));
  show(run, "two");
  S(desk_step(run));
"#;
    let Some((out, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    assert!(out.contains("live 0"), "{out}");
    assert!(out.contains("one text a title xyz "), "{out}");
    assert!(out.contains("two text and again xyz "), "{out}");
    assert_eq!(
        rec.log.inputs.iter().filter(|i| i.name == "title").count(),
        2,
        "{:?}",
        inputs(&rec)
    );
    let note = |t: i64, n: i32| (t, n);
    let mut run = Run::start(fix.ck, "desk", RunOptions::default()).expect("a run");
    for (t, n) in [note(1, 2), note(3, 3)] {
        run.input(Input::event(
            ms(t),
            "note",
            parse(&format!("{{\"n\":{n}}}")).expect("json"),
        ))
        .expect("given");
    }
    for (t, name, value) in [
        (2, "scale", "4.5"),
        (2, "count", "7"),
        (2, "flag", "true"),
        (2, "title", "\"a title\""),
        (2, "cap", "2.5"),
        (2, "align", "\"ragged\""),
        (2, "tint", "[0.25,0.5,0.75]"),
        (2, "look.zoom", "3.0"),
        (2, "look.chars", "\"xyz\""),
        (2, "items[1].r", "40"),
        (3, "title", "\"and again\""),
    ] {
        run.input(Input::target(ms(t), name, parse(value).expect("json")))
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    }
    while run.step().expect("steps").is_some() {}
    let want = run.record();
    let t = |r: &RunRecord| r.hashes.iter().map(|h| h.t).collect::<Vec<_>>();
    assert_eq!(t(&rec), t(&want), "the instants");
    for (g, w) in rec.hashes.iter().zip(&want.hashes) {
        if let Some(h) = g.hash {
            assert_eq!(Some(h), w.hash, "the hash at {}\n{:?}", g.t.text(), inputs(&rec));
        }
    }
    replays(&fix, &rec);
}

/// A demand Program with a value input, which a new `init` reads again without it being set again.
const HELD: &str = "
use view { Node, View, el, text }
record State { base: f64 = 0.0, sum: f64 = 0.0 }
pub builder Held { scale: f64 in 0.0...10.0 = 1.0 }
pub language Held {
  fn init(p: Held) -> State { return State(base: p.scale) }
  fn step(st: inout State, p: Held, k: f64 = 0.0) { st.sum += k }
  fn text(st: State, p: Held) -> String { return \"{st.base:.1} {st.sum:.1}\" }
}
pub ui Held {
  fn face(st: State, p: Held, v: View) -> Node { return el(.div, .(), [text(\"\")]) }
  control scale = .number(to: (p) => p.scale)
}
pub let held = Held()
";

#[test]
fn a_new_init_reads_a_held_value_again_and_logs_it_once() {
    let mut fix = Fixture::source("held", HELD);
    fix.program = "held".to_string();
    let body = r#"
  S(held_set_k(run, 3.0));
  S(held_step(run));
  S(held_adjust_scale(run, 2.0));
  S(held_step(run));
  S(held_step(run));
  show(run, "end");
"#;
    let Some((out, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    // the new state is stepped on the held value, as wb-run steps it
    assert!(out.contains("end text 2.0 3.0"), "{out}");
    let mut run = Run::start(fix.ck, "held", RunOptions::default()).expect("a run");
    run.input(Input::value(ms(1), "k", parse("3.0").expect("json")))
        .expect("set");
    run.input(Input::target(ms(2), "scale", parse("2.0").expect("json")))
        .expect("adjusted");
    while run.step().expect("steps").is_some() {}
    let want = run.record();
    assert_eq!(inputs(&rec), inputs(&want));
    same_hashes(&rec, &want);
    replays(&fix, &rec);
}

// ---- top-level params (leaf wyPlxM): a `param` a person adjusts in the app ----

/// A demand Program with a step whose top-level param the builder holds and the step reads, so the
/// adjust must reach both the param table (what the step reads) and the builder (what `<p>_builder`
/// reads). Not a game.
const GAIN: &str = "
let gain = param(1.0, in: 0.0...10.0)
pub builder B { k: int = 2, g: Param<f64> }
record State { total: f64 = 0.0, steps: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(total: f64(p.k) * gain.value) }
  fn step(st: inout State, p: B) {
    st.steps += 1
    st.total += p.g.value
  }
  fn text(st: State, p: B) -> String { return \"{st.total:.2} {p.g.value:.2}\" }
}
pub let b = B().g(gain)
";

/// The record `wb-run` writes of the same run: each `param` at its instant, then every instant run.
fn param_oracle(fix: &Fixture, program: &str, params: &[(i64, &str, &str)]) -> RunRecord {
    let mut run = Run::start(fix.ck, program, RunOptions::default()).expect("a run");
    for (t, name, value) in params {
        run.input(Input::param(ms(*t), name, parse(value).expect("json")))
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    }
    while run.step().expect("steps").is_some() {}
    run.record()
}

/// The instants and the hashes each kept, compared only where the record kept one (a stepped
/// Program's param instant is the step's own, hashed as any step is, at a checkpoint).
fn same_instants(got: &RunRecord, want: &RunRecord) {
    assert_eq!(got.init, want.init, "init");
    let t = |r: &RunRecord| r.hashes.iter().map(|h| h.t).collect::<Vec<_>>();
    assert_eq!(t(got), t(want), "the instants");
    for (g, w) in got.hashes.iter().zip(&want.hashes) {
        if let Some(h) = g.hash {
            assert_eq!(Some(h), w.hash, "the hash at {}", g.t.text());
        }
    }
}

#[test]
fn a_top_level_param_is_adjustable_in_the_app() {
    let mut fix = Fixture::source("gain", GAIN);
    fix.program = "b".to_string();
    let body = r#"
  S(b_adjust_gain(run, 5.0));
  printf("builder %.2f\n", b_builder(run).g);
  show(run, "moved");
  S(b_step(run));
  show(run, "stepped");
  S(b_adjust_gain(run, 20.0));
  S(b_adjust_gain(run, 0.0 / 0.0));
  printf("builder %.2f\n", b_builder(run).g);
  S(b_adjust_gain(run, 3.0));
  S(b_step(run));
  show(run, "twice");
  S(b_step(run));
"#;
    let Some((out, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    assert!(out.contains("builder 5.00"), "the builder reads the param live: {out}");
    assert!(out.contains("moved text 2.00 5.00"), "{out}");
    assert!(out.contains("stepped text 7.00 5.00"), "{out}");
    assert!(out.contains("twice text 10.00 3.00"), "{out}");
    // 20.0 is past the range and NaN is not finite: both refused, nothing changed
    assert_eq!(out.matches(") 3\n").count(), 2, "{out}");
    assert!(
        out.contains("builder 5.00\nmoved"),
        "the refusals changed nothing: {out}"
    );
    // the record: each param once, at the instant that took it, at the value in force
    let want = param_oracle(&fix, "b", &[(1, "gain", "5.0"), (2, "gain", "3.0")]);
    assert_eq!(inputs(&rec), inputs(&want), "{:?}", inputs(&rec));
    same_instants(&rec, &want);
    assert_eq!(
        rec.params,
        Some([("gain".to_string(), 1.0)].into_iter().collect()),
        "the record's params are the build values"
    );
    replays(&fix, &rec);
}

/// A Program with no `step`: a param is left out of the adjust set — there is no instant to take it —
/// and the header says so (leaf wyPlxM's ruling, overruling the instant + re-init design).
const NO_STEP_C: &str = "
let gain = param(1.0, in: 0.0...10.0)
pub builder B { k: int = 2 }
record State { total: f64 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(total: f64(p.k) * gain.value) }
  fn text(st: State, p: B) -> String { return \"{st.total:.2}\" }
}
pub let b = B()
";

#[test]
fn a_param_on_a_program_with_no_step_is_left_out_and_is_said_so() {
    let mut fix = Fixture::source("nostep", NO_STEP_C);
    fix.program = "b".to_string();
    let h = bench_export::header::header(fix.ck, &mut fix.eval, "b").expect("header");
    // No `<p>_adjust_<param>` function: a param is not adjustable on a Program with no `step`, since
    // the adjust has no instant to wake (the old test drove `b_adjust_gain` and failed to compile).
    assert!(!h.text.contains("b_adjust_gain"), "{}", h.text);
    let said = h.not_adjustable();
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].0, "gain", "{:?}", said[0]);
    assert_eq!(
        said[0].1, "a Program with no `step` has no instant to take it",
        "{:?}",
        said[0]
    );
}

/// A `Param<int>`: the adjust takes an `int32_t`, and the entry is the whole number.
const TICKS: &str = "
let ticks = param(3, in: 0...9)
pub builder B { g: Param<int> }
record State { total: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(total: int(ticks.value)) }
  fn step(st: inout State, p: B) { st.total += int(p.g.value) }
  fn text(st: State, p: B) -> String { return \"{st.total}\" }
}
pub let b = B().g(ticks)
";

#[test]
fn a_param_int_is_adjustable_in_the_app() {
    let mut fix = Fixture::source("ticks", TICKS);
    fix.program = "b".to_string();
    let body = r#"
  S(b_adjust_ticks(run, 7));
  printf("builder %d\n", (int)b_builder(run).g);
  S(b_step(run));
  show(run, "stepped");
  S(b_adjust_ticks(run, 12));
"#;
    let Some((out, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    assert!(out.contains("builder 7"), "{out}");
    // init ran at open on the build value (3); the step reads the adjusted value (7): 3 + 7 = 10
    assert!(out.contains("stepped text 10"), "the step read the new param: {out}");
    assert!(out.contains(") 3\n"), "12 is past the range 0...9: {out}");
    let want = param_oracle(&fix, "b", &[(1, "ticks", "7")]);
    assert_eq!(inputs(&rec), inputs(&want), "{:?}", inputs(&rec));
    same_instants(&rec, &want);
    replays(&fix, &rec);
}

/// A param a build-time constant reads: moving it rebuilds the Program, which a C run cannot do, so
/// the export leaves it out and says why. The Program has a `step` so the param is adjustable at all
/// (a stepless Program leaves every param out for want of an instant, which would mask this reason).
const READ_BY_CONSTANT: &str = "
let speed = param(10.0, in: 0.0...100.0)
let doubled: f64 = speed.value * 2.0
pub builder B { k: int = 2 }
record State { total: f64 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(total: doubled) }
  fn step(st: inout State, p: B) { st.total += f64(p.k) * 0.0 }
  fn text(st: State, p: B) -> String { return \"{st.total:.1}\" }
}
pub let b = B()
";

#[test]
fn a_param_a_constant_reads_is_not_adjustable_and_is_said_so() {
    let mut fix = Fixture::source("rdconst", READ_BY_CONSTANT);
    fix.program = "b".to_string();
    let h = bench_export::header::header(fix.ck, &mut fix.eval, "b").expect("header");
    assert!(!h.text.contains("b_adjust_speed"), "{}", h.text);
    let said = h.not_adjustable();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1.contains("speed"), "{:?}", said[0].1);
}

/// Every top-level param is in a record's `params`, adjustable or not (a replay lists them all and
/// refuses a record that lacks one): `gain` is adjusted through the Control `level` (`to:` over its
/// `.value`), `speed` is read by a constant (left out), `alias` holds another param (no place of its own).
const MIXED: &str = "
use view { Node, View, el, text }
let gain = param(1.0, in: 0.0...10.0)
let alias: Param<f64> = gain
let speed = param(10.0, in: 0.0...100.0)
let doubled: f64 = speed.value * 2.0
pub builder B { k: int = 2, g: Param<f64> }
record State { total: f64 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(total: doubled) }
  fn step(st: inout State, p: B) { st.total += p.g.value }
  fn text(st: State, p: B) -> String { return \"{st.total:.1}\" }
}
pub ui B {
  fn face(st: State, p: B, v: View) -> Node { return el(.div, .(), [text(\"x\")]) }
  control level = .number(to: (p) => p.g.value)
}
pub let b = B().g(gain)
";

#[test]
fn a_record_lists_every_param_and_a_control_over_a_params_value_adjusts_the_param() {
    let mut fix = Fixture::source("mixed", MIXED);
    fix.program = "b".to_string();
    let h = bench_export::header::header(fix.ck, &mut fix.eval, "b").expect("header");
    assert!(
        h.text.contains("b_adjust_level"),
        "the Control names the param's adjust: {}",
        h.text
    );
    assert!(!h.text.contains("b_adjust_gain"), "{}", h.text);
    assert!(!h.text.contains("b_adjust_speed"), "{}", h.text);
    let body = r#"
  S(b_adjust_level(run, 4.0));
  S(b_step(run));
  show(run, "stepped");
"#;
    let Some((out, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    assert!(out.contains("stepped text 24.0"), "init 20 + the step's 4: {out}");
    let want = param_oracle(&fix, "b", &[(1, "gain", "4.0")]);
    assert_eq!(inputs(&rec), inputs(&want), "{:?}", inputs(&rec));
    assert_eq!(rec.params, want.params, "every param, in wb-run's form");
    assert_eq!(rec.params.as_ref().map(|p| p.len()), Some(3));
    replays(&fix, &rec);
}
