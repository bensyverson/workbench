//! The composed schedule (`src/compose.rs`, `c/compose_part.c`): a workbench exported as C, run beside
//! `wb-run`'s `WorkbenchRun` over the same script. A script is a list of gives, sets, slider moves and steps;
//! the C run takes it as text on stdin (a give has no stamp in C: the instant that takes it stamps it, the
//! one after the last, or 0 before the first), the oracle as `Input`s stamped the same way, and after every
//! step both give the same instant, the same parts stepped and the same state hash of each part
//! (`wb play --hash-every step`'s), and the same parts stopped by a trap.

use crate::cc::{compile, compilers, scratch};
use crate::fixtures::Fixture;
use crate::oracle_memo::split;
use bench_c::Budgets;
use bench_check::{MemorySources, check};
use bench_eval::{Budget, Program as EvalProgram};
use bench_export::compose::{Composition, compose};
use bench_export::header::WB_H;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use wb_run::composed::Composed;
use wb_run::{Input, RunOptions, Seconds, WorkbenchRun};

// ---- the workbenches ----

/// A part made for what crosses a wire: numbers, an enum and a flag (no game, no text). `rate` 0 is a demand
/// clock, else a tick of that many seconds. A poke sends one `Hit` and `burst` counts; what arrives is kept in
/// the state, and every step's level reads its slider and the Time it was given. A poke of 7 traps.
pub const PIPE: &str = r#"bench 1

use units { mm, m }

export enum Mode { slow, fast }
export record Poke { n: int }
export record Hit { n: int, w: f64 @ mm, on: bool }
export record Beat { k: int, w: f64 @ m, on: bool, mode: Mode }
export record Count { n: int }

export builder Pipe {
  burst: int = 0,
  rate: f64 = 0.0,
  gain: Param<f64>,
}

record State {
  out count: Count,
  out level: f64,
  steps: int = 0,
  got: [int max 64] = [],
  sum: f64 = 0.0,
  beats: int = 0,
  fast: int = 0,
  heard: f64 = 0.0,
  broke: int = 0,
}

pub language Pipe {
  fn clock(p: Pipe) -> Clock {
    if p.rate > 0.0 {
      return .tick(seconds: p.rate)
    }
    return .demand
  }

  fn init(p: Pipe) -> State {
    return State(count: Count(n: 0), level: 0.0)
  }

  fn step(st: inout State, p: Pipe, t: Time, poke: [Poke max 4], hits: [Hit max 2], beats: [Beat max 3], warm: f64 = 0.0, sent: inout [Hit max 8], made: inout [Count max 4]) {
    st.steps += 1
    for k in poke {
      if k.n == 7 {
        let zero = st.steps - st.steps
        st.broke = 5 / zero
      }
      sent.push(Hit(n: k.n, w: f64(k.n) * 2.5, on: k.n % 2 == 0))
    }
    for i in 0 ..< p.burst {
      made.push(Count(n: st.steps * 10 + i))
    }
    for h in hits {
      st.got.push(h.n)
      st.sum += h.w
    }
    for b in beats {
      st.beats += 1
      st.sum += b.w
      st.got.push(b.k)
      if b.mode == Mode.fast {
        st.fast += 1
      }
    }
    st.heard = warm
    st.count = Count(n: st.steps)
    st.level = f64(st.steps) * p.gain.value + t.now
  }

  fn text(st: State, p: Pipe) -> String {
    return "steps {st.steps}"
  }
}
"#;

/// Four parts of one Program: every wire feature once. `a` pokes into `b` renamed (`n` to `k`), given a
/// constant (`mode`) and converted (mm to m), under `.keepLast` (8 sent, 3 taken); `b` into `c` delayed under
/// `.keepFirst` (8 sent, 2 taken); `a`'s level is `d`'s `warm` (a value wire) and `d`'s level moves `drive`,
/// the slider `c` reads (a param wire).
pub const PIPELINE: &str = r#"bench 1
use workbench { Workbench }
use pipe { Pipe, Mode }
let gain = param(1.0, in: 0.0...100.0)
let drive = param(1.0, in: 0.0...100.0)
let a = Pipe().burst(2).gain(gain)
let b = Pipe().gain(gain)
let c = Pipe().gain(drive)
let d = Pipe().gain(gain)
pub let line = Workbench()
  .part(a)
  .part(b)
  .part(c)
  .part(d)
  .wire(from: a.out.sent, to: b.in.beats, overflow: .keepLast)
  .rename(a.out.sent.n, b.in.beats.k)
  .set(b.in.beats.mode, Mode.fast)
  .wire(from: b.out.sent, to: c.in.hits, delay: true, overflow: .keepFirst)
  .wire(from: a.out.level, to: d.in.warm)
  .wire(from: d.out.level, to: drive)
  .show(.row(items: [(1, a), (1, b), (1, c), (1, d)]))
"#;

/// The same part on a tick: refused by its name.
pub const TICKED: &str = r#"bench 1
use workbench { Workbench }
use pipe { Pipe }
let gain = param(1.0, in: 0.0...100.0)
let slow = Pipe().gain(gain)
let beat = Pipe().rate(0.5).gain(gain)
pub let ticked = Workbench()
  .part(slow)
  .part(beat)
  .show(.row(items: [(1, slow), (1, beat)]))
"#;

/// Odd shapes of a schedule (leaf nwXHM3): a workbench with no wires at all did not build warning-free
/// until that leaf - the generated unit kept the delivery machinery nothing calls, and -Wall -Wextra
/// warned of it.
/// Each shape below is two or three parts of the pipe Program (numbers, an enum and a flag, not a game):
/// one part and no wires, two parts and no wires, three parts and no wires, two wires both delayed, two
/// wires neither delayed.
pub const SOLO: &str = r#"bench 1
use workbench { Workbench }
use pipe { Pipe }
let gain = param(1.0, in: 0.0...100.0)
let a = Pipe().gain(gain)
pub let solo = Workbench()
  .part(a)
  .show(.row(items: [(1, a)]))
"#;

pub const PAIR: &str = r#"bench 1
use workbench { Workbench }
use pipe { Pipe }
let gain = param(1.0, in: 0.0...100.0)
let a = Pipe().gain(gain)
let b = Pipe().gain(gain)
pub let pair = Workbench()
  .part(a)
  .part(b)
  .show(.row(items: [(1, a), (1, b)]))
"#;

pub const TRIO: &str = r#"bench 1
use workbench { Workbench }
use pipe { Pipe }
let gain = param(1.0, in: 0.0...100.0)
let a = Pipe().gain(gain)
let b = Pipe().gain(gain)
let c = Pipe().gain(gain)
pub let trio = Workbench()
  .part(a)
  .part(b)
  .part(c)
  .show(.row(items: [(1, a), (1, b), (1, c)]))
"#;

/// An event wire and a value wire, both delayed: each delivers a millisecond after its instant.
pub const ALL_DELAYED: &str = r#"bench 1
use workbench { Workbench }
use pipe { Pipe }
let gain = param(1.0, in: 0.0...100.0)
let a = Pipe().gain(gain)
let b = Pipe().gain(gain)
pub let delayed = Workbench()
  .part(a)
  .part(b)
  .wire(from: a.out.sent, to: b.in.hits, delay: true, overflow: .keepLast)
  .wire(from: a.out.level, to: b.in.warm, delay: true)
  .show(.row(items: [(1, a), (1, b)]))
"#;

/// The same two wires, neither delayed: each delivers in its own instant.
pub const NO_DELAY: &str = r#"bench 1
use workbench { Workbench }
use pipe { Pipe }
let gain = param(1.0, in: 0.0...100.0)
let a = Pipe().gain(gain)
let b = Pipe().gain(gain)
pub let plain = Workbench()
  .part(a)
  .part(b)
  .wire(from: a.out.sent, to: b.in.hits, overflow: .keepFirst)
  .wire(from: a.out.level, to: b.in.warm)
  .show(.row(items: [(1, a), (1, b)]))
"#;

/// A workbench written in the test, its packages beside it.
pub fn workbench(entry: &str, packages: &[(&str, &str)]) -> Fixture {
    let mut m = MemorySources::new();
    for (name, text) in packages {
        m = m.with_package(name, text);
    }
    let ck = check("main.bench", entry, &m);
    assert!(
        ck.ok(),
        "the fixture does not check: {:?}",
        ck.diagnostics
            .iter()
            .map(|d| format!("{} {}", d.diagnostic.code, d.diagnostic.message))
            .collect::<Vec<_>>()
    );
    let ck: &'static bench_check::Checked = Box::leak(Box::new(ck));
    let Ok(built) = EvalProgram::build(ck, Budget::default()) else {
        panic!("the fixture does not build")
    };
    Fixture {
        name: "workbench".into(),
        ck,
        eval: built.program,
        program: String::new(),
    }
}

pub fn composed(fix: &mut Fixture, name: &str) -> Composed {
    let c = wb_workbench::compose(fix.ck, &mut fix.eval, name);
    let errors: Vec<String> = c
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.severity == wb_base::Severity::Error)
        .map(|d| format!("{} {}", d.diagnostic.code, d.diagnostic.message))
        .collect();
    c.record
        .unwrap_or_else(|| panic!("the fixture does not compose: {errors:?}"))
}

fn pipeline() -> (Fixture, Composed) {
    let mut fix = workbench(PIPELINE, &[("pipe", PIPE)]);
    let c = composed(&mut fix, "line");
    (fix, c)
}

fn camera() -> (Fixture, Composed) {
    let mut fix = Fixture::fixture_program("workbench-page/camera", "camera.bench", None);
    let c = composed(&mut fix, "camera");
    (fix, c)
}

fn lens_bench() -> (Fixture, Composed) {
    let mut fix = Fixture::example("lens-bench", "lens-bench.bench");
    let c = composed(&mut fix, "lensBench");
    (fix, c)
}

// ---- the C side ----

/// What the composition built, with its files in a scratch folder.
pub struct Built {
    pub comp: Composition,
    pub bin: PathBuf,
}

fn state_desc(fix: &Fixture, part: &str) -> String {
    let lang = wb_run::language_of(fix.ck, &fix.eval, part).expect("language");
    let hooks: Vec<&'static str> = ["clock", "init", "step", "text"]
        .into_iter()
        .filter(|h| lang.info.hooks.iter().any(|x| x.name == *h))
        .collect();
    let ir = bench_ir::lower_program_with(fix.ck, part, &hooks, &fix.eval).expect("lowers");
    let ir = std::rc::Rc::new(ir);
    let mut sess = bench_lir::LirSession::open(ir.clone(), &hooks).expect("opens");
    let done = sess.call("init", vec![], bench_rt::Budget::default(), Some(fix.ck));
    assert!(done.result.is_ok(), "{part}: init");
    let (_, ty, _) = sess.memory();
    bench_export::desc::describe(fix.ck, lang.state_ty.expect("state"), &ir.types, ty)
        .expect("descriptor")
        .to_c("st")
}

fn driver(comp: &Composition) -> String {
    let w = &comp.prefix;
    let mut cases = String::new();
    for (k, p) in comp.protos.iter().enumerate() {
        let mut args = String::new();
        for a in &p.params[1..] {
            let conv = match a.ty.as_str() {
                "double" | "float" => format!("({})strtod(tok(), NULL)", a.ty),
                "bool" => "(bool)atoi(tok())".to_string(),
                t if t.starts_with("int") || t.starts_with("uint") => format!("({t})strtoll(tok(), NULL, 10)"),
                // a point is its numbers in one argument: a `vec2` reads two of them, a `vec3` three
                t if t.ends_with("vec2") => {
                    format!("(({t}){{strtod(tok(), NULL), strtod(tok(), NULL)}})")
                }
                t if t.ends_with("vec3") => {
                    format!("(({t}){{strtod(tok(), NULL), strtod(tok(), NULL), strtod(tok(), NULL)}})")
                }
                t => format!("({t})atoi(tok())"),
            };
            args.push_str(&format!(", {conv}"));
        }
        cases.push_str(&format!("      case {k}: s = {}(run{args}); break;\n", p.name));
    }
    let mut externs = String::new();
    let mut report = String::new();
    for p in &comp.parts {
        let n = &p.name;
        externs.push_str(&format!("int {n}_test_hash({n}_run *run, uint8_t out[32]);\n"));
        report.push_str(&format!(
            "  {{ uint8_t h[32]; int r = 1; if (!{w}_stopped_{n}(run)) r = {n}_test_hash({w}_part_{n}(run), h);\n    printf(\"Q {n} %d %d \", {w}_stepped_{n}(run), {w}_stopped_{n}(run)); if (r) printf(\"-\"); else hex(h, 32); printf(\"\\n\"); }}\n"
        ));
    }
    format!(
        r#"
#define WB_TEST_HOOKS 1
#include "{w}.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
{externs}
size_t {w}_test_run_bytes(void);
static void hex(const uint8_t *b, size_t n) {{ size_t i; for (i = 0; i < n; i++) printf("%02x", b[i]); }}
static char *cursor;
static const char *tok(void) {{ char *t = strtok(cursor, " \n"); cursor = NULL; return t ? t : "0"; }}
static void report({w}_run *run) {{
  printf("T %llu\n", (unsigned long long){w}_instant_ms(run));
{report}}}
int main(int argc, char **argv) {{
  unsigned seed = argc > 1 ? (unsigned)atoi(argv[1]) : 0u;
  size_t size = argc > 2 ? (size_t)atol(argv[2]) : (size_t)1 << 24;
  unsigned char *buf = malloc(size + 3);
  wb_options o; {w}_run *run = NULL; wb_status s; char line[8192];
  memset(&o, 0, sizeof o); o.seed = seed;
  s = {w}_open(buf + 3, size, NULL, &o, &run);
  printf("open %d\n", s);
  if (s != WB_OK) {{ free(buf); return 0; }}
  printf("bytes %zu\n", {w}_test_run_bytes());
  report(run);
  while (fgets(line, sizeof line, stdin)) {{
    cursor = line;
    switch (line[0]) {{
    case 'G': {{
      int k; strtok(cursor, " \n"); cursor = NULL; k = atoi(tok());
      switch (k) {{
{cases}      default: s = WB_BAD_CALL; break;
      }}
      printf("give %d\n", s);
      break;
    }}
    case 'S': s = {w}_step(run); printf("step %d\n", s); report(run); break;
    default: break;
    }}
  }}
  printf("close %d\n", {w}_close(run));
  free(buf);
  return 0;
}}
"#
    )
}

/// Exports `composed`, writes and compiles every file with `flags`. `None` without a C compiler.
pub fn build(fix: &mut Fixture, composed: &Composed, tag: &str, flags: &[&str]) -> Option<Built> {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return None;
    };
    let comp = compose(fix.ck, &mut fix.eval, composed, Budgets::Keep).unwrap_or_else(|e| panic!("{tag}: {e}"));
    let dir = scratch(&format!("compose-{tag}"));
    let put = |name: &str, text: &str| -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, text).expect("write");
        p
    };
    put("wb.h", WB_H);
    put(&format!("{}.h", comp.prefix), &comp.header);
    let mut srcs: Vec<PathBuf> = vec![put(&format!("{}.c", comp.prefix), &comp.c)];
    put("bench_math.h", bench_c::MATH_H);
    if !comp.math.is_empty() {
        srcs.push(put("bench_math.c", bench_c::MATH_C));
    }
    for p in &comp.parts {
        put(&format!("{}.h", p.name), &p.header);
        put(&format!("{}.c", p.name), &p.c);
        let wrap = format!(
            "#define WB_TEST_HOOKS 1\n#include \"{n}.c\"\n#include \"hash.h\"\n{desc}\nint {n}_test_hash({n}_run *run, uint8_t out[32]) {{\n  bh_frame frames[256];\n  return bh_state_hash(&st_desc, run->bs.x.mem, run->bs.x.mem_len, bs_{n}_prog.state_home, frames, 256, out);\n}}\n",
            n = p.name,
            desc = state_desc(fix, &p.name)
        );
        srcs.push(put(&format!("{}_t.c", p.name), &wrap));
    }
    srcs.push(put("main.c", &driver(&comp)));
    srcs.push(crate::cc::hash_c());
    let bin = dir.join("run");
    let dir_s = dir.to_str().expect("utf-8").to_string();
    let mut f: Vec<&str> = vec!["-I", &dir_s, "-DWB_TEST_HOOKS"];
    f.extend(flags);
    f.push("-lm");
    let refs: Vec<&Path> = srcs.iter().map(PathBuf::as_path).collect();
    compile(&exe, &refs, &bin, &f).unwrap_or_else(|e| panic!("{tag}: does not compile:\n{e}"));
    Some(Built { comp, bin })
}

// ---- scripts ----

#[derive(Clone, Debug)]
pub enum Arg {
    F(f64),
    I(i64),
    B(bool),
    /// An enum member by index, and its name.
    E(u32, &'static str),
}

impl Arg {
    fn token(&self) -> String {
        match self {
            Arg::F(x) => format!("{x:?}"),
            Arg::I(i) => i.to_string(),
            Arg::B(b) => u8::from(*b).to_string(),
            Arg::E(i, _) => i.to_string(),
        }
    }
    fn json(&self) -> String {
        match self {
            Arg::F(x) => format!("{x:?}"),
            Arg::I(i) => i.to_string(),
            Arg::B(b) => b.to_string(),
            Arg::E(_, n) => format!("{n:?}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Event,
    Value,
    Slider,
    Adjust,
}

#[derive(Clone, Debug)]
pub enum Op {
    /// A give, set or slider move: the C function, the oracle's input name, the record's field names.
    Call {
        func: String,
        input: String,
        kind: Kind,
        fields: Vec<&'static str>,
        args: Vec<Arg>,
    },
    Step,
}

pub fn call(func: &str, input: &str, kind: Kind, fields: &[&'static str], args: Vec<Arg>) -> Op {
    Op::Call {
        func: func.into(),
        input: input.into(),
        kind,
        fields: fields.to_vec(),
        args,
    }
}

fn json_of(fields: &[&str], args: &[Arg]) -> wb_base::Value {
    let text = if fields.is_empty() {
        args[0].json()
    } else {
        let parts: Vec<String> = fields
            .iter()
            .zip(args)
            .map(|(f, a)| format!("{f:?}: {}", a.json()))
            .collect();
        format!("{{{}}}", parts.join(", "))
    };
    wb_base::json::parse(&text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// What the C driver printed for one step.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Instant {
    pub status: i32,
    pub ms: u64,
    /// Each part: stepped, stopped, hash.
    pub parts: Vec<(String, bool, bool, String)>,
}

pub struct Played {
    pub gives: Vec<i32>,
    pub steps: Vec<Instant>,
    pub open: i32,
    pub run_bytes: usize,
}

pub fn run_c(b: &Built, script: &[Op], seed: u32, size: usize) -> Played {
    let mut text = String::new();
    for op in script {
        match op {
            Op::Call { func, args, .. } => {
                let k = b
                    .comp
                    .protos
                    .iter()
                    .position(|p| p.name == *func)
                    .unwrap_or_else(|| panic!("no function {func}"));
                text.push_str(&format!("G {k}"));
                for a in args {
                    text.push(' ');
                    text.push_str(&a.token());
                }
                text.push('\n');
            }
            Op::Step => text.push_str("S\n"),
        }
    }
    let mut child = Command::new(&b.bin)
        .args([seed.to_string(), size.to_string()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawns");
    // The script can outgrow the pipe buffer: the child fills its stdout while the parent is
    // still writing stdin, and neither side drains, so both sleep. Feed stdin from a thread.
    let mut stdin = child.stdin.take().expect("stdin");
    let writer = std::thread::spawn(move || stdin.write_all(text.as_bytes()));
    let out = child.wait_with_output().expect("runs");
    writer.join().expect("the stdin writer").expect("writes");
    assert!(
        out.status.success(),
        "the driver ended {:?}: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let out = String::from_utf8(out.stdout).expect("utf-8");
    let mut played = Played {
        gives: Vec::new(),
        steps: Vec::new(),
        open: -1,
        run_bytes: 0,
    };
    let mut cur: Option<Instant> = None;
    for line in out.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        match f[0] {
            "open" => played.open = f[1].parse().expect("status"),
            "bytes" => played.run_bytes = f[1].parse().expect("n"),
            "give" => played.gives.push(f[1].parse().expect("status")),
            "step" => {
                if let Some(i) = cur.take() {
                    played.steps.push(i);
                }
                cur = Some(Instant {
                    status: f[1].parse().expect("status"),
                    ..Instant::default()
                });
            }
            "T" => {
                if let Some(i) = cur.as_mut() {
                    i.ms = f[1].parse().expect("ms");
                }
            }
            "Q" => {
                if let Some(i) = cur.as_mut() {
                    i.parts
                        .push((f[1].to_string(), f[2] == "1", f[3] == "1", f[4].to_string()));
                }
            }
            _ => {}
        }
    }
    if let Some(i) = cur.take() {
        played.steps.push(i);
    }
    played
}

/// What the oracle saw of a script.
pub struct Report {
    pub stopped: Vec<String>,
    pub overflowed: Vec<u64>,
    /// Each instant and the parts that stepped in it.
    pub instants: Vec<(u64, Vec<String>)>,
    pub states: Vec<(String, wb_base::Value)>,
    /// The codes of what the run noted and went on from (a delivery its consumer refused).
    pub notes: Vec<String>,
}

/// Plays the script through the oracle and the C run; every give's verdict, every step's instant, the parts
/// that stepped, each one's hash and the parts stopped must agree.
pub fn parity(
    ck: &'static bench_check::Checked,
    composed: &Composed,
    b: &Built,
    script: &[Op],
    seed: u32,
    size: usize,
) -> Report {
    let played = run_c(b, script, seed, size);
    assert_eq!(played.open, 0, "the C run opens");
    let opts = RunOptions {
        seed,
        ..Default::default()
    };
    let mut run = WorkbenchRun::start(ck, composed, opts).unwrap_or_else(|e| panic!("{e:?}"));
    let mut last: Option<u64> = None;
    let (mut gi, mut si) = (0usize, 0usize);
    let mut instants = Vec::new();
    for (n, op) in script.iter().enumerate() {
        let stamp = Seconds::new(last.map_or(0, |l| l as i64 + 1), 1000).expect("stamp");
        match op {
            Op::Call {
                input,
                kind,
                fields,
                args,
                ..
            } => {
                let v = json_of(fields, args);
                let i = match kind {
                    Kind::Event => Input::event(stamp, input, v),
                    Kind::Value => Input::value(stamp, input, v),
                    Kind::Slider => Input::param(stamp, input, v),
                    Kind::Adjust => Input::target(stamp, input, v),
                };
                let ok = run.input(i).is_ok();
                // a part a trap stopped takes no give in C (the run is over); the log still takes it
                let part = input.split('.').next().unwrap_or_default();
                if played.gives[gi] == 6 && run.stopped().iter().any(|(n, _)| n == part) {
                    gi += 1;
                    continue;
                }
                assert_eq!(
                    played.gives[gi] == 0,
                    ok,
                    "op {n} {op:?}: C answered {} and the oracle {ok}",
                    played.gives[gi]
                );
                gi += 1;
            }
            Op::Step => {
                let c = &played.steps[si];
                si += 1;
                match run.step() {
                    None => assert_eq!(
                        c.status, 1,
                        "op {n}: the oracle has no instant, C answered {}",
                        c.status
                    ),
                    Some(t) => {
                        assert_eq!(
                            c.status,
                            0,
                            "op {n}: the oracle ran {}, C answered {}",
                            t.text(),
                            c.status
                        );
                        let ms = (t.as_f64() * 1000.0).round() as u64;
                        assert_eq!(
                            Seconds::new(ms as i64, 1000),
                            Some(t),
                            "op {n}: the instant is whole ms"
                        );
                        assert_eq!(c.ms, ms, "op {n}: the instant");
                        last = Some(ms);
                        // an instant at which no part stepped has no entry
                        let none: Vec<(String, Option<[u8; 32]>)> = Vec::new();
                        let want = run.hashes().last().filter(|h| h.t == t).map_or(&none, |h| &h.parts);
                        instants.push((ms, want.iter().map(|(p, _)| p.clone()).collect()));
                        for (name, stepped_c, _, hash) in &c.parts {
                            let oracle = want.iter().find(|(p, _)| p == name);
                            assert_eq!(
                                *stepped_c,
                                oracle.is_some(),
                                "op {n} at {ms} ms: part `{name}` stepped in C: {stepped_c}, in the oracle: {}",
                                oracle.is_some()
                            );
                            if let Some((_, h)) = oracle {
                                assert_eq!(
                                    *hash,
                                    h.map(|h| wb_run::hex(&h)).expect("a hash at every step"),
                                    "op {n} at {ms} ms: the hash of `{name}`"
                                );
                            }
                        }
                        // [wb.order]: within an instant the parts step in wire order, a producer
                        // before its consumer; C's order of the parts that stepped must be the
                        // oracle's, not merely the same set.
                        let c_order: Vec<&str> = c.parts.iter().filter(|p| p.1).map(|p| p.0.as_str()).collect();
                        let o_order: Vec<&str> = want.iter().map(|(p, _)| p.as_str()).collect();
                        assert_eq!(c_order, o_order, "op {n} at {ms} ms: the order the parts stepped");
                        let mut so: Vec<String> = run.stopped().into_iter().map(|(n, _)| n).collect();
                        so.sort();
                        let mut sc: Vec<String> = c.parts.iter().filter(|p| p.2).map(|p| p.0.clone()).collect();
                        sc.sort();
                        assert_eq!(sc, so, "op {n} at {ms} ms: the parts stopped");
                    }
                }
            }
        }
    }
    let header_min = b
        .comp
        .header
        .split("_MEMORY_MIN ")
        .nth(1)
        .and_then(|t| t.split('u').next())
        .and_then(|t| t.parse::<u64>().ok())
        .expect("the header's minimum");
    assert!(
        played.run_bytes as u64 + b.comp.parts.iter().map(|p| p.memory_min).sum::<u64>() <= header_min,
        "the header's minimum covers the run object ({} bytes)",
        played.run_bytes
    );
    let nw = composed.wires.len();
    Report {
        stopped: run.stopped().into_iter().map(|(n, _)| n).collect(),
        overflowed: (0..nw).map(|w| run.overflowed(w)).collect(),
        instants,
        states: run
            .part_names()
            .iter()
            .map(|n| (n.clone(), run.state_json(n).expect("a state")))
            .collect(),
        notes: run.notes().iter().map(|n| n.code.to_string()).collect(),
    }
}

// ---- seeded logs ----

/// A xorshift stream, so a log is its seed (`WB_SEED=<n>` replays one).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

pub fn seed_base() -> u64 {
    std::env::var("WB_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0x5eed)
}

fn poke(part: &str, n: i64) -> Op {
    call(
        &format!("line_give_{part}_poke"),
        &format!("{part}.poke"),
        Kind::Event,
        &["n"],
        vec![Arg::I(n)],
    )
}

/// A log of the pipeline's calls from one seed: pokes (a burst past the `max` of 4 now and then), sliders, sets
/// and gives, and steps. `traps` lets a poke of 7 through, which stops its part.
fn pipeline_log(seed: u64, len: usize, traps: bool) -> Vec<Op> {
    let mut r = Rng::new(seed);
    let parts = ["a", "b", "c", "d"];
    let mut script = vec![Op::Step];
    for _ in 0..len {
        let part = parts[r.below(4) as usize];
        let mut n = r.below(10) as i64;
        if n == 7 && !(traps && r.below(3) == 0) {
            n = 8;
        }
        match r.below(14) {
            0..=3 => script.push(poke(part, n)),
            4 => {
                for _ in 0..(3 + r.below(5)) {
                    script.push(poke(part, [1, 2, 3, 4, 5, 6, 8, 9][r.below(8) as usize]));
                }
            }
            5 => script.push(call(
                "line_adjust_gain",
                "gain",
                Kind::Slider,
                &[],
                vec![Arg::F(r.unit() * 100.0)],
            )),
            6 => {
                let p = ["a", "b", "c"][r.below(3) as usize];
                script.push(call(
                    &format!("line_set_{p}_warm"),
                    &format!("{p}.warm"),
                    Kind::Value,
                    &[],
                    vec![Arg::F(r.unit() * 5.0)],
                ));
            }
            7 => {
                let mode = r.below(2) as usize;
                script.push(call(
                    "line_give_c_beats",
                    "c.beats",
                    Kind::Event,
                    &["k", "w", "on", "mode"],
                    vec![
                        Arg::I(n),
                        Arg::F(r.unit()),
                        Arg::B(r.below(2) == 1),
                        Arg::E(mode as u32, ["slow", "fast"][mode]),
                    ],
                ));
            }
            8 => script.push(call(
                "line_give_a_hits",
                "a.hits",
                Kind::Event,
                &["n", "w", "on"],
                vec![Arg::I(n), Arg::F(r.unit() * 9.0), Arg::B(r.below(2) == 1)],
            )),
            _ => script.push(Op::Step),
        }
    }
    script.push(Op::Step);
    script.push(Op::Step);
    script
}

// ---- the tests ----

type Shared = Option<(&'static bench_check::Checked, Composed, Built)>;

fn pipeline_built() -> &'static Shared {
    static BUILT: std::sync::OnceLock<Shared> = std::sync::OnceLock::new();
    BUILT.get_or_init(|| {
        let (mut fix, c) = pipeline();
        let b = build(&mut fix, &c, "pipeline", &["-O0", "-pedantic"])?;
        Some((fix.ck, c, b))
    })
}

#[test]
fn a_poke_goes_down_every_kind_of_wire_as_the_oracle_carries_it() {
    let Some((ck, c, b)) = pipeline_built() else {
        return;
    };
    let script = vec![
        call("line_give_a_poke", "a.poke", Kind::Event, &["n"], vec![Arg::I(3)]),
        call("line_give_b_poke", "b.poke", Kind::Event, &["n"], vec![Arg::I(4)]),
        Op::Step,
        Op::Step,
        Op::Step,
        Op::Step,
    ];
    let r = parity(ck, c, b, &script, 1, 1 << 24);
    assert!(r.stopped.is_empty());
    // the delayed wire delivered a millisecond after the instant that sent it
    assert!(
        r.instants
            .iter()
            .any(|(ms, parts)| *ms == 1 && parts.iter().any(|p| p == "c")),
        "{:?}",
        r.instants
    );
}

#[test]
fn fifty_seeded_logs_of_the_pipeline_agree_with_the_oracle() {
    let Some((ck, c, b)) = pipeline_built() else {
        return;
    };
    let base = seed_base();
    let (mut kept_last, mut kept_first, mut instants, mut stopped, mut refused) = (0, 0, 0, 0, 0);
    for k in 0..50u64 {
        let r = parity(
            ck,
            c,
            b,
            &pipeline_log(base + k, 40, k % 5 == 0),
            (k % 7) as u32,
            1 << 24,
        );
        kept_last += r.overflowed[0];
        kept_first += r.overflowed[1];
        instants += r.instants.len();
        stopped += usize::from(!r.stopped.is_empty());
        refused += r.notes.len();
    }
    assert!(instants > 500, "the logs step: {instants}");
    assert!(stopped >= 3, "a trap stopped a part in some logs: {stopped}");
    assert!(
        refused > 0,
        "a delivery a consumer refused (a slider range, N008) was noted: {refused}"
    );
    assert!(kept_last > 10, "keepLast dropped records: {kept_last}");
    assert!(kept_first > 10, "keepFirst dropped records: {kept_first}");
}

/// How a script draws one argument of a call.
#[derive(Clone)]
enum Draw {
    Range(f64, f64),
    /// An integer field's value, inclusive at both ends.
    Int(i64, i64),
    Flag,
    Member(Vec<String>),
}

/// A call a log makes: the C function, the oracle's input, the record's fields and how each is drawn.
#[derive(Clone)]
struct Tpl {
    func: String,
    input: String,
    kind: Kind,
    fields: &'static [&'static str],
    draws: Vec<Draw>,
}

fn tpl(func: &str, input: &str, kind: Kind, fields: &'static [&'static str], draws: Vec<Draw>) -> Tpl {
    Tpl {
        func: func.into(),
        input: input.into(),
        kind,
        fields,
        draws,
    }
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

/// A log from one seed over `tpls`: a call for about two of three ops, else a step.
fn log_of(tpls: &[Tpl], seed: u64, len: usize) -> Vec<Op> {
    let mut r = Rng::new(seed);
    let mut script = vec![Op::Step];
    for _ in 0..len {
        if r.below(3) == 0 {
            script.push(Op::Step);
            continue;
        }
        let t = &tpls[r.below(tpls.len() as u64) as usize];
        let args = t
            .draws
            .iter()
            .map(|d| match d {
                Draw::Range(lo, hi) => Arg::F(lo + r.unit() * (hi - lo)),
                Draw::Int(lo, hi) => Arg::I(lo + r.below((hi - lo + 1) as u64) as i64),
                Draw::Flag => Arg::B(r.below(2) == 1),
                Draw::Member(ms) => {
                    let i = r.below(ms.len() as u64) as usize;
                    Arg::E(i as u32, leak(&ms[i]))
                }
            })
            .collect();
        script.push(call(&t.func, &t.input, t.kind, t.fields, args));
    }
    script.push(Op::Step);
    script.push(Op::Step);
    script
}

/// The members of the enum `ty` a part's header declares.
fn members(b: &Built, part: &str, ty: &str) -> Vec<String> {
    let t = &b.comp.parts.iter().find(|p| p.name == part).expect("part").header;
    let open = format!("typedef enum {ty} {{");
    let i = t.find(&open).unwrap_or_else(|| panic!("no enum {ty}"));
    let body = &t[i + open.len()..];
    body[..body.find('}').expect("end")]
        .split(',')
        .map(|m| m.trim().strip_prefix(&format!("{ty}_")).expect("prefixed").to_string())
        .collect()
}

fn logs(
    ck: &'static bench_check::Checked,
    c: &Composed,
    b: &Built,
    tpls: &[Tpl],
    n: std::ops::Range<u64>,
    len: usize,
    size: usize,
) -> (usize, usize) {
    let base = seed_base();
    let (mut instants, mut calls) = (0, 0);
    for k in n {
        let script = log_of(tpls, base + k, len);
        calls += script.iter().filter(|o| matches!(o, Op::Call { .. })).count();
        instants += parity(ck, c, b, &script, (k % 5) as u32, size).instants.len();
    }
    (instants, calls)
}

fn camera_tpls() -> Vec<Tpl> {
    vec![
        tpl(
            "camera_give_stage_tap",
            "stage.tap",
            Kind::Event,
            &["x"],
            vec![Draw::Range(0.0, 1.0)],
        ),
        tpl(
            "camera_give_stage_look",
            "stage.look",
            Kind::Event,
            &["value"],
            vec![Draw::Range(-1.0, 1.0)],
        ),
        tpl(
            "camera_give_design_slide",
            "design.slide",
            Kind::Event,
            &["value"],
            vec![Draw::Range(-10.0, 10.0)],
        ),
        tpl(
            "camera_adjust_sensor",
            "sensor",
            Kind::Slider,
            &[],
            vec![Draw::Range(5.0, 120.0)],
        ),
        tpl(
            "camera_adjust_fnumber",
            "fnumber",
            Kind::Slider,
            &[],
            vec![Draw::Range(0.7, 22.0)],
        ),
        tpl(
            "camera_adjust_objdist",
            "objdist",
            Kind::Slider,
            &[],
            vec![Draw::Range(150.0, 1.0e6)],
        ),
    ]
}

#[test]
fn fifty_seeded_logs_of_the_designed_camera_agree_with_the_oracle() {
    let (mut fix, c) = camera();
    let Some(b) = build(&mut fix, &c, "camera", &["-O0"]) else {
        return;
    };
    let (instants, calls) = logs(fix.ck, &c, &b, &camera_tpls(), 0..50, 30, 1 << 24);
    assert!(instants > 300 && calls > 500, "{instants} instants, {calls} calls");
}

fn lens_bench_logs(n: u64) {
    // the oracle takes seconds a log and a built program stays on its thread: each run of logs builds its own
    let ran: Option<Vec<(usize, usize)>> = split(n, 6, lens_bench_run).into_iter().collect();
    let Some(ran) = ran else { return };
    let (instants, calls) = ran.iter().fold((0, 0), |(i, c), r| (i + r.0, c + r.1));
    assert!(
        instants > 2 * n as usize && calls > 4 * n as usize,
        "{instants} instants, {calls} calls"
    );
}

/// The instants and calls of these logs, or `None` with no compiler.
fn lens_bench_run(ks: std::ops::Range<u64>) -> Option<(usize, usize)> {
    let (mut fix, c) = lens_bench();
    let b = build(&mut fix, &c, "lensbench", &["-O1"])?;
    let m = |ty: &str| members(&b, "design", ty);
    let tpls = vec![
        tpl(
            "lensBench_give_design_format",
            "design.format",
            Kind::Event,
            &["value"],
            vec![Draw::Member(m("design_Format"))],
        ),
        tpl(
            "lensBench_give_design_waves",
            "design.waves",
            Kind::Event,
            &["value"],
            vec![Draw::Member(m("design_Bands"))],
        ),
        tpl(
            "lensBench_give_design_priority",
            "design.priority",
            Kind::Event,
            &["value"],
            vec![Draw::Member(m("design_Priority"))],
        ),
        tpl(
            "lensBench_give_design_focus",
            "design.focus",
            Kind::Event,
            &["value"],
            vec![Draw::Range(0.5, 5.5)],
        ),
        tpl(
            "lensBench_give_design_bestFocus",
            "design.bestFocus",
            Kind::Event,
            &["best"],
            vec![Draw::Flag],
        ),
        tpl(
            "lensBench_give_design_fanField",
            "design.fanField",
            Kind::Event,
            &["value"],
            vec![Draw::Member(m("design_Field"))],
        ),
        tpl(
            "lensBench_give_design_mtfMax",
            "design.mtfMax",
            Kind::Event,
            &["value"],
            vec![Draw::Range(10.0, 100.0)],
        ),
        // the scene package's two shape Controls: which shape the Objects panel edits, and which one to focus on
        tpl(
            "lensBench_give_stage_pick",
            "stage.pick",
            Kind::Event,
            &["which"],
            vec![Draw::Int(0, 11)],
        ),
        tpl(
            "lensBench_give_stage_ask",
            "stage.ask",
            Kind::Event,
            &["which"],
            vec![Draw::Int(0, 11)],
        ),
        tpl(
            "lensBench_adjust_fnumber",
            "fnumber",
            Kind::Slider,
            &[],
            vec![Draw::Range(0.7, 22.0)],
        ),
        tpl(
            "lensBench_adjust_objdist",
            "objdist",
            Kind::Slider,
            &[],
            vec![Draw::Range(150.0, 1.0e6)],
        ),
    ];
    Some(logs(fix.ck, &c, &b, &tpls, ks, 14, 3 << 26))
}

/// Lens-bench: a lens design (a demand part of heavy steps) and its scene, wired both ways (a value wire
/// converted mm to m, a delayed focus request renamed and converted back), two sliders. Six logs here.
#[test]
fn six_seeded_logs_of_lens_bench_agree_with_the_oracle() {
    lens_bench_logs(6);
}

/// The criterion's fifty (about 16 s on the M5 Pro, 2026-12-12).
#[test]
#[ignore = "prerelease"]
fn fifty_seeded_logs_of_lens_bench_agree_with_the_oracle() {
    lens_bench_logs(50);
}

/// The pipeline under bounds checks and the sanitizers: nothing read or written outside a part's buffer, no
/// leak (each part's `close` lets go of what its ports hold, and the schedule holds nothing of its own).
#[test]
fn the_pipeline_under_the_sanitizers_and_bounds_checks_agrees_and_leaks_nothing() {
    let (mut fix, c) = pipeline();
    let flags = [
        "-O1",
        "-g",
        "-DBOUNDS",
        "-fsanitize=address,undefined",
        "-fno-sanitize-recover=undefined",
    ];
    let Some(b) = build(&mut fix, &c, "pipeline-san", &flags) else {
        return;
    };
    for k in 0..6u64 {
        parity(
            fix.ck,
            &c,
            &b,
            &pipeline_log(seed_base() + k, 40, k % 2 == 0),
            k as u32,
            1 << 24,
        );
    }
}

/// A buffer under what the parts need is `WB_TOO_SMALL` and no run.
#[test]
fn a_buffer_under_the_minimum_is_too_small() {
    let Some((_, _, b)) = pipeline_built() else {
        return;
    };
    let min: usize = b
        .comp
        .header
        .split("_MEMORY_MIN ")
        .nth(1)
        .and_then(|t| t.split('u').next())
        .and_then(|t| t.parse().ok())
        .expect("the minimum");
    let parts: usize = b.comp.parts.iter().map(|p| p.memory_min as usize).sum();
    assert!(parts < min, "the header counts the run object beside the parts");
    assert_eq!(run_c(b, &[], 0, parts - 1).open, 5);
    // the part minimums do not count their queues yet (README Traps), so a buffer near the minimum traps
    // at `open`: a roomy one opens
    assert_eq!(run_c(b, &[], 0, 1 << 24).open, 0);
}

// ---- what each wire feature does, in a workbench built for the test ----

pub fn state_of<'r>(r: &'r Report, part: &str) -> &'r wb_base::Value {
    &r.states
        .iter()
        .find(|(n, _)| n == part)
        .unwrap_or_else(|| panic!("no part {part}"))
        .1
}

fn numbers(v: &wb_base::Value, field: &str) -> Vec<f64> {
    match v.get(field) {
        Some(wb_base::Value::Array(xs)) => xs.iter().map(|x| x.as_f64().expect("a number")).collect(),
        other => panic!("no list `{field}`: {other:?}"),
    }
}

#[test]
fn a_renamed_given_and_scaled_record_arrives_typed() {
    let Some((ck, c, b)) = pipeline_built() else {
        return;
    };
    let script = vec![Op::Step, poke("a", 3), Op::Step, Op::Step];
    let r = parity(ck, c, b, &script, 0, 1 << 24);
    // `n` arrives as `k`, `mode` is the constant `.fast`, and `w` (7.5 mm) is 0.0075 m
    let b_state = state_of(&r, "b");
    assert_eq!(b_state.get("beats").and_then(|v| v.as_f64()), Some(1.0));
    assert_eq!(b_state.get("fast").and_then(|v| v.as_f64()), Some(1.0));
    assert_eq!(numbers(b_state, "got"), [3.0]);
    assert_eq!(b_state.get("sum").and_then(|v| v.as_f64()), Some(7.5 * 0.001));
}

#[test]
fn a_delayed_wire_delivers_a_millisecond_after_its_instant() {
    let Some((ck, c, b)) = pipeline_built() else {
        return;
    };
    let script = vec![Op::Step, poke("b", 4), Op::Step, Op::Step, Op::Step];
    let r = parity(ck, c, b, &script, 0, 1 << 24);
    // b steps at 1 ms, so c takes the record at 2 ms and not at 1 ms
    assert_eq!(numbers(state_of(&r, "c"), "got"), [4.0]);
    assert!(
        r.instants.iter().any(|(m, p)| *m == 2 && p.contains(&"c".to_string())),
        "{:?}",
        r.instants
    );
}

#[test]
fn a_param_wire_moves_its_slider_a_millisecond_later_and_wakes_its_readers() {
    let Some((ck, c, b)) = pipeline_built() else {
        return;
    };
    let script = vec![Op::Step, poke("d", 2), Op::Step, Op::Step, Op::Step];
    let r = parity(ck, c, b, &script, 0, 1 << 24);
    // d stepped at 1 ms and its level changed, so `drive` moves at 2 ms and c, which reads it, steps then
    assert!(
        r.instants.iter().any(|(m, p)| *m == 2 && p == &vec!["c".to_string()]),
        "{:?}",
        r.instants
    );
    // c's level is steps * drive + T: the slider was live in its memory
    let level = state_of(&r, "c")
        .get("level")
        .and_then(|v| v.as_f64())
        .expect("a level");
    assert!(level > 3.0, "{level}");
}

#[test]
fn keep_last_drops_the_oldest_and_keep_first_the_newest() {
    let Some((ck, c, b)) = pipeline_built() else {
        return;
    };
    // a sends 4 hits at once to b's beats (3 a step, `.keepLast`); b sends 4 to c's hits (2 a step, `.keepFirst`)
    let mut script = vec![Op::Step];
    for n in [1, 2, 3, 4] {
        script.push(poke("a", n));
        script.push(poke("b", n + 10));
    }
    script.extend([Op::Step, Op::Step, Op::Step, Op::Step]);
    let r = parity(ck, c, b, &script, 0, 1 << 24);
    assert!(r.overflowed[0] >= 1 && r.overflowed[1] >= 2, "{:?}", r.overflowed);
    // `.keepLast` dropped a's oldest on the way to b; `.keepFirst` kept the first two of b's four for c
    assert_eq!(numbers(state_of(&r, "b"), "got"), [2.0, 3.0, 4.0]);
    assert_eq!(numbers(state_of(&r, "c"), "got"), [11.0, 12.0]);
}

#[test]
fn a_trap_stops_its_part_and_not_the_workbench() {
    let Some((ck, c, b)) = pipeline_built() else {
        return;
    };
    let script = vec![
        Op::Step,
        poke("a", 7),
        poke("b", 2),
        Op::Step,
        Op::Step,
        poke("a", 1),
        poke("c", 3),
        Op::Step,
        Op::Step,
    ];
    let r = parity(ck, c, b, &script, 0, 1 << 24);
    assert_eq!(r.stopped, ["a"], "a is named stopped in both");
    // the others went on: c stepped for its poke after the trap
    assert!(
        r.instants.iter().skip(2).any(|(_, p)| p.contains(&"c".to_string())),
        "{:?}",
        r.instants
    );
}

// ---- the odd shapes of a schedule ----

/// The odd shapes build warning-free (build compiles with -Wall -Wextra -Werror) and agree with
/// the oracle: a workbench with no wires has nothing to send, so the generator leaves the delivery
/// machinery out rather than emit it unused; the two wired shapes keep every wire feature on one wire.
/// Each is given a poke per part (no wire feeds a poke here) and stepped; the oracle answers every
/// give's verdict, every step's instant, the parts that stepped and each part's hash.
#[test]
fn an_oddly_wired_workbench_builds_warning_free_and_agrees_with_the_oracle() {
    let odd: [(&str, &str, &str, &[&str]); 5] = [
        ("solo", SOLO, "solo", &["a"]),
        ("pair", PAIR, "pair", &["a", "b"]),
        ("trio", TRIO, "trio", &["a", "b", "c"]),
        ("delayed", ALL_DELAYED, "delayed", &["a", "b"]),
        ("plain", NO_DELAY, "plain", &["a", "b"]),
    ];
    for (tag, entry, name, pokes) in odd {
        let mut fix = workbench(entry, &[("pipe", PIPE)]);
        let c = composed(&mut fix, name);
        let Some(b) = build(&mut fix, &c, tag, &["-O0", "-pedantic"]) else {
            continue;
        };
        let mut script: Vec<Op> = Vec::new();
        for p in pokes {
            script.push(call(
                &format!("{tag}_give_{p}_poke"),
                &format!("{p}.poke"),
                Kind::Event,
                &["n"],
                vec![Arg::I(3)],
            ));
        }
        for _ in 0..5 {
            script.push(Op::Step);
        }
        let r = parity(fix.ck, &c, &b, &script, 1, 1 << 24);
        assert!(r.stopped.is_empty(), "{tag}: nothing traps");
        let first = r.instants.first().expect("the first instant ran");
        for p in pokes {
            assert!(
                first.1.contains(&p.to_string()),
                "{tag}: `{p}` stepped at 0 ms: {:?}",
                first.1
            );
        }
        match tag {
            // a delayed wire delivers a millisecond after its instant: b steps again for it
            "delayed" => assert!(
                r.instants
                    .iter()
                    .any(|(ms, parts)| *ms == 1 && parts.iter().any(|p| p == "b")),
                "{tag}: the delayed wire delivered at 1 ms: {:?}",
                r.instants
            ),
            // an undelayed wire delivers in its instant: both parts stepped together at 0
            "plain" => assert!(
                first.1.contains(&"b".to_string()),
                "{tag}: b stepped in a's instant: {:?}",
                first.1
            ),
            _ => {}
        }
    }
}

// ---- what is refused, by the part's name ----

fn refusal(fix: &mut Fixture, c: &Composed) -> String {
    compose(fix.ck, &mut fix.eval, c, Budgets::Keep)
        .err()
        .unwrap_or_else(|| panic!("exported"))
        .to_string()
}

#[test]
fn a_tick_part_is_refused_with_its_name() {
    let mut fix = workbench(TICKED, &[("pipe", PIPE)]);
    let c = composed(&mut fix, "ticked");
    let e = refusal(&mut fix, &c);
    assert!(e.contains("part `beat`") && e.contains(".tick"), "{e}");
    assert!(!e.contains("`slow`"), "the demand part is not blamed: {e}");
}

#[test]
fn the_survey_is_refused_for_its_tick_parts_by_name() {
    let mut fix = Fixture::fixture_program("workbench-page/survey", "survey.bench", None);
    let c = composed(&mut fix, "survey");
    let e = refusal(&mut fix, &c);
    assert!(e.contains("part `ground`") && e.contains(".tick"), "{e}");
}

/// A part with a `to:` place and no step (a new `init` is all an adjust does to it), wired into one that steps.
const FEEDER: &str = r#"bench 1
export builder Feeder { scale: f64 in 0.0...100.0 = 2.0 }
record State { out level: f64 }
pub language Feeder {
  fn init(p: Feeder) -> State { return State(level: p.scale * 10.0) }
}
pub ui Feeder {
  fn face(st: State, p: Feeder, v: View) -> Node { return el(.div, .(), [text("")]) }
  control scale = .number(to: (p) => p.scale)
}
"#;

const TALLY: &str = r#"bench 1
export builder Tally { add: f64 in 0.0...100.0 = 1.0 }
record State { sum: f64 = 0.0, steps: int = 0 }
pub language Tally {
  fn init(p: Tally) -> State { return State(sum: p.add) }
  fn step(st: inout State, p: Tally, warm: f64 = 0.0) { st.sum += warm + p.add
    st.steps += 1 }
}
pub ui Tally {
  fn face(st: State, p: Tally, v: View) -> Node { return el(.div, .(), [text("")]) }
  control add = .number(to: (p) => p.add)
}
"#;

#[test]
fn a_parts_adjust_is_the_workbenchs_and_goes_down_its_wires() {
    let entry = r#"bench 1
use workbench { Workbench }
use feeder { Feeder }
use tally { Tally }
let a = Feeder()
let b = Tally()
pub let desk = Workbench()
  .part(a)
  .part(b)
  .wire(from: a.out.level, to: b.in.warm)
  .show(.row(items: [(1, a), (1, b)]))
"#;
    let view = "use view { Node, View, el, text }\n";
    let feeder = FEEDER.replacen("bench 1\n", &format!("bench 1\n{view}"), 1);
    let tally = TALLY.replacen("bench 1\n", &format!("bench 1\n{view}"), 1);
    let mut fix = workbench(entry, &[("feeder", &feeder), ("tally", &tally)]);
    let c = composed(&mut fix, "desk");
    let Some(b) = build(&mut fix, &c, "adjust", &[]) else {
        return;
    };
    let h = &b.comp.header;
    assert!(h.contains("desk_adjust_a_scale(desk_run *run, double value)"), "{h}");
    assert!(h.contains("desk_adjust_b_add(desk_run *run, double value)"), "{h}");
    let adjust = |part: &str, control: &str, x: f64| {
        call(
            &format!("desk_adjust_{part}_{control}"),
            &format!("{part}.{control}"),
            Kind::Adjust,
            &[],
            vec![Arg::F(x)],
        )
    };
    let script = vec![
        Op::Step,
        adjust("a", "scale", 4.0),
        Op::Step,
        Op::Step,
        adjust("b", "add", 5.0),
        Op::Step,
        Op::Step,
        adjust("a", "scale", 101.0),
        Op::Step,
    ];
    let r = parity(fix.ck, &c, &b, &script, 0, 1 << 24);
    assert!(
        r.instants.iter().any(|(_, p)| p.contains(&"a".to_string())),
        "{:?}",
        r.instants
    );
    let sum = state_of(&r, "b").get("sum").and_then(|v| v.as_f64()).expect("a sum");
    assert!(sum > 5.0, "{sum}");
}
