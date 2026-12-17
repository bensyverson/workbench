//! q-rev2 review probes: the live top-level params of 592c9905, driven as the same sequence through a C
//! app and wb-run's interpreter, with every disagreement of the record (entries, stamps, hashes,
//! `params`) printed, then the C app's record replayed by wb-run on every engine.

use crate::cc::compilers;
use crate::fixtures::Fixture;
use crate::record::{SAN, cli_replay, read, replays};
use crate::session::{build, compile_driver};
use std::path::PathBuf;
use std::process::Command;
use wb_base::{canonical, parse};
use wb_run::{Input, Run, RunOptions, RunRecord, Seconds};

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
  fclose(rec);
  free(buf);
  return 0;
}
"#;

/// Builds `fix` with `body` as the middle of a main, runs it in a buffer of `size` bytes: its output and
/// the record it wrote.
fn drive(fix: &mut Fixture, body: &str, size: usize) -> Option<(String, PathBuf, RunRecord)> {
    let (_, exe) = compilers().into_iter().next()?;
    let b = build(fix);
    let main = COMMON.replace("@BODY@", body).replace("@P@", &b.prefix);
    let flags = SAN.to_vec();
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
    Some((text, record, rec))
}

fn ms(n: i64) -> Seconds {
    Seconds::new(n, 1000).expect("a time")
}

/// The disagreements of the C app's record `got` against wb-run's record `want` of the same run: the
/// init hash, every log entry (kind, stamp, name, value), the `params` key, and every instant's
/// stamps, applied inputs and kept hashes. Empty when they agree.
fn differences(got: &RunRecord, want: &RunRecord) -> Vec<String> {
    let mut out = Vec::new();
    if got.init != want.init {
        out.push(format!("init: {:?} vs {:?}", got.init, want.init));
    }
    let entry = |i: &wb_run::Input| format!("{:?} {} {} {}", i.kind, i.t.text(), i.name, canonical(&i.json_value()));
    let (g, w): (Vec<_>, Vec<_>) = (
        got.log.inputs.iter().map(entry).collect(),
        want.log.inputs.iter().map(entry).collect(),
    );
    for i in 0..g.len().max(w.len()) {
        match (g.get(i), w.get(i)) {
            (Some(a), Some(b)) if a == b => {}
            (a, b) => out.push(format!(
                "entry {i}: {} vs {}",
                a.map_or("none".to_string(), |x| x.clone()),
                b.map_or("none".to_string(), |x| x.clone())
            )),
        }
    }
    if got.params != want.params {
        out.push(format!("params: {:?} vs {:?}", got.params, want.params));
    }
    if got.hashes.len() != want.hashes.len() {
        out.push(format!(
            "hashes: {} instants vs {}",
            got.hashes.len(),
            want.hashes.len()
        ));
    }
    for (i, (g, w)) in got.hashes.iter().zip(&want.hashes).enumerate() {
        if g.t != w.t {
            out.push(format!("instant {i}: {} vs {}", g.t.text(), w.t.text()));
        }
        if g.inputs != w.inputs {
            out.push(format!("instant {i}: inputs {:?} vs {:?}", g.inputs, w.inputs));
        }
        if let Some(h) = g.hash
            && Some(h) != w.hash
        {
            out.push(format!("hash at {}: {:?} vs {:?}", g.t.text(), h, w.hash));
        }
    }
    out
}

/// The record `wb-run` writes of the same run: each entry at its instant, then every instant run.
fn oracle(fix: &Fixture, program: &str, entries: &[(Seconds, InputKind, &str, &str)]) -> RunRecord {
    let mut run = Run::start(fix.ck, program, RunOptions::default()).expect("a run");
    for (t, kind, name, value) in entries {
        let input = match kind {
            InputKind::Param => Input::param(*t, name, parse(value).expect("json")),
            InputKind::Event => Input::event(*t, name, parse(value).expect("json")),
            InputKind::Target => Input::target(*t, name, parse(value).expect("json")),
        };
        run.input(input).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    }
    while run.step().expect("steps").is_some() {}
    run.record()
}

#[derive(Clone, Copy)]
enum InputKind {
    Param,
    Event,
    Target,
}
use InputKind::*;

/// A demand Program with two adjustable params (one under a `to:` Control's name, one under its own),
/// a step that reads both and an event port, so one instant can take two param adjusts, a Control
/// adjust and a give together. Not a game.
const TWO: &str = "
use view { Node, View, el, text }
let gain = param(1.0, in: 0.0...10.0)
let boost = param(2.0, in: 1.0...4.0)
pub builder B { k: int = 2, g: Param<f64>, h: Param<f64> }
record Note { n: int }
record State { total: f64 = 0.0, steps: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(total: f64(p.k) * gain.value) }
  fn step(st: inout State, p: B, note: [Note max 4]) {
    st.steps += 1
    st.total += p.g.value * f64(p.h.value)
    for q in note { st.total += f64(q.n) }
  }
  fn text(st: State, p: B) -> String { return \"{st.total:.4} {st.steps} {p.g.value:.4} {p.h.value:.4}\" }
}
pub ui B {
  fn face(st: State, p: B, v: View) -> Node { return el(.div, .(), [text(\"x\")]) }
  control level = .number(to: (p) => p.h.value)
}
pub let b = B().g(gain).h(boost)
";

#[test]
fn qrev2_a_demand_run_of_param_adjusts_agrees_with_wb_run_entry_for_entry() {
    let mut fix = Fixture::source("twop", TWO);
    fix.program = "b".to_string();
    let body = r#"
  S(b_adjust_gain(run, 0.0));
  S(b_adjust_gain(run, 10.0));
  S(b_step(run));
  show(run, "one");
  S(b_adjust_gain(run, 5.0));
  S(b_adjust_gain(run, 3.0));
  S(b_step(run));
  show(run, "two");
  S(b_adjust_gain(run, 20.0));
  S(b_adjust_gain(run, 0.0 / 0.0));
  S(b_adjust_gain(run, 1.0 / 0.0));
  S(b_adjust_level(run, 3.5));
  S(b_adjust_gain(run, 1.0));
  S(b_give_note(run, 2));
  S(b_step(run));
  show(run, "three");
  printf("refusals %d\n", 0);
"#;
    let Some((out, record, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    // every refusal answers WB_REFUSED and changes nothing: three refusals, no instant for them
    assert_eq!(out.matches(") 3\n").count(), 3, "refused: {out}");
    // init 2*1; +10*2; +3*2; +1*3.5 +2
    assert!(out.contains("three text 33.5000 3 1.0000 3.5000"), "{out}");
    // the same run in wb-run: one entry per instant at the value in force (two adjusts between
    // instants log once, as the design says), then the C record's entries, stamps and hashes compared
    let want = oracle(
        &fix,
        "b",
        &[
            (ms(1), Param, "gain", "10.0"),
            (ms(2), Param, "gain", "3.0"),
            (ms(3), Param, "gain", "1.0"),
            (ms(3), Param, "boost", "3.5"),
            (ms(3), Event, "note", "{\"n\":2}"),
        ],
    );
    let diffs = differences(&rec, &want);
    if !diffs.is_empty() {
        println!("DISAGREEMENT (C app vs wb-run):\n{}", diffs.join("\n"));
        println!("C record:\n{}", rec.to_text());
    }
    assert!(diffs.is_empty(), "{} disagreements", diffs.len());
    replays(&fix, &rec);
    // the C app's record replays on every engine
    let src = b_dir_source(&mut fix, TWO);
    for engine in ["tree", "wasm", "c"] {
        let (code, said) = cli_replay(&src, &record, engine);
        if code != 0 {
            println!("DISAGREEMENT replay on {engine}: exit {code}\n{said}");
        }
        assert_eq!(code, 0, "replay on {engine} failed: {said}");
    }
}

/// Writes `src` as a Bench file wb can read, for `cli_replay`.
fn b_dir_source(fix: &mut Fixture, src: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("qrev2-params-{}", fix.name));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("prog.bench");
    std::fs::write(&path, format!("bench 1\n{src}")).expect("write");
    path
}

/// A tick-clock Program with a param its step reads: the adjust wakes no extra instant (the clock's
/// own grid takes it), and the record's stamps are the grid's.
const TICK: &str = "
let rate = param(1.0, in: 0.5...2.0)
pub builder B { k: int = 2 }
record State { n: int = 0, last: f64 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State(last: rate.value) }
  fn step(st: inout State, p: B) {
    st.n += 1
    st.last = rate.value
  }
  fn text(st: State, p: B) -> String { return \"{st.n} {st.last:.2}\" }
}
pub let b = B()
";

#[test]
fn qrev2_a_tick_program_logs_a_param_adjust_at_the_next_grid_instant() {
    let mut fix = Fixture::source("tickp", TICK);
    fix.program = "b".to_string();
    let body = r#"
  S(b_step(run));
  S(b_step(run));
  S(b_adjust_rate(run, 1.5));
  S(b_step(run));
  show(run, "mid");
  S(b_adjust_rate(run, 2.0));
  S(b_step(run));
  show(run, "end");
"#;
    let Some((out, _, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    assert!(out.contains("end text 4 2.00"), "{out}");
    // the same run in wb-run, stepped as the driver steps it: the param entries stamp the grid
    // instant that takes them
    let want = oracle_tick(&fix);
    let diffs = differences(&rec, &want);
    if !diffs.is_empty() {
        println!("DISAGREEMENT (C app vs wb-run, tick):\n{}", diffs.join("\n"));
    }
    assert!(diffs.is_empty(), "{} disagreements", diffs.len());
    replays(&fix, &rec);
}

/// The tick oracle with the steps interleaved as the driver runs them (a plain `run` of two entries
/// would stamp them before any instant ran, which wb-run refuses as N021).
fn oracle_tick(fix: &Fixture) -> RunRecord {
    let mut run = Run::start(fix.ck, "b", RunOptions::default()).expect("a run");
    assert!(run.step().expect("steps").is_some());
    assert!(run.step().expect("steps").is_some());
    run.input(Input::param(
        Seconds::new(1, 2).expect("t"),
        "rate",
        parse("1.5").expect("json"),
    ))
    .expect("set");
    assert!(run.step().expect("steps").is_some());
    run.input(Input::param(
        Seconds::new(3, 4).expect("t"),
        "rate",
        parse("2.0").expect("json"),
    ))
    .expect("set");
    assert!(run.step().expect("steps").is_some());
    run.record()
}

/// A Program whose params are read in three different places: `text` only, `init` only, and the
/// step only through a helper. Each adjust must still be accepted, wake the step and log once.
const PLACES: &str = "
let p_text = param(1.0, in: 0.0...5.0)
let p_init = param(2.0, in: 1.0...3.0)
let p_help = param(1.0, in: 0.0...9.0)
pub builder B { k: int = 2 }
record State { total: f64 = 0.0 }
fn helper(p: B) -> f64 { return p_help.value }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(total: p_init.value) }
  fn step(st: inout State, p: B) { st.total += helper(p) }
  fn text(st: State, p: B) -> String { return \"{st.total:.2} {p_text.value:.2}\" }
}
pub let b = B()
";

#[test]
fn qrev2_params_read_by_text_init_and_a_helper_each_log_once_and_replay() {
    let mut fix = Fixture::source("places", PLACES);
    fix.program = "b".to_string();
    let body = r#"
  S(b_adjust_p_text(run, 4.0));
  S(b_adjust_p_init(run, 3.0));
  S(b_adjust_p_help(run, 2.5));
  S(b_step(run));
  show(run, "end");
  S(b_adjust_p_help(run, 9.0));
  S(b_step(run));
  show(run, "more");
"#;
    let Some((out, _, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    assert!(out.contains("end text 4.50 4.00"), "init 2 + the step's 2.5: {out}");
    assert!(out.contains("more text 13.50 4.00"), "{out}");
    let want = oracle(
        &fix,
        "b",
        &[
            (ms(1), Param, "p_text", "4.0"),
            (ms(1), Param, "p_init", "3.0"),
            (ms(1), Param, "p_help", "2.5"),
            (ms(2), Param, "p_help", "9.0"),
        ],
    );
    let diffs = differences(&rec, &want);
    if !diffs.is_empty() {
        println!("DISAGREEMENT (C app vs wb-run, places):\n{}", diffs.join("\n"));
    }
    assert!(diffs.is_empty(), "{} disagreements", diffs.len());
    replays(&fix, &rec);
}

/// A param held ONLY in a nested builder field (`look.g`), read by init and step through that path:
/// the adjust writes the param table slot, but is the builder's nested reference updated, or does the
/// step read the build-time value while the record says the param moved?
const NESTED: &str = "
let gain = param(1.0, in: 0.0...10.0)
record Wrap { g: Param<f64> }
pub builder B { look: Wrap }
record State { total: f64 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(total: p.look.g.value) }
  fn step(st: inout State, p: B) {
    st.total += p.look.g.value
  }
  fn text(st: State, p: B) -> String { return \"{st.total:.2}\" }
}
pub let b = B().look(gain)
";

#[test]
fn qrev2_a_param_held_only_in_a_nested_builder_field() {
    let mut fix = Fixture::source("nested", NESTED);
    fix.program = "b".to_string();
    let h = bench_export::header::header(fix.ck, &mut fix.eval, "b").expect("header");
    assert!(h.text.contains("b_adjust_gain"), "the param is adjustable: {}", h.text);
    let body = r#"
  S(b_adjust_gain(run, 5.0));
  printf("builder look.g %.2f\n", b_builder(run).look.g);
  S(b_step(run));
  show(run, "end");
"#;
    let Some((out, _, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    let want = oracle(&fix, "b", &[(ms(1), Param, "gain", "5.0")]);
    let diffs = differences(&rec, &want);
    if !diffs.is_empty() {
        println!("DISAGREEMENT (C app vs wb-run, nested):\n{}", diffs.join("\n"));
    }
    if out.contains("builder look.g 5.00") {
        println!("nested: the builder reads the live value too");
    } else {
        println!("nested: builder read: {out}");
    }
    if out.contains("end text 6.00") {
        println!("nested: the step read the adjusted value (5 + 1 init)");
    } else {
        println!("nested: step text was: {out}");
    }
    assert!(diffs.is_empty(), "{} disagreements", diffs.len());
    replays(&fix, &rec);
}

/// 33 top-level params: the first 32 adjust (one u32 mask), the 33rd is left out with why, and the
/// record lists all 33. All 32 adjusted in one instant log once each.
fn thirty_three() -> Fixture {
    let mut src = String::new();
    for i in 0..33 {
        src += &format!("let p{i} = param({i}.0, in: 0.0...100.0)\n");
    }
    src += "pub builder B {\n";
    for i in 0..33 {
        src += &format!("  g{i}: Param<f64>,\n");
    }
    src += "}\nrecord State { total: f64 = 0.0 }\npub language B {\n  fn clock(p: B) -> Clock { return .demand }\n  fn init(p: B) -> State { return State(total: 0.0) }\n  fn step(st: inout State, p: B) {\n";
    for i in 0..33 {
        src += &format!("    st.total += p.g{i}.value\n");
    }
    src += "  }\n  fn text(st: State, p: B) -> String { return \"{st.total:.1}\" }\n}\npub let b = B()";
    for i in 0..33 {
        src += &format!(".g{i}(p{i})");
    }
    let mut fix = Fixture::source("thirty", &src);
    fix.program = "b".to_string();
    fix
}

#[test]
fn qrev2_the_thirty_third_param_is_left_out_and_the_record_lists_all_thirty_three() {
    let mut fix = thirty_three();
    let h = bench_export::header::header(fix.ck, &mut fix.eval, "b").expect("header");
    let said = h.not_adjustable();
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].0, "p32", "{:?}", said[0]);
    assert!(h.text.contains("b_adjust_p31"), "{}", h.text);
    assert!(!h.text.contains("b_adjust_p32"), "{}", h.text);
    let mut body = String::new();
    for i in 0..32 {
        body += &format!("  S(b_adjust_p{i}(run, {i}.5));\n");
    }
    body += "  S(b_step(run));\n  show(run, \"end\");\n";
    let Some((out, _, rec)) = drive(&mut fix, &body, 1 << 24) else {
        return;
    };
    // init 0; each step adds the sum of 0.5..31.5 plus 32.0 (p32 stays at its build value)
    let sum: f64 = (0..32).map(|i| i as f64 + 0.5).sum::<f64>() + 32.0;
    assert!(out.contains(&format!("end text {sum:.1}")), "all 32 took: {out}");
    assert_eq!(rec.params.as_ref().map(|p| p.len()), Some(33));
    replays(&fix, &rec);
}

/// A param and a `to:` Control with the same name: the checker refuses it (types, functions and
/// constants share one namespace), so the exporter never meets a clash between the two, and two
/// params are distinct identifiers whose C names `g.global`'s claim dedupes anyway.
const CLASH: &str = "
use view { Node, View, el, text }
let gain = param(1.0, in: 0.0...10.0)
pub builder B { k: int = 2, g: Param<f64> }
record State { total: f64 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(total: f64(p.k) * gain.value) }
  fn step(st: inout State, p: B) {
    st.total += p.g.value
  }
  fn text(st: State, p: B) -> String { return \"{st.total:.2} {p.k}\" }
}
pub ui B {
  fn face(st: State, p: B, v: View) -> Node { return el(.div, .(), [text(\"x\")]) }
  control gain = .number(to: (p) => p.k)
}
pub let b = B().g(gain)
";

#[test]
fn qrev2_a_param_and_a_control_of_the_same_name_never_reach_the_exporter() {
    // the probe: this source does not check, so no exported app can meet the clash
    let ck = bench_check::check(
        "main.bench",
        &format!("bench 1\n{CLASH}"),
        &bench_check::MemorySources::new(),
    );
    let said: Vec<String> = ck.diagnostics.iter().map(|d| d.diagnostic.message.clone()).collect();
    println!("clash check said: {said:?}");
    assert!(
        said.iter().any(|m| m.contains("declared twice")),
        "the checker must refuse the duplicate name: {said:?}"
    );
}

/// A Program with params but none adjustable (a constant reads the only param) and one with no
/// params: neither record carries a `params` key, so both read and write back as before.
const CONST_ONLY: &str = "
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

const NO_PARAMS: &str = "
pub builder B { k: int = 2 }
record State { total: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(total: p.k) }
  fn step(st: inout State, p: B) { st.total += 1 }
  fn text(st: State, p: B) -> String { return \"{st.total}\" }
}
pub let b = B()
";

#[test]
fn qrev2_a_record_of_a_program_with_no_adjustable_param_carries_no_params_key() {
    for (name, src) in [("conly", CONST_ONLY), ("none", NO_PARAMS)] {
        let mut fix = Fixture::source(name, src);
        fix.program = "b".to_string();
        let body = "  S(b_step(run));\n";
        let Some((_, record, rec)) = drive(&mut fix, body, 1 << 24) else {
            return;
        };
        let text = std::fs::read_to_string(&record).expect("read");
        assert!(
            !text.contains("\"params\""),
            "{name}: the record gained a params key: {text}"
        );
        assert_eq!(rec.params, None, "{name}");
        replays(&fix, &rec);
    }
}

/// A `let` that only names another param (`alias = gain`): it has no table slot of its own, is not
/// adjustable, and is still listed in the record's `params` as wb-run lists it.
const ALIAS: &str = "
let gain = param(1.0, in: 0.0...10.0)
let alias: Param<f64> = gain
pub builder B { g: Param<f64> }
record State { total: f64 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(total: gain.value) }
  fn step(st: inout State, p: B) { st.total += p.g.value }
  fn text(st: State, p: B) -> String { return \"{st.total:.2}\" }
}
pub let b = B().g(gain)
";

#[test]
fn qrev2_an_alias_param_is_not_adjustable_and_still_listed() {
    let mut fix = Fixture::source("aliasp", ALIAS);
    fix.program = "b".to_string();
    let h = bench_export::header::header(fix.ck, &mut fix.eval, "b").expect("header");
    assert!(h.text.contains("b_adjust_gain"), "{}", h.text);
    assert!(!h.text.contains("b_adjust_alias"), "{}", h.text);
    let body = r#"
  S(b_adjust_gain(run, 4.0));
  S(b_step(run));
  show(run, "end");
"#;
    let Some((out, _, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    assert!(out.contains("end text 5.00"), "init 1 + 4: {out}");
    assert_eq!(rec.params.as_ref().map(|p| p.len()), Some(2), "both listed");
    let want = oracle(&fix, "b", &[(ms(1), Param, "gain", "4.0")]);
    assert_eq!(rec.params, want.params, "the params agree with wb-run's");
    replays(&fix, &rec);
}

/// An int param at both ends of its range, and a fraction: C takes an `int32_t`, so a fraction is
/// not expressible; wb-run refuses one. The ends must be accepted (the range is inclusive).
const INTS: &str = "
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
fn qrev2_an_int_param_takes_both_ends_of_its_range() {
    let mut fix = Fixture::source("intp", INTS);
    fix.program = "b".to_string();
    let body = r#"
  S(b_adjust_ticks(run, 0));
  S(b_step(run));
  show(run, "lo");
  S(b_adjust_ticks(run, 9));
  S(b_step(run));
  show(run, "hi");
  S(b_adjust_ticks(run, 10));
"#;
    let Some((out, _, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    // init 3; the step at 0 adds 0; at 9 adds 9
    assert!(out.contains("lo text 3"), "{out}");
    assert!(out.contains("hi text 12"), "{out}");
    assert!(out.contains(") 3\n"), "10 is past 0...9: {out}");
    let want = oracle(&fix, "b", &[(ms(1), Param, "ticks", "0"), (ms(2), Param, "ticks", "9")]);
    let diffs = differences(&rec, &want);
    if !diffs.is_empty() {
        println!("DISAGREEMENT (C app vs wb-run, int):\n{}", diffs.join("\n"));
    }
    assert!(diffs.is_empty(), "{} disagreements", diffs.len());
    replays(&fix, &rec);
}

/// The run object keeps its size: `padj` sits in the padding before `rec_at`, so a Program with
/// adjustable params has the same `bs_run` size as one without, and the header's figure covers it.
#[test]
fn qrev2_the_run_object_keeps_its_size_with_adjustable_params() {
    let sizes = |fix: &mut Fixture, body: &str| -> Option<(usize, u64)> {
        let h = bench_export::header::header(fix.ck, &mut fix.eval, "b").expect("header");
        let (_, exe) = compilers().into_iter().next()?;
        let b = build(fix);
        let main = COMMON.replace("@BODY@", body).replace("@P@", &b.prefix);
        let flags = SAN.to_vec();
        let bin = compile_driver(&b, &main, &exe, &flags);
        let record: PathBuf = b.dir.join("record.json");
        let out = Command::new(bin)
            .arg(&record)
            .arg((1 << 24).to_string())
            .output()
            .expect("runs");
        let text = String::from_utf8(out.stdout).expect("utf-8");
        assert!(out.status.success(), "{text}");
        let n: usize = text
            .lines()
            .find_map(|l| l.strip_prefix("runobj "))
            .expect("the size")
            .parse()
            .expect("a number");
        Some((n, h.memory.run_object))
    };
    let mut none = Fixture::source("q2none", NO_PARAMS);
    none.program = "b".to_string();
    let mut conly = Fixture::source("q2conly", CONST_ONLY);
    conly.program = "b".to_string();
    let mut two = Fixture::source("q2two", TWO);
    two.program = "b".to_string();
    let body = "  printf(\"runobj %zu\\n\", sizeof(bs_run));\n";
    let a = sizes(&mut none, body).expect("a compiler");
    let b = sizes(&mut conly, body).expect("a compiler");
    let c = sizes(&mut two, body).expect("a compiler");
    println!("run object: none {a:?}, constant-read {b:?}, adjustable {c:?}");
    assert_eq!(a.0, b.0, "a param that is not adjustable does not move the run object");
    assert_eq!(a.0, c.0, "adjustable params do not move the run object");
    for (_, run_object) in [a, b, c] {
        assert!(
            a.0 as u64 + 16 <= run_object,
            "the header allows {} for the run object",
            run_object
        );
    }
}

/// A builder holding the SAME param in two fields, the step reading the second: the adjust must
/// reach the slot the step reads, or the step sees the build-time value while the record says the
/// param moved.
const TWICE: &str = "
let gain = param(1.0, in: 0.0...10.0)
pub builder B { g: Param<f64>, h: Param<f64> }
record State { total: f64 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(total: gain.value) }
  fn step(st: inout State, p: B) {
    st.total += p.h.value
  }
  fn text(st: State, p: B) -> String { return \"{st.total:.2}\" }
}
pub let b = B().g(gain).h(gain)
";

#[test]
fn qrev2_a_param_held_in_two_builder_fields_reaches_the_step() {
    let mut fix = Fixture::source("twicep", TWICE);
    fix.program = "b".to_string();
    let body = r#"
  S(b_adjust_gain(run, 5.0));
  printf("builder g %.2f h %.2f\n", b_builder(run).g, b_builder(run).h);
  S(b_step(run));
  show(run, "end");
"#;
    let Some((out, _, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    assert!(
        out.contains("builder g 5.00 h 5.00"),
        "both fields read the live value: {out}"
    );
    // init 1; the step adds the adjusted 5 through the second field
    assert!(out.contains("end text 6.00"), "the step read it: {out}");
    let want = oracle(&fix, "b", &[(ms(1), Param, "gain", "5.0")]);
    let diffs = differences(&rec, &want);
    if !diffs.is_empty() {
        println!("DISAGREEMENT (C app vs wb-run, twice):\n{}", diffs.join("\n"));
    }
    assert!(diffs.is_empty(), "{} disagreements", diffs.len());
    replays(&fix, &rec);
}

/// The number form of a param entry and of the record's `params`: the C record writes wb-run's own
/// number text (`bj_f64_text` for the entry, `wb_base::canonical` at export for `params`), so the
/// value tokens read byte for byte as wb-run's record writes them, including a value whose shortest
/// round-trip form is an exponent and a large whole one.
const NUMFORM: &str = "
let gain = param(1.0, in: 0.0...10.0)
pub builder B { g: Param<f64> }
record State { total: f64 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(total: gain.value) }
  fn step(st: inout State, p: B) {
    st.total += p.g.value
  }
  fn text(st: State, p: B) -> String { return \"{st.total:.2}\" }
}
pub let b = B().g(gain)
";

#[test]
fn qrev2_the_param_number_text_is_wb_runs_form() {
    let mut fix = Fixture::source("numform", NUMFORM);
    fix.program = "b".to_string();
    let body = r#"
  S(b_adjust_gain(run, 0.1));
  S(b_step(run));
  S(b_adjust_gain(run, 10.0));
  S(b_step(run));
"#;
    let Some((_, record, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    let c_text = std::fs::read_to_string(&record).expect("read");
    let want = oracle(
        &fix,
        "b",
        &[(ms(1), Param, "gain", "0.1"), (ms(2), Param, "gain", "10")],
    );
    let w_text = want.to_text();
    let num = |text: &str, after: &str| -> String {
        let i = text.find(after).unwrap_or_else(|| panic!("{after:?} in {text}"));
        text[i + after.len()..]
            .chars()
            .take_while(|c| !matches!(c, ',' | '}'))
            .collect()
    };
    // every `"value":<num>` of a param entry, in order
    let c_nums: Vec<String> = c_text
        .match_indices("\"kind\":\"param\"")
        .map(|(i, _)| num(&c_text[i..], "\"value\":"))
        .collect();
    let w_nums: Vec<String> = w_text
        .match_indices("\"kind\":\"param\"")
        .map(|(i, _)| num(&w_text[i..], "\"value\":"))
        .collect();
    println!("C param numbers: {c_nums:?}");
    println!("wb-run param numbers: {w_nums:?}");
    assert_eq!(c_nums, w_nums, "the entry number texts agree");
    // the params object's number text
    let c_params = num(&c_text, "\"params\":");
    let w_params = num(&w_text, "\"params\":");
    println!("C params: {c_params}");
    println!("wb-run params: {w_params}");
    assert_eq!(c_params, w_params, "the params number texts agree");
    assert_eq!(rec.params, want.params);
}

/// A Program with no `clock` function at all (the default clock) and a param its step reads.
const NO_CLOCK: &str = "
let gain = param(1.0, in: 0.0...10.0)
pub builder B { g: Param<f64> }
record State { total: f64 = 0.0 }
pub language B {
  fn init(p: B) -> State { return State(total: gain.value) }
  fn step(st: inout State, p: B) {
    st.total += p.g.value
  }
  fn text(st: State, p: B) -> String { return \"{st.total:.2}\" }
}
pub let b = B().g(gain)
";

#[test]
fn qrev2_a_program_with_no_clock_takes_a_param_adjust() {
    let mut fix = Fixture::source("noclock", NO_CLOCK);
    fix.program = "b".to_string();
    let body = r#"
  S(b_adjust_gain(run, 4.0));
  S(b_step(run));
  show(run, "end");
"#;
    let Some((out, _, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    // init 1; the step adds the adjusted 4
    assert!(out.contains("end text 5.00"), "{out}");
    let want = oracle(&fix, "b", &[(ms(1), Param, "gain", "4.0")]);
    let diffs = differences(&rec, &want);
    if !diffs.is_empty() {
        println!("DISAGREEMENT (C app vs wb-run, no clock):\n{}", diffs.join("\n"));
    }
    assert!(diffs.is_empty(), "{} disagreements", diffs.len());
    replays(&fix, &rec);
}

/// A `to:` Control over a plain builder field AND an adjustable param, both moved in one instant: on a
/// demand Program the instant runs `init` again, which must read BOTH new values, and the record logs
/// the target and the param at that one instant.
const BOTH: &str = "
use view { Node, View, el, text }
let gain = param(1.0, in: 0.0...10.0)
pub builder B { scale: f64 in 0.0...10.0 = 2.0, g: Param<f64> }
record State { total: f64 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(total: p.scale * gain.value) }
  fn step(st: inout State, p: B) {
    st.total += p.g.value
  }
  fn text(st: State, p: B) -> String { return \"{st.total:.2}\" }
}
pub ui B {
  fn face(st: State, p: B, v: View) -> Node { return el(.div, .(), [text(\"x\")]) }
  control size = .number(to: (p) => p.scale)
}
pub let b = B().g(gain)
";

#[test]
fn qrev2_a_target_adjust_and_a_param_adjust_in_one_instant() {
    let mut fix = Fixture::source("bothp", BOTH);
    fix.program = "b".to_string();
    let body = r#"
  S(b_adjust_size(run, 4.0));
  S(b_adjust_gain(run, 3.0));
  S(b_step(run));
  show(run, "end");
"#;
    let Some((out, _, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    // init 1: 2*1; the instant's reinit: 4*3; the step adds 3
    assert!(out.contains("end text 15.00"), "the reinit read both: {out}");
    let want = oracle(
        &fix,
        "b",
        &[(ms(1), Target, "scale", "4.0"), (ms(1), Param, "gain", "3.0")],
    );
    let diffs = differences(&rec, &want);
    if !diffs.is_empty() {
        println!("DISAGREEMENT (C app vs wb-run, both):\n{}", diffs.join("\n"));
    }
    assert!(diffs.is_empty(), "{} disagreements", diffs.len());
    replays(&fix, &rec);
}

/// A frame-clock Program: the adjust reaches the next frame's instant.
const FRAME: &str = "
let rate = param(1.0, in: 0.5...2.0)
pub builder B { k: int = 2 }
record State { n: int = 0, last: f64 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .frame }
  fn init(p: B) -> State { return State(last: rate.value) }
  fn step(st: inout State, p: B) {
    st.n += 1
    st.last = rate.value
  }
  fn text(st: State, p: B) -> String { return \"{st.n} {st.last:.2}\" }
}
pub let b = B()
";

#[test]
fn qrev2_a_frame_program_logs_a_param_adjust_at_the_next_frame() {
    let mut fix = Fixture::source("framep", FRAME);
    fix.program = "b".to_string();
    let body = r#"
  S(b_step(run));
  S(b_adjust_rate(run, 1.5));
  S(b_step(run));
  show(run, "end");
"#;
    let Some((out, _, rec)) = drive(&mut fix, body, 1 << 24) else {
        return;
    };
    assert!(out.contains("end text 2 1.50"), "{out}");
    let mut run = Run::start(fix.ck, "b", RunOptions::default()).expect("a run");
    assert!(run.step().expect("steps").is_some());
    run.input(Input::param(
        Seconds::new(1, 60).expect("t"),
        "rate",
        parse("1.5").expect("json"),
    ))
    .expect("set");
    assert!(run.step().expect("steps").is_some());
    let want = run.record();
    let diffs = differences(&rec, &want);
    if !diffs.is_empty() {
        println!("DISAGREEMENT (C app vs wb-run, frame):\n{}", diffs.join("\n"));
    }
    assert!(diffs.is_empty(), "{} disagreements", diffs.len());
    replays(&fix, &rec);
}
