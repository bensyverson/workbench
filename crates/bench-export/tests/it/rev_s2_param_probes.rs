//! Review probes (leaf s-rev2) over `<p>_adjust_<param>`: one differential driver that plays the same
//! adjusts through the C app and `wb-run`, and prints every disagreement of the record (entries, stamps,
//! hashes, params, replay on tree and the IR/LIR engines).

use crate::cc::compilers;
use crate::fixtures::Fixture;
use crate::record::{SAN, read};
use crate::session::{build, compile_driver};
use std::process::Command;
use wb_base::canonical;
use wb_run::{EngineKind, Run, RunOptions, RunRecord, replay};

const COMMON: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include "@P@.c"
static int sink(void *ctx, const char *t, size_t n) { return fwrite(t, 1, n, (FILE *)ctx) == n ? 0 : 1; }
static void show(@P@_run *run, const char *tag) {
  wb_text t;
  if (@P@_text(run, &t) == WB_OK) printf("%s text %.*s\n", tag, (int)t.len, t.utf8);
}
#define S(x) printf(#x " %d\n", (int)(x))
int main(int argc, char **argv) {
  (void)argc;
  size_t size = (size_t)1 << 24;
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

pub struct Played {
    pub out: String,
    pub rec: RunRecord,
    pub text: String,
}

pub fn drive(fix: &mut Fixture, body: &str) -> Option<Played> {
    let (_, exe) = compilers().into_iter().next()?;
    let b = build(fix);
    let main = COMMON.replace("@BODY@", body).replace("@P@", &b.prefix);
    let bin = compile_driver(&b, &main, &exe, SAN);
    let record = b.dir.join("record.json");
    let out = Command::new(bin).arg(&record).output().expect("runs");
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(
        out.status.success(),
        "{:?}\n{text}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let (rtext, rec) = read(&record);
    Some(Played {
        out: text,
        rec,
        text: rtext,
    })
}

/// Every disagreement between the C record and wb-run's record of the same inputs, then the replay on each
/// engine that needs no host; an empty list is agreement.
pub fn disagreements(fix: &Fixture, p: &Played) -> Vec<String> {
    let mut d: Vec<String> = Vec::new();
    let got = &p.rec;
    let mut run = Run::start(fix.ck, &fix.program, RunOptions::default()).expect("a run");
    for i in &got.log.inputs {
        if let Err(e) = run.input(i.clone()) {
            d.push(format!(
                "wb-run refuses the logged input {} {}: {e:?}",
                i.name,
                i.t.text()
            ));
        }
    }
    let _ = run.run_until(got.t);
    let want = run.record();
    let a = canonical(&got.log.to_json());
    let b = canonical(&want.log.to_json());
    if a != b {
        d.push(format!("log differs\n  c : {a}\n  wb: {b}"));
    }
    if got.init != want.init {
        d.push("init hash differs".into());
    }
    if got.params != want.params {
        d.push(format!("params differ: c {:?} wb {:?}", got.params, want.params));
    }
    let t = |r: &RunRecord| r.hashes.iter().map(|h| h.t.text()).collect::<Vec<_>>();
    if t(got) != t(&want) {
        d.push(format!("instants differ: c {:?} wb {:?}", t(got), t(&want)));
    }
    for (g, w) in got.hashes.iter().zip(&want.hashes) {
        if let Some(h) = g.hash
            && Some(h) != w.hash
        {
            d.push(format!("hash at {} differs", g.t.text()));
        }
        if g.inputs != w.inputs {
            d.push(format!(
                "inputs applied at {}: c {:?} wb {:?}",
                g.t.text(),
                g.inputs,
                w.inputs
            ));
        }
    }
    for engine in [EngineKind::Tree, EngineKind::Ir, EngineKind::Lir] {
        let opts = RunOptions {
            engine,
            ..RunOptions::default()
        };
        match replay(fix.ck, got, opts) {
            Err(e) => d.push(format!("replay {engine:?} refused: {e:?}")),
            Ok(r) => {
                if let Some(e) = r.diverged {
                    d.push(format!("replay {engine:?} diverged: {e:?}"));
                }
            }
        }
    }
    d
}

fn check(name: &str, src: &str, body: &str) -> Option<(Fixture, Played)> {
    let mut fix = Fixture::source(name, src);
    fix.program = "b".to_string();
    let p = drive(&mut fix, body)?;
    println!("---- {name}\n{}\n{}", p.out, p.text);
    let d = disagreements(&fix, &p);
    for l in &d {
        println!("DISAGREE {name}: {l}");
    }
    assert!(d.is_empty(), "{name}: {d:?}");
    Some((fix, p))
}

/// A language over a gain param, with the clock and the step line given.
fn prog(clock: &str, step: bool, read_in_step: bool) -> String {
    let stepfn = if step {
        if read_in_step {
            "fn step(st: inout State, p: B) { st.steps += 1\n st.total += p.g.value }"
        } else {
            "fn step(st: inout State, p: B) { st.steps += 1 }"
        }
    } else {
        ""
    };
    format!(
        "
let gain = param(1.0, in: 0.0...10.0)
let other = param(2.0, in: -100.0...100.0)
pub builder B {{ k: int = 2, g: Param<f64>, o: Param<f64> }}
record State {{ total: f64 = 0.0, steps: int = 0 }}
pub language B {{
  fn clock(p: B) -> Clock {{ return {clock} }}
  fn init(p: B) -> State {{ return State(total: f64(p.k) * gain.value) }}
  {stepfn}
  fn text(st: State, p: B) -> String {{ return \"{{st.total:.2}} {{st.steps}} {{p.g.value:.2}} {{p.o.value:.2}}\" }}
}}
pub let b = B().g(gain).o(other)
"
    )
}

const SEQ: &str = r#"
  S(b_adjust_gain(run, 5.0));
  S(b_step(run));
  S(b_adjust_gain(run, 6.0));
  S(b_adjust_gain(run, 7.0));
  S(b_step(run));
  S(b_adjust_gain(run, 3.0));
  S(b_adjust_other(run, 9.5));
  S(b_step(run));
  S(b_adjust_other(run, 9.5));
  S(b_step(run));
  S(b_step(run));
  show(run, "end");
"#;

#[test]
fn demand_with_step_reading_param() {
    check("dm_read", &prog(".demand", true, true), SEQ);
}

#[test]
fn demand_step_does_not_read_param() {
    check("dm_noread", &prog(".demand", true, false), SEQ);
}

#[test]
fn tick_with_step() {
    check("tk_read", &prog(".tick(seconds: 0.25)", true, true), SEQ);
}

#[test]
fn frame_with_step() {
    check("fr_read", &prog(".frame", true, true), SEQ);
}

#[test]
fn no_clock_decl_with_step() {
    // a Program with no `clock` hook: the default clock
    let src = prog(".demand", true, true).replace("fn clock(p: B) -> Clock { return .demand }", "");
    check("noclk", &src, SEQ);
}

/// Same value as in force, and -0.0, and the refusals: nothing logged for a refused one.
#[test]
fn same_value_negzero_and_refusals() {
    check(
        "edge",
        &prog(".demand", true, true),
        r#"
  S(b_adjust_gain(run, 1.0));
  S(b_step(run));
  S(b_adjust_gain(run, -0.0));
  S(b_step(run));
  S(b_adjust_gain(run, 10.0));
  S(b_adjust_gain(run, 10.000000001));
  S(b_adjust_gain(run, 1.0 / 0.0));
  S(b_adjust_other(run, 1.0 / 0.0));
  S(b_adjust_other(run, -1.0 / 0.0));
  S(b_adjust_other(run, 0.0 / 0.0));
  S(b_adjust_other(run, 99.5));
  S(b_adjust_other(run, 100.5));
  S(b_step(run));
  show(run, "end");
"#,
    );
}

/// An adjust and a `to:` Control in the same instant.
const WITH_CONTROL: &str = "
use view { Node, View, el, text }
let gain = param(1.0, in: 0.0...10.0)
pub builder B { k: int in 0...9 = 2, g: Param<f64> }
record State { total: f64 = 0.0, steps: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(total: f64(p.k) * gain.value) }
  fn step(st: inout State, p: B) { st.steps += 1
    st.total += p.g.value * f64(p.k) }
  fn text(st: State, p: B) -> String { return \"{st.total:.2} {st.steps} {p.g.value:.2} {p.k}\" }
}
pub ui B {
  fn face(st: State, p: B, v: View) -> Node { return el(.div, .(), [text(\"x\")]) }
  control kk = .number(to: (p) => p.k)
}
pub let b = B().g(gain)
";

#[test]
fn param_then_control_in_one_instant() {
    check(
        "ctl",
        WITH_CONTROL,
        r#"
  S(b_adjust_gain(run, 4.0));
  S(b_adjust_kk(run, 5));
  S(b_step(run));
  S(b_adjust_kk(run, 6));
  S(b_adjust_gain(run, 2.0));
  S(b_step(run));
  show(run, "end");
"#,
    );
}

/// A param read by the text hook only, the step reads nothing of it, aliased `let a = gain`.
const ALIAS: &str = "
let gain = param(1.0, in: 0.0...10.0)
let a: Param<f64> = gain
pub builder B { k: int = 2, g: Param<f64> }
record State { steps: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) { st.steps += 1 }
  fn text(st: State, p: B) -> String { return \"{st.steps} {p.g.value:.2} {a.value:.2}\" }
}
pub let b = B().g(a)
";

#[test]
fn aliased_param() {
    check(
        "alias",
        ALIAS,
        r#"
  S(b_adjust_gain(run, 4.0));
  S(b_step(run));
  show(run, "end");
"#,
    );
}

/// Param read through a helper fn from the step.
const HELPER: &str = "
let gain = param(1.0, in: 0.0...10.0)
fn scaled(x: f64) -> f64 { return x * gain.value }
pub builder B { k: int = 2 }
record State { total: f64 = 0.0, steps: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) { st.steps += 1
    st.total += scaled(1.0) }
  fn text(st: State, p: B) -> String { return \"{st.total:.2} {st.steps}\" }
}
pub let b = B()
";

#[test]
fn helper_reads_param_with_no_builder_field() {
    check(
        "helper",
        HELPER,
        r#"
  S(b_adjust_gain(run, 4.0));
  S(b_step(run));
  S(b_adjust_gain(run, 8.0));
  S(b_step(run));
  show(run, "end");
"#,
    );
}

/// Int params, one with a range and one without.
const INTS: &str = "
let n = param(3, in: 0...9)
let m = param(5, in: -2000000000...2000000000)
pub builder B { a: Param<int>, c: Param<int> }
record State { total: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.5) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) { st.total += int(p.a.value) * 100 + int(p.c.value) }
  fn text(st: State, p: B) -> String { return \"{st.total}\" }
}
pub let b = B().a(n).c(m)
";

#[test]
fn int_params() {
    check(
        "ints",
        INTS,
        r#"
  S(b_step(run));
  S(b_adjust_n(run, 9));
  S(b_adjust_n(run, 10));
  S(b_adjust_n(run, -1));
  S(b_adjust_m(run, -2000000000));
  S(b_step(run));
  S(b_adjust_m(run, 2147483647));
  S(b_step(run));
  show(run, "end");
"#,
    );
}

/// A param a constant reads only between the range's ends (the export samples the ends, `rebuilds`).
const MIDDLE: &str = "
let speed = param(0.0, in: 0.0...100.0)
let near: bool = (speed.value > 40.0) && (speed.value < 60.0)
let other = param(1.0, in: 0.0...10.0)
pub builder B { s: Param<f64> }
record State { total: f64 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) { st.total += if near { 1.0 } else { 100.0 } + other.value }
  fn text(st: State, p: B) -> String { return \"{st.total:.2} {p.s.value:.1}\" }
}
pub let b = B().s(speed)
";

#[test]
fn constant_reads_param_only_in_the_middle() {
    let mut fix = Fixture::source("middle", MIDDLE);
    fix.program = "b".to_string();
    let h = bench_export::header::header(fix.ck, &mut fix.eval, "b").expect("header");
    // the reference: wb-run treats a move to 80 as a rebuild (the constant `near` changes)
    assert!(
        !h.text.contains("b_adjust_speed"),
        "speed is read by the constant `near`; moving it rebuilds in wb-run, so it is not adjustable:\n{}",
        h.text
    );
}

#[test]
fn the_param_a_middle_reading_constant_leaves_out_does_not_disagree_with_wb_run() {
    check(
        "middle2",
        MIDDLE,
        r#"
  S(b_adjust_other(run, 5.0));
  S(b_step(run));
  S(b_adjust_other(run, 7.0));
  S(b_step(run));
  show(run, "end");
"#,
    );
}

/// The builder holds one param in two fields.
const TWICE: &str = "
let gain = param(1.0, in: 0.0...10.0)
pub builder B { g: Param<f64>, h: Param<f64> }
record State { total: f64 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) { st.total += p.g.value + 10.0 * p.h.value }
  fn text(st: State, p: B) -> String { return \"{st.total:.2} {p.g.value:.2} {p.h.value:.2}\" }
}
pub let b = B().g(gain).h(gain)
";

#[test]
fn builder_holding_a_param_in_two_fields() {
    let mut fix = Fixture::source("twice", TWICE);
    fix.program = "b".to_string();
    let body = r#"
  S(b_adjust_gain(run, 5.0));
  printf("builder g %.2f h %.2f\n", b_builder(run).g, b_builder(run).h);
  S(b_step(run));
  show(run, "end");
  printf("builder g %.2f h %.2f\n", b_builder(run).g, b_builder(run).h);
"#;
    let p = drive(&mut fix, body).expect("a compiler");
    println!("{}", p.out);
    assert!(
        p.out.contains("builder g 5.00 h 5.00"),
        "every builder read of the param shows the live value (the hooks read 5.00 for both):\n{}",
        p.out
    );
}

/// A param adjusted through a `to:` Control, a second Control over it, and a Control over another place.
const CLASH: &str = "
use view { Node, View, el, text }
let kk = param(1.0, in: 0.0...10.0)
pub builder B { k: int in 0...9 = 2, g: Param<f64> }
record State { total: f64 = 0.0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) { st.total += p.g.value * f64(p.k) }
  fn text(st: State, p: B) -> String { return \"{st.total:.2}\" }
}
pub ui B {
  fn face(st: State, p: B, v: View) -> Node { return el(.div, .(), [text(\"x\")]) }
  control kz = .number(to: (p) => p.k)
  control other = .number(to: (p) => p.g.value)
  control again = .number(to: (p) => p.g.value)
}
pub let b = B().g(kk)
";

#[test]
fn a_param_and_a_control_with_one_name() {
    let mut fix = Fixture::source("clash", CLASH);
    fix.program = "b".to_string();
    let r = bench_export::header::header(fix.ck, &mut fix.eval, "b");
    match r {
        Err(e) => println!("header refused: {e:?}"),
        Ok(h) => {
            println!("{}", h.text);
            println!("not adjustable: {:?}", h.not_adjustable());
            let n = h.text.matches("wb_status b_adjust_other(").count();
            assert!(n <= 1, "b_adjust_other declared {n} times");
        }
    }
}

fn many(n: usize) -> String {
    let mut s = String::from("use view { Node, View, el, text }\n");
    for i in 0..n {
        s += &format!("let p{i} = param(1.0, in: 0.0...10.0)\n");
    }
    s += "pub builder B { ";
    s += &(0..n)
        .map(|i| format!("g{i}: Param<f64>"))
        .collect::<Vec<_>>()
        .join(", ");
    s += " }\nrecord State { total: f64 = 0.0 }\npub language B {\n  fn clock(p: B) -> Clock { return .demand }\n  fn init(p: B) -> State { return State() }\n  fn step(st: inout State, p: B) { st.total += ";
    s += &(0..n)
        .map(|i| format!("p.g{i}.value * {}.0", i + 1))
        .collect::<Vec<_>>()
        .join(" + ");
    s += " }\n  fn text(st: State, p: B) -> String { return \"{st.total:.2}\" }\n}\n";
    s += "pub ui B {\n  fn face(st: State, p: B, v: View) -> Node { return el(.div, .(), [text(\"x\")]) }\n";
    s += &format!("  control last = .number(to: (p) => p.g{}.value)\n}}\n", n - 1);
    s += "pub let b = B()";
    for i in 0..n {
        s += &format!(".g{i}(p{i})");
    }
    s.push('\n');
    s
}

#[test]
fn thirty_three_params_the_last_is_left_out_and_the_mask_holds() {
    let src = many(33);
    let mut fix = Fixture::source("many33", &src);
    fix.program = "b".to_string();
    let h = bench_export::header::header(fix.ck, &mut fix.eval, "b").expect("header");
    println!("not adjustable: {:?}", h.not_adjustable());
    assert!(h.text.contains("b_adjust_p31"), "the 32nd is adjustable");
    assert!(!h.text.contains("b_adjust_p32("), "the 33rd is not");
    assert!(
        !h.text.contains("b_adjust_last("),
        "a Control over the 33rd has no function either"
    );
    check(
        "many33",
        &src,
        r#"
  S(b_adjust_p31(run, 2.0));
  S(b_adjust_p0(run, 3.0));
  S(b_adjust_p16(run, 4.0));
  S(b_step(run));
  S(b_adjust_p31(run, 5.0));
  S(b_step(run));
  show(run, "end");
"#,
    );
}

const NASTY: &str = "
let v = param(0.0, in: -1.7976931348623157e308...1.7976931348623157e308)
pub builder B { g: Param<f64> }
record State { x: f64 = 0.0, bits: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) { st.x = p.g.value
    st.bits += 1 }
  fn text(st: State, p: B) -> String { return \"{st.x}\" }
}
pub let b = B().g(v)
";

#[test]
fn nasty_doubles_round_trip_through_the_record() {
    let vals = [
        "0.1",
        "1e-7",
        "123456789.12345679",
        "5e-324",
        "1.7976931348623157e308",
        "-0.0",
        "1e21",
        "4.35",
        "9007199254740993.0",
        "2.2250738585072014e-308",
        "0.30000000000000004",
        "-1e-320",
    ];
    let mut body = String::new();
    for v in vals {
        body += &format!("  S(b_adjust_v(run, {v}));\n  S(b_step(run));\n");
    }
    body += "  S(b_step(run));\n";
    check("nasty", NASTY, &body);
}

#[test]
fn an_aliased_param_is_listed_in_the_not_adjustable_set() {
    let mut fix = Fixture::source("alias2", ALIAS);
    fix.program = "b".to_string();
    let h = bench_export::header::header(fix.ck, &mut fix.eval, "b").expect("header");
    println!("not adjustable: {:?}\n{}", h.not_adjustable(), h.text);
    assert!(
        h.not_adjustable().iter().any(|(n, _)| n == "a"),
        "{:?}",
        h.not_adjustable()
    );
}

/// A header of `src`'s program `b`, and the names it offers an adjust for.
fn adjustable(src: &str) -> (String, Vec<(String, String)>) {
    let mut fix = Fixture::source("dep", src);
    fix.program = "b".to_string();
    let h = bench_export::header::header(fix.ck, &mut fix.eval, "b").expect("header");
    (h.text.clone(), h.not_adjustable().to_vec())
}

fn program_with_constant(consts: &str) -> String {
    format!(
        "
let a = param(0.0, in: 0.0...10.0)
let c = param(0.0, in: 0.0...10.0)
let d = param(0.0, in: 0.0...10.0)
{consts}
pub builder B {{ x: Param<f64> }}
record State {{ total: f64 = 0.0 }}
pub language B {{
  fn clock(p: B) -> Clock {{ return .demand }}
  fn init(p: B) -> State {{ return State() }}
  fn step(st: inout State, p: B) {{ st.total += if near {{ 1.0 }} else {{ 100.0 }} + c.value + d.value }}
  fn text(st: State, p: B) -> String {{ return \"{{st.total:.2}} {{p.x.value:.1}}\" }}
}}
pub let b = B().x(a)
"
    )
}

#[test]
fn a_constant_reading_two_params_leaves_both_out() {
    // each param alone, the other at its build value, never crosses the threshold at the range's ends
    let (text, left) = adjustable(&program_with_constant(
        "let near: bool = (a.value + c.value) > 10.0 && (a.value + c.value) < 12.0",
    ));
    assert!(!text.contains("b_adjust_a"), "{text}");
    assert!(!text.contains("b_adjust_c"), "{text}");
    assert!(text.contains("b_adjust_d"), "{text}");
    assert!(
        left.iter().any(|(n, _)| n == "a") && left.iter().any(|(n, _)| n == "c"),
        "{left:?}"
    );
}

#[test]
fn a_constant_reading_a_param_through_a_helper_and_another_constant_leaves_it_out() {
    let (text, _) = adjustable(&program_with_constant(
        "fn mid(x: f64) -> bool { return x > 4.0 && x < 6.0 }
let m: bool = mid(a.value)
let near: bool = m",
    ));
    assert!(!text.contains("b_adjust_a"), "{text}");
    assert!(text.contains("b_adjust_c") && text.contains("b_adjust_d"), "{text}");
}

#[test]
fn a_constant_reading_a_param_through_a_record_field_leaves_it_out() {
    let (text, _) = adjustable(&program_with_constant(
        "record W { v: f64 }
let w: W = W(v: a.value * 2.0)
let near: bool = w.v > 8.0 && w.v < 12.0",
    ));
    assert!(!text.contains("b_adjust_a"), "{text}");
}

/// wb-run refuses a `param` input named for an alias (N008), as C has no adjust for it: they agree.
#[test]
fn wb_run_refuses_a_param_input_named_for_an_alias_as_c_has_no_function_for_it() {
    let mut fix = Fixture::source("alias3", ALIAS);
    fix.program = "b".to_string();
    let mut run = Run::start(fix.ck, &fix.program, RunOptions::default()).expect("a run");
    let t = wb_run::Seconds::new(1, 1000).expect("a time");
    let by_alias = run.input(wb_run::Input::param(t, "a", wb_base::Value::Number(4.0)));
    assert_eq!(by_alias.expect_err("refused").code, "N008");
    run.input(wb_run::Input::param(t, "gain", wb_base::Value::Number(4.0)))
        .expect("the param itself takes it");
    let h = bench_export::header::header(fix.ck, &mut fix.eval, "b").expect("header");
    assert!(
        h.text.contains("b_adjust_gain") && !h.text.contains("b_adjust_a("),
        "{}",
        h.text
    );
}
