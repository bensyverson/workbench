//! Review probes of the C run object and its typed ports (fbad7e35, 199da520), by an independent review.
//! The comparison drives the same seeded logs through the generated C and `wb-run`'s own run over six
//! Programs and lists EVERY disagreement; the hand-picked probes reach what the comparison cannot:
//! hostile arguments, buffers at the header's edge, a second run in the same process, a give that runs
//! out of memory, and reads after a trap or a close.

use crate::cc::compilers;
use crate::fixtures::Fixture;
use crate::ports::{self, Arg, Op, build, compile_driver, compiled, play_collect};
use crate::session::VOICE;
use std::process::Command;

/// The bytes of `s` as lower-case hex, the way the driver prints text.
fn hex_of(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

/// A xorshift stream, so a log is its seed (`WB_SEED=<n>` replays one).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn seed_base() -> u64 {
    std::env::var("WB_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0x5eed)
}

const WORDS: [&str; 6] = ["", "a", "h\u{e9}llo", "\u{65e5}\u{672c}\u{8a9e}", "x y", "\u{1d120}"];

const TAP: &[&str] = &["x", "kind", "n", "note"];
const KINDS: [&str; 3] = ["a", "b", "c"];

const SLICE_INPUTS: &[&str] = &[
    "give_tap",
    "set_lens",
    "give_cmd_go",
    "give_cmd_stop",
    "give_cmd_bump",
    "give_look",
];

fn tap(x: f64, k: u32, n: i64, note: &str) -> Op {
    Op::give(
        "give_tap",
        "tap",
        TAP,
        vec![Arg::F(x), Arg::E(k, KINDS[k as usize]), Arg::I(n), Arg::S(note.into())],
    )
}

fn go(x: f64, label: &str) -> Op {
    Op::give(
        "give_cmd_go",
        "go",
        &["x", "label"],
        vec![Arg::F(x), Arg::S(label.into())],
    )
}
fn stop() -> Op {
    Op::give("give_cmd_stop", "stop", &[], vec![])
}
fn bump(by: i64) -> Op {
    Op::give("give_cmd_bump", "bump", &["by"], vec![Arg::I(by)])
}
fn look(x: f64) -> Op {
    Op::give(
        "give_look",
        "look",
        TAP,
        vec![Arg::F(x), Arg::E(0, "a"), Arg::I(0), Arg::S(String::new())],
    )
}
fn lens(v: f64) -> Op {
    Op::set("set_lens", "lens", &[], vec![Arg::F(v)])
}

/// A log of the slice's calls from one seed, with the boundaries the type allows: a number at each end
/// of its range, an integer at the extremes of `i64`, the default lens value again, values past the
/// range, every enum member, and every text.
fn boundary_log(seed: u64, len: usize) -> Vec<Op> {
    let mut r = Rng(seed.wrapping_mul(0x9e3779b97f4a7c15) | 1);
    let mut v = Vec::new();
    let mut last_lens = 1.0;
    for k in 0..len {
        match r.below(100) {
            0..=29 => {
                // x at the range ends and past them; n at the extremes of i64; every enum member
                let x = match r.below(6) {
                    0 => 0.0,
                    1 => 1.0,
                    2 => 1.3,
                    _ => r.unit(),
                };
                // `n` is `int`, which is i32: its extremes are the boundaries the type holds
                let n = match r.below(5) {
                    0 => i32::MIN as i64,
                    1 => i32::MAX as i64,
                    2 => 0,
                    _ => r.below(40) as i64 - 20,
                };
                v.push(tap(x, r.below(3) as u32, n, WORDS[r.below(6) as usize]));
            }
            30..=39 => v.push(go(
                match r.below(4) {
                    0 => 0.0,
                    1 => 1.0,
                    _ => r.unit(),
                },
                WORDS[r.below(6) as usize],
            )),
            40..=44 => v.push(stop()),
            45..=51 => v.push(bump(match r.below(5) {
                0 => i32::MIN as i64,
                1 => i32::MAX as i64,
                _ => r.below(100) as i64 - 50,
            })),
            52..=58 => {
                let x = match r.below(8) {
                    0 => -2.0,
                    1 => 0.0,
                    2 => 1.0,
                    _ => r.unit(),
                };
                v.push(look(x));
            }
            59..=66 => {
                let x = match r.below(7) {
                    0 => 9.0,
                    1 => 0.5,
                    2 => 4.0,
                    3 | 4 => last_lens,
                    _ => 0.5 + r.unit() * 3.5,
                };
                if (0.5..=4.0).contains(&x) {
                    last_lens = x;
                }
                v.push(lens(x));
            }
            67..=70 if k > 8 => {
                // the long text, past one block's worth of bytes
                let note = "a very long note that goes past a hundred bytes so the give copies it whole: \
                              {k} {k} {k} {k} {k} {k} {k} {k} {k} {k} {k} {k}"
                    .replace("{k}", &k.to_string());
                v.push(tap(0.5, 0, 0, &note));
            }
            _ => v.push(Op::Step),
        }
    }
    v.push(Op::Step);
    v
}

/// A demand-clock Program whose event input holds text: a give that runs out of memory copying its text
/// must trap (at the step's declaration) and discard the run.
const OOM: &str = r#"
pub builder Oom { n: int = 0 }
record Note { text: String }
record State { note: String = "" }
pub language Oom {
  fn clock(p: Oom) -> Clock { return .demand }
  fn init(p: Oom) -> State { return State() }
  fn step(st: inout State, p: Oom, ev: [Note max 2]) {
    for e in ev {
      st.note = e.text
    }
  }
}
pub let oom = Oom()
"#;

/// A demand-clock Program with one event input whose step indexes its list one past the end on the third
/// step: a trap the probe drives, then asks what every call answers after it.
const TRAPPORT: &str = r#"
pub builder TrapPort { n: int = 0 }
record Ev { v: int }
record State { xs: [int] = [1, 2, 3], at: int = 0, got: int = 0 }
pub language TrapPort {
  fn clock(p: TrapPort) -> Clock { return .demand }
  fn init(p: TrapPort) -> State { return State() }
  fn step(st: inout State, p: TrapPort, ev: [Ev max 4]) {
    for e in ev {
      st.at += 1
      st.got = st.xs[st.at]
    }
  }
}
pub let trapport = TrapPort()
"#;

/// The C run traps where the interpreter traps (the same kind and the same place), and after the trap
/// every call answers WB_BAD_CALL or a zero value, `close` is still safe, and the discarded run's blocks
/// are left (a trapped run is not dropped from).
#[test]
fn a_trapped_run_answers_bad_call_after_the_trap_and_the_trap_is_the_interpreters() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = Fixture::source("trapport", TRAPPORT);
    let b = build(&mut fix);
    let p = &b.prefix;
    // the give function the header declares for the event input
    let give = format!("{p}_give_ev");
    assert!(
        b.s.header.protos.iter().any(|x| x.name == give),
        "{}: no {give} in {:?}",
        fix.name,
        b.s.header.protos.iter().map(|x| &x.name).collect::<Vec<_>>()
    );
    let main = format!(
        r#"
#define WB_TEST_HOOKS 1
#include "{p}.c"
#include <stdio.h>
#include <stdlib.h>
int main(void) {{
  size_t size = 1 << 20;
  unsigned char *buf = malloc(size);
  {p}_run *run = NULL;
  wb_options o; wb_status s;
  memset(&o, 0, sizeof o);
  s = {p}_open(buf, size, NULL, &o, &run);
  printf("open %d\n", s);
  s = {give}(run, 1); printf("give1 %d\n", s);
  s = {p}_step(run); printf("step1 %d\n", s);
  s = {give}(run, 2); printf("give2 %d\n", s);
  s = {p}_step(run); printf("step2 %d\n", s);
  s = {give}(run, 3); printf("give3 %d\n", s);
  s = {p}_step(run); printf("step3 %d\n", s);
  s = {give}(run, 4); printf("give-after-trap %d\n", s);
  s = {p}_step(run); printf("step-after-trap %d\n", s);
  {{ {p}_State st = {p}_state(run); printf("state-after-trap %d %d\n", st.at, st.got); }}
  {{ wb_trap t = {p}_trap(run); printf("trap %d %s %s %u %u %s\n", (int)t.kind, t.name, t.file, t.line, t.column, t.function); }}
  printf("close %d\n", {p}_close(run));
  printf("step-after-close %d\n", {p}_step(run));
  printf("give-after-close %d\n", {give}(run, 5));
  printf("close-again %d\n", {p}_close(run));
  free(buf);
  return 0;
}}
"#
    );
    let bin = compile_driver(
        &b,
        &main,
        &exe,
        &[
            "-O1",
            "-DBOUNDS",
            "-fsanitize=address,undefined",
            "-fno-sanitize-recover=undefined",
        ],
    );
    let out = Command::new(&bin).output().expect("runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).expect("utf-8");

    // the oracle: the same three gives and steps; the third step traps
    let mut oracle = ports::Oracle::new(&fix, 0);
    for v in [1, 2] {
        oracle
            .input(&Op::give("give_ev", "ev", &["v"], vec![Arg::I(v)]))
            .expect("given");
        oracle.step();
    }
    oracle
        .input(&Op::give("give_ev", "ev", &["v"], vec![Arg::I(3)]))
        .expect("given");
    let e = oracle.step_res().expect_err("the oracle traps on the third step");
    assert_eq!(e.code, "N015", "the oracle's stop is a trap: {e:?}");
    let at = e.at.as_ref().expect("the trap has a place");

    // the C run's trap is the interpreter's kind and place
    let want_trap = format!("trap 1 index {} {} {} ", at.path, at.line, at.column);
    assert!(text.contains(&want_trap), "want `{want_trap}` in:\n{text}");
    assert!(
        text.contains("step3 2\n"),
        "the trapping step answers WB_TRAPPED (2): {text}"
    );
    // after the trap: a give, a step and a state read answer WB_BAD_CALL / zero; close is safe
    assert!(
        text.contains("give-after-trap 6\n"),
        "a give after a trap is WB_BAD_CALL: {text}"
    );
    assert!(
        text.contains("step-after-trap 6\n"),
        "a step after a trap is WB_BAD_CALL: {text}"
    );
    assert!(
        text.contains("state-after-trap 0 0\n"),
        "a state read after a trap is zero: {text}"
    );
    assert!(text.contains("close 0\n"), "close is still safe after a trap: {text}");
    assert!(
        text.contains("step-after-close 6\n"),
        "a step after close is WB_BAD_CALL: {text}"
    );
    assert!(
        text.contains("give-after-close 6\n"),
        "a give after close is WB_BAD_CALL: {text}"
    );
    assert!(
        text.contains("close-again 6\n"),
        "close after close is WB_BAD_CALL: {text}"
    );
}

/// The six Programs: the slice (every port kind), the kinds source (the run object alone, a held `Param`),
/// the two langplay legs (a union of text cases), lens-bench's scene and design (the examples).
#[test]
fn the_same_seeded_logs_agree_over_six_programs_and_list_every_disagreement() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let _ = exe;
    let base = seed_base();
    let mut bad: Vec<String> = Vec::new();

    // the slice at -O0 and -O1, and once under the bounds checks and the sanitizers
    let mut fix = Fixture::source("slice", ports::SLICE);
    let c = compiled(&mut fix, SLICE_INPUTS, &[&["-O0"], &["-O1"]]).expect("a compiler");
    let cs = compiled(
        &mut fix,
        SLICE_INPUTS,
        &[&[
            "-O1",
            "-DBOUNDS",
            "-fsanitize=address,undefined",
            "-fno-sanitize-recover=undefined",
        ]],
    )
    .expect("a compiler");
    for k in 0..6u64 {
        let script = boundary_log(base + k, 40);
        bad.extend(play_collect(&fix, &c, &script, (base + k) as u32 % 7, 3, 1 << 22));
    }
    bad.extend(play_collect(&fix, &cs, &boundary_log(base + 100, 30), 1, 3, 1 << 22));

    // the kinds source: the run object with no ports, a held `Param`, steps and text only
    let mut fix = Fixture::kinds();
    let c = compiled(&mut fix, &[], &[&["-O1"]]).expect("a compiler");
    for k in 0..2u64 {
        let script: Vec<Op> = std::iter::repeat_n(Op::Step, 5 + k as usize).collect();
        bad.extend(play_collect(&fix, &c, &script, k as u32, 3, 1 << 22));
    }

    // the two langplay legs
    for (leg, prefix) in [("langplay-sonnet", "give_input_"), ("langplay-haiku", "give_play_")] {
        let mut fix = Fixture::leg(leg);
        let names: Vec<String> = ports::inputs_of(prefix);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let c = compiled(&mut fix, &names, &[&["-O1"]]).expect("a compiler");
        for k in 0..3u64 {
            bad.extend(play_collect(
                &fix,
                &c,
                &ports::lang_log(base + k, prefix, 24),
                0,
                3,
                1 << 26,
            ));
        }
    }

    // lens-bench's scene: a value input with a default, an event input, a `last` input, an event output
    let mut fix = Fixture::example_program("lens-bench", "lens-bench.bench", Some("stage"));
    let c = compiled(&mut fix, &["set_lens", "give_pick", "give_ask"], &[&["-O1"]]).expect("a compiler");
    for k in 0..4u64 {
        let mut r = Rng((base + k).wrapping_mul(0x9e3779b97f4a7c15) | 1);
        let mut script = Vec::new();
        for _ in 0..30 {
            match r.below(10) {
                0..=2 => script.push(Op::give(
                    "give_pick",
                    "pick",
                    &["which"],
                    // past the range now and then, so a give the part refuses is in the log too
                    vec![Arg::I(match r.below(6) {
                        0 => -1,
                        1 => 11,
                        _ => r.below(12) as i64,
                    })],
                )),
                3 | 4 => script.push(Op::give(
                    "give_ask",
                    "ask",
                    &["which"],
                    vec![Arg::I(match r.below(8) {
                        0 => -2,
                        1 => 0,
                        2 => 11,
                        _ => r.below(12) as i64,
                    })],
                )),
                5 | 6 => script.push(Op::set(
                    "set_lens",
                    "lens",
                    &["focal", "aperture", "focus", "sensor"],
                    vec![
                        Arg::F(match r.below(4) {
                            0 => 0.7,
                            1 => 22.0,
                            _ => 18.0 + r.below(200) as f64,
                        }),
                        Arg::F(1.4 + r.unit()),
                        Arg::F(0.5 + r.unit() * 4.0),
                        Arg::F(36.0),
                    ],
                )),
                _ => script.push(Op::Step),
            }
        }
        script.push(Op::Step);
        bad.extend(play_collect(&fix, &c, &script, 0, 3, 1 << 22));
    }

    // lens-bench's design: eight `last` inputs
    let mut fix = Fixture::example_program("lens-bench", "lens-bench.bench", Some("design"));
    let b = build(&mut fix);
    let members = |ty: &str| -> Vec<String> {
        let t = &b.s.header.text;
        let i = t
            .find(&format!("typedef enum {ty} {{"))
            .unwrap_or_else(|| panic!("no enum {ty}"));
        let body = &t[i + format!("typedef enum {ty} {{").len()..];
        body[..body.find('}').expect("end")]
            .split(',')
            .map(|m| m.trim().strip_prefix(&format!("{ty}_")).expect("prefixed").to_string())
            .collect()
    };
    let (format, bands, priority, field) = (
        members("design_Format"),
        members("design_Bands"),
        members("design_Priority"),
        members("design_Field"),
    );
    let inputs = [
        "give_format",
        "give_waves",
        "give_priority",
        "give_focusAt",
        "give_focus",
        "give_bestFocus",
        "give_fanField",
        "give_mtfMax",
    ];
    let c = compiled(&mut fix, &inputs, &[&["-O1"]]).expect("a compiler");
    for k in 0..2u64 {
        let mut r = Rng((base + k).wrapping_mul(0x9e3779b97f4a7c15) | 1);
        let pick = |r: &mut Rng, m: &[String]| -> Arg {
            let i = r.below(m.len() as u64) as u32;
            Arg::E(i, Box::leak(m[i as usize].clone().into_boxed_str()))
        };
        let mut script = Vec::new();
        for _ in 0..10 {
            match r.below(10) {
                0 => script.push(Op::give(
                    "give_format",
                    "format",
                    &["value"],
                    vec![pick(&mut r, &format)],
                )),
                1 => script.push(Op::give("give_waves", "waves", &["value"], vec![pick(&mut r, &bands)])),
                2 => script.push(Op::give(
                    "give_priority",
                    "priority",
                    &["value"],
                    vec![pick(&mut r, &priority)],
                )),
                3 => script.push(Op::give(
                    "give_focusAt",
                    "focusAt",
                    &["to"],
                    vec![Arg::F(0.5 + r.unit() * 5.0)],
                )),
                4 => script.push(Op::give(
                    "give_focus",
                    "focus",
                    &["value"],
                    vec![Arg::F(0.5 + r.unit() * 5.0)],
                )),
                5 => script.push(Op::give(
                    "give_bestFocus",
                    "bestFocus",
                    &["best"],
                    vec![Arg::B(r.below(2) == 1)],
                )),
                6 => script.push(Op::give(
                    "give_fanField",
                    "fanField",
                    &["value"],
                    vec![pick(&mut r, &field)],
                )),
                7 => script.push(Op::give(
                    "give_mtfMax",
                    "mtfMax",
                    &["value"],
                    vec![Arg::F(10.0 + r.unit() * 90.0)],
                )),
                _ => script.push(Op::Step),
            }
        }
        script.push(Op::Step);
        bad.extend(play_collect(&fix, &c, &script, 0, 3, 1 << 26));
    }

    assert!(
        bad.is_empty(),
        "{} disagreements between the C run and the oracle:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// A buffer one byte under the header's estimate is refused with `*run` NULL; the estimate itself and a
/// much larger buffer open; and a buffer at any offset (the run object is aligned inside) runs to the
/// oracle's state and text.
#[test]
fn a_buffer_at_the_headers_edge_or_at_an_offset_opens_and_runs_as_the_oracle_does() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    // misaligned buffers: the same run as the oracle's, at three offsets
    let mut fix = Fixture::source("voice", VOICE);
    let c = compiled(&mut fix, &[], &[&["-O1"]]).expect("a compiler");
    let script: Vec<Op> = std::iter::repeat_n(Op::Step, 3).collect();
    let mut bad: Vec<String> = Vec::new();
    for off in [1usize, 7, 15] {
        bad.extend(play_collect(&fix, &c, &script, 0, off, 1 << 22));
    }
    // the size edges, in one driver
    let mut fix = Fixture::source("voice", VOICE);
    let b = build(&mut fix);
    let p = &b.prefix;
    let mem_min = b.s.header.memory_min as usize;
    let main = format!(
        r#"
#include "{p}.c"
#include <stdio.h>
#include <stdlib.h>
int main(int argc, char **argv) {{
  size_t min, big;
  unsigned char *buf;
  (void)argc;
  min = (size_t)atoll(argv[1]);
  big = (size_t)1 << 24;
  buf = malloc(big);
  {p}_run *run = NULL; wb_status s; wb_options o;
  memset(&o, 0, sizeof o);
  s = {p}_open(buf, min - 1, NULL, &o, &run);
  printf("under %d run %d\n", s, run != NULL);
  run = NULL;
  s = {p}_open(buf, min, NULL, &o, &run);
  printf("at %d\n", s);
  if (s == 0) {{ {p}_step(run); {p}_close(run); }}
  run = NULL;
  s = {p}_open(buf, big, NULL, &o, &run);
  printf("big %d\n", s);
  if (s == 0) {{ {p}_step(run); {p}_close(run); }}
  free(buf);
  return 0;
}}
"#
    );
    let bin = compile_driver(&b, &main, &exe, &["-O1", "-fsanitize=address,undefined"]);
    let out = Command::new(&bin).arg(mem_min.to_string()).output().expect("runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(
        text.contains("under 5 run 0\n"),
        "one under MEMORY_MIN is WB_TOO_SMALL (5) and *run is NULL: {text}"
    );
    assert!(text.contains("at 0\n"), "MEMORY_MIN itself opens: {text}");
    assert!(text.contains("big 0\n"), "a 16 MiB buffer opens: {text}");
    assert!(
        bad.is_empty(),
        "{} misaligned disagreements:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// A give that runs out of memory copying its text traps (the language's memory trap, at the step's
/// declaration) and discards the run: every later call answers WB_BAD_CALL and `close` is still safe.
#[test]
fn a_give_that_runs_out_of_memory_traps_and_discards_the_run() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = Fixture::source("oom", OOM);
    let b = build(&mut fix);
    let p = &b.prefix;
    let give = format!("{p}_give_ev");
    // enough room for the run object and the queue, but not for many text blocks
    let size = b.s.header.memory_min as usize + 4096;
    let main = format!(
        r#"
#define WB_TEST_HOOKS 1
#include "{p}.c"
#include <stdio.h>
#include <stdlib.h>
int main(int argc, char **argv) {{
  size_t size;
  unsigned char *buf;
  {p}_run *run = NULL; wb_options o; wb_status s;
  char big[501];
  (void)argc;
  size = (size_t)atoll(argv[1]);
  buf = malloc(size);
  memset(&o, 0, sizeof o);
  memset(big, 'x', 500); big[500] = 0;
  s = {p}_open(buf, size, NULL, &o, &run);
  printf("open %d\n", s);
  if (s != 0) {{ free(buf); return 0; }}
  int i;
  for (i = 0; i < 100; i++) {{
    s = {give}(run, big);
    if (s != 0) break;
  }}
  printf("give ended %d at %d\n", s, i);
  {{ wb_trap t = {p}_trap(run); printf("trap %d %s %s %u %u %s\n", (int)t.kind, t.name, t.file, t.line, t.column, t.function); }}
  printf("step-after-trap %d\n", {p}_step(run));
  printf("give-after-trap %d\n", {give}(run, big));
  printf("close %d\n", {p}_close(run));
  free(buf);
  return 0;
}}
"#
    );
    let bin = compile_driver(
        &b,
        &main,
        &exe,
        &[
            "-O1",
            "-DBOUNDS",
            "-fsanitize=address,undefined",
            "-fno-sanitize-recover=undefined",
        ],
    );
    let out = Command::new(&bin).arg(size.to_string()).output().expect("runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(text.starts_with("open 0\n"), "the buffer opens: {text}");
    // the gives run out of memory: one answers WB_TRAPPED (2) before the loop ends
    let ended: Vec<&str> = text.lines().filter(|l| l.starts_with("give ended")).collect();
    assert_eq!(ended.len(), 1, "{text}");
    let rest = ended[0].strip_prefix("give ended ").unwrap();
    let status: u32 = rest.split_whitespace().next().unwrap().parse().unwrap();
    assert_eq!(status, 2, "a give that runs out of memory traps (WB_TRAPPED): {text}");
    // the trap is the language's memory trap, at the step's declaration
    assert!(text.contains("trap 12 memory "), "kind 12 is the memory trap: {text}");
    let file = fix.ck.file(bench_check::FileId(0));
    let step_line = file
        .text
        .lines()
        .enumerate()
        .find(|(_, l)| l.contains("fn step"))
        .map(|(i, _)| i + 1)
        .expect("the step's declaration");
    let trap = text.lines().find(|l| l.starts_with("trap ")).expect("the trap line");
    let mut fields = trap.split(' ');
    fields.next();
    let kind: u32 = fields.next().unwrap().parse().unwrap();
    let name = fields.next().unwrap();
    let tfile = fields.next().unwrap();
    let tline: u32 = fields.next().unwrap().parse().unwrap();
    assert_eq!(
        (kind, name, tline),
        (12, "memory", step_line as u32),
        "the memory trap's kind and place: {trap}"
    );
    assert_eq!(tfile, file.path.as_str(), "the memory trap's file: {trap}");
    // the discarded run answers WB_BAD_CALL to everything, and close is safe
    assert!(text.contains("step-after-trap 6\n"), "{text}");
    assert!(text.contains("give-after-trap 6\n"), "{text}");
    assert!(text.contains("close 0\n"), "{text}");
}

/// Two runs of one Program in a single process: interleaved steps, one closed early, the other continuing.
/// Each run's text must match the oracle's for its own history, so neither run's existence, steps or close
/// can touch the other - there is no global or static mutable state in the generated C.
#[test]
fn two_runs_in_one_process_do_not_interfere_and_each_matches_the_oracle() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = Fixture::kinds();
    let b = build(&mut fix);
    let p = &b.prefix;
    let main = format!(
        r#"
#define WB_TEST_HOOKS 1
#include "{p}.c"
#include <stdio.h>
#include <stdlib.h>
static void hex(const uint8_t *b, size_t n) {{ size_t i; for (i = 0; i < n; i++) printf("%02x", b[i]); }}
static void text_of({p}_run *run, const char *tag) {{
  wb_text t; wb_status s = {p}_text(run, &t);
  printf("%s T ", tag);
  if (s == WB_OK) hex((const uint8_t *)t.utf8, t.len);
  printf(" L %u\n", {p}_test_live(run));
}}
int main(int argc, char **argv) {{
  size_t size = argc > 1 ? (size_t)atol(argv[1]) : (size_t)1 << 22;
  unsigned char *bufA = malloc(size), *bufB = malloc(size);
  wb_options o; {p}_run *A = NULL, *B = NULL; wb_status s;
  int i;
  (void)argc;
  memset(&o, 0, sizeof o); o.seed = 7;
  s = {p}_open(bufA, size, NULL, &o, &A); printf("openA %d\n", s);
  s = {p}_open(bufB, size, NULL, &o, &B); printf("openB %d\n", s);
  if (s != 0 || A == NULL || B == NULL) return 1;
  for (i = 0; i < 3; i++) {{
    s = {p}_step(A); if (s != WB_OK) {{ printf("A step %d\n", s); break; }}
    s = {p}_step(B); if (s != WB_OK) {{ printf("B step %d\n", s); break; }}
  }}
  text_of(A, "A3");
  text_of(B, "B3");
  printf("closeA %d\n", {p}_close(A));
  for (i = 0; i < 4; i++) {{ s = {p}_step(B); if (s != WB_OK) {{ printf("B step %d\n", s); break; }} }}
  text_of(B, "B7");
  printf("closeB %d\n", {p}_close(B));
  free(bufA); free(bufB);
  return 0;
}}
"#
    );
    let bin = compile_driver(
        &b,
        &main,
        &exe,
        &[
            "-O1",
            "-DBOUNDS",
            "-fsanitize=address,undefined",
            "-fno-sanitize-recover=undefined",
        ],
    );
    let out = Command::new(&bin).output().expect("runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(
        text.contains("openA 0\n") && text.contains("openB 0\n"),
        "both runs open: {text}"
    );
    assert!(
        text.contains("closeA 0\n") && text.contains("closeB 0\n"),
        "both runs close: {text}"
    );
    // the oracle, one run per history
    let mut oracle_a = ports::Oracle::new(&fix, 7);
    for _ in 0..3 {
        oracle_a.step();
    }
    let seen_a = oracle_a.seen(None);
    let mut oracle_b = ports::Oracle::new(&fix, 7);
    for _ in 0..3 {
        oracle_b.step();
    }
    let seen_b3 = oracle_b.seen(None);
    for _ in 0..4 {
        oracle_b.step();
    }
    let seen_b7 = oracle_b.seen(None);
    // each C report carries the oracle's text for its own history
    let c_text = |tag: &str| -> String {
        text.lines()
            .find_map(|l| l.strip_prefix(tag).and_then(|r| r.split(" T ").nth(1)))
            .and_then(|r| r.split(" L ").next())
            .unwrap_or("?")
            .to_string()
    };
    let mut bad: Vec<String> = Vec::new();
    for (tag, seen) in [("A3", &seen_a), ("B3", &seen_b3), ("B7", &seen_b7)] {
        let want = seen.text.as_deref().map(hex_of).unwrap_or_default();
        let got = c_text(tag);
        if got != want {
            bad.push(format!(
                "{tag}: C text {got} != oracle {}",
                seen.text.as_deref().unwrap_or("<none>")
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "the two runs disagree with the oracle:\n{}\n{text}",
        bad.join("\n")
    );
}
/// wb.h answers WB_BAD_CALL to a null pointer from every function that can fail, and the two readers that
/// answer no status ("_state", "_trap") return a zeroed value instead of reading through the null. The
/// probe calls each with NULL, opens with a NULL buffer and with a NULL out, and reads a live run's text
/// into a NULL out, under the sanitizers: nothing may be read or written, and a refused open leaves *run
/// NULL so the caller's next move is defined.
#[test]
fn a_null_pointer_answers_bad_call_or_a_zeroed_value() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = ports::slice();
    let b = build(&mut fix);
    let p = &b.prefix;
    let main = format!(
        r#"
#define WB_TEST_HOOKS 1
#include "{p}.c"
#include <stdio.h>
#include <stdlib.h>
int main(void) {{
  unsigned char *buf;
  {p}_run *run = NULL;
  wb_text t;
  int bad;
  setvbuf(stdout, NULL, _IONBF, 0);
  bad = (int){p}_step(NULL); printf("step %d\n", bad);
  bad = (int){p}_text(NULL, &t); printf("text %d\n", bad);
  bad = (int){p}_close(NULL); printf("close %d\n", bad);
  bad = (int){p}_give_tap(NULL, 1.0, {p}_Kind_a, 0, "x"); printf("give_tap %d\n", bad);
  bad = (int){p}_give_look(NULL, 1.0, {p}_Kind_a, 0, "x"); printf("give_look %d\n", bad);
  bad = (int){p}_give_cmd_go(NULL, 1.0, "lab"); printf("give_go %d\n", bad);
  bad = (int){p}_give_cmd_stop(NULL); printf("give_stop %d\n", bad);
  bad = (int){p}_give_cmd_bump(NULL, 1); printf("give_bump %d\n", bad);
  bad = (int){p}_set_lens(NULL, 1.0); printf("set_lens %d\n", bad);
  buf = malloc((size_t)1 << 20);
  bad = (int){p}_open(NULL, (size_t)1 << 20, NULL, NULL, &run);
  printf("open_buf %d run_null %d\n", bad, run == NULL);
  bad = (int){p}_open(buf, (size_t)1 << 20, NULL, NULL, NULL); printf("open_out %d\n", bad);
  {{
    {p}_State z = {p}_state(NULL);
    printf("state_null %d\n", (int)z.sum);
    wb_trap tr = {p}_trap(NULL);
    printf("trap_null %d %s\n", (int)tr.kind, tr.name);
  }}
  bad = (int){p}_open(buf, (size_t)1 << 20, NULL, NULL, &run);
  printf("live_open %d\n", bad);
  bad = (int){p}_text(run, NULL); printf("live_text_null_out %d\n", bad);
  printf("live_close %d\n", (int){p}_close(run));
  free(buf);
  return 0;
}}
"#,
        p = p
    );
    let bin = compile_driver(
        &b,
        &main,
        &exe,
        &[
            "-O1",
            "-DBOUNDS",
            "-fsanitize=address,undefined",
            "-fno-sanitize-recover=undefined",
        ],
    );
    let out = Command::new(&bin).output().expect("runs");
    assert!(
        out.status.success(),
        "the driver ran: {}\n{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let text = String::from_utf8(out.stdout).expect("utf-8");
    // every function that can fail answers WB_BAD_CALL (6) to a null pointer
    for name in [
        "step",
        "text",
        "close",
        "give_tap",
        "give_look",
        "give_go",
        "give_stop",
        "give_bump",
        "set_lens",
        "open_out",
        "live_text_null_out",
    ] {
        assert!(
            text.contains(&format!("{name} 6\n")),
            "{name} answers WB_BAD_CALL to a null pointer: {text}"
        );
    }
    // a refused open leaves *run NULL, so the caller's next move is defined
    assert!(
        text.contains("open_buf 6 run_null 1\n"),
        "open with a NULL buffer refuses and leaves *run NULL: {text}"
    );
    // the two readers that answer no status return a zeroed value instead of reading through the null
    assert!(text.contains("state_null 0\n"), "state(NULL) is zeroed: {text}");
    assert!(text.contains("trap_null 0 \n"), "trap(NULL) is zeroed: {text}");
    // and the same buffer still opens and closes once the pointers are real
    assert!(text.contains("live_open 0\n"), "the buffer still opens: {text}");
    assert!(text.contains("live_close 0\n"), "and closes: {text}");
}
