//! The C run object (`c/session.c` and `src/session.rs`): open, step, text, state, trap and close of
//! generated C held to the LIR interpreter's `Resident` (the oracle): the same canonical state hash after
//! every step and the same text, at -O0 and -O1; a trap with the interpreter's kind, site and line; two
//! runs at once; no writable global; no leak under -DBOUNDS; the corpus under the sanitizers.

use crate::cc::{c_dir, compile, compilers, scratch};
use crate::fixtures::Fixture;
use bench_c::Budgets;
use bench_check::TyId;
use bench_export::desc::describe;
use bench_export::header::{WB_H, header};
use bench_export::session::{Session, session};
use bench_lir::LirSession;
use bench_lir::session::CallError;
use bench_rt::{Budget, Rec, Val};
use std::path::{Path, PathBuf};
use std::process::Command;
use wb_base::OffsetMap;

/// A number Program with a state and no ports: an FM voice, two operators and noise, on a clock of
/// 1/100 s. Lists, a string, an enum, an optional, a bool and a nested record in its state.
pub const VOICE: &str = r#"
enum Stage { attack, sustain, release }
record Osc { phase: f64 = 0.0, level: f64 = 0.0 }
pub builder Voice {
  freq: f64 in 20.0...2000.0 = 220.0,
  ratio: f64 in 0.5...8.0 = 2.0,
  depth: f64 in 0.0...10.0 = 1.5,
  noise: f64 in 0.0...1.0 = 0.02,
}
record State {
  car: Osc = Osc(),
  mod: Osc = Osc(),
  trail: [f64] = [],
  label: String = "",
  steps: int = 0,
  stage: Stage = Stage.attack,
  gate: bool = true,
  peak: f64? = none,
  pair: (int, f64) = (0, 0.0),
  out level: f64 = 0.0,
}
pub language Voice {
  fn clock(p: Voice) -> Clock { return .tick(seconds: 0.01) }
  fn init(p: Voice) -> State { return State() }
  fn step(st: inout State, p: Voice, t: Time, rng: inout Rng) {
    let tau = 6.283185307179586
    st.mod.phase = st.mod.phase + tau * p.freq * p.ratio * t.dt
    st.car.phase = st.car.phase + tau * p.freq * t.dt + p.depth * sin(st.mod.phase)
    let n = (rng.next() - 0.5) * p.noise
    st.level = sin(st.car.phase) + n
    st.car.level = st.level
    st.trail.push(st.level)
    if st.trail.count > 32 { st.trail.removeFirst() }
    st.steps += 1
    st.label = "step {st.steps} at {t.now:.2}"
    st.pair = (st.steps, st.level)
    if st.steps > 20 { st.stage = Stage.sustain }
    if st.steps > 60 { st.stage = Stage.release }
    st.gate = st.steps % 7 != 0
    st.peak = st.level
  }
  fn text(st: State, p: Voice) -> String { return "{st.label}: {st.level:.4} {st.trail.count} samples" }
}
pub let voice = Voice()
"#;

/// A paraxial trace of a fan of rays through one spherical surface, one more ray each step: lists of
/// lists, a record per ray, a map by name, an optional and a string.
const LENS: &str = r#"
record Ray { height: f64, slope: f64, out: f64 }
pub builder Lens {
  radius: f64 in 10.0...500.0 = 80.0,
  index: f64 in 1.0...2.5 = 1.5168,
  fan: int in 1...64 = 9,
}
record State {
  rays: [Ray] = [],
  fans: [[f64]] = [],
  focus: f64? = none,
  names: [String: f64] = [String: f64](),
  note: String = "",
  out spread: f64 = 0.0,
}
pub language Lens {
  fn clock(p: Lens) -> Clock { return .tick(seconds: 0.05) }
  fn init(p: Lens) -> State { return State() }
  fn step(st: inout State, p: Lens, t: Time) {
    var fan: [f64] = []
    for i in 0 ..< p.fan {
      let h = (f64(i) + 1.0) / f64(p.fan) * 10.0
      let u = 0.0
      let i1 = h / p.radius
      let i2 = i1 / p.index
      let u2 = u + (i1 - i2) - h / p.radius * 0.0
      let l = h / u2
      fan.push(l)
      if i == p.fan - 1 {
        st.rays.push(Ray(height: h, slope: u2, out: l))
        st.names["last"] = l
        st.focus = l
      }
    }
    st.fans.push(fan)
    st.spread = fan[0] - fan[p.fan - 1]
    st.note = "fan {st.fans.count} ({t.now:.2} s)"
  }
  fn text(st: State, p: Lens) -> String { return "{st.note}: spread {st.spread:.5}" }
}
pub let lens = Lens()
"#;

/// A step that fails: the list it indexes is three long, and the fourth step reads its fourth item.
const BOOM: &str = r#"
pub builder Boom { n: int = 1 }
record State { xs: [int] = [1, 2, 3], at: int = 0, got: int = 0, label: String = "" }
pub language Boom {
  fn clock(p: Boom) -> Clock { return .tick(seconds: 0.5) }
  fn init(p: Boom) -> State { return State() }
  fn step(st: inout State, p: Boom, t: Time) {
    st.label = "at {st.at}"
    st.got = st.xs[st.at]
    st.at += 1
  }
  fn text(st: State, p: Boom) -> String { return st.label }
}
pub let boom = Boom()
"#;

fn voice() -> Fixture {
    Fixture::source("voice", VOICE)
}
fn lens() -> Fixture {
    Fixture::source("lens", LENS)
}
fn boom() -> Fixture {
    Fixture::source("boom", BOOM)
}
fn epidemic() -> Fixture {
    Fixture::example("epidemic", "epidemic.bench")
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// What a run gives at each stage: the state's hash, the live blocks, and the text.
#[derive(Debug, PartialEq, Clone)]
struct Seen {
    hash: String,
    live: u32,
    text: Option<String>,
}

/// The oracle: the interpreter's session driven as a run drives it (the clock's instants, the `Rng`).
struct Oracle {
    sess: LirSession,
    ty: TyId,
    ck: &'static bench_check::Checked,
    ports: Vec<(bool, TyId)>,
    period: (u64, u64),
    rng: u32,
    tick: u64,
    prev_t: f64,
    has_text: bool,
}

fn record_of(ck: &bench_check::Checked, ty: TyId, fields: Vec<Val>) -> Val {
    let bench_check::TyKind::Record(decl) = ck.types.kind(ty) else {
        return Val::Unit;
    };
    Val::Record(std::rc::Rc::new(Rec {
        decl: *decl,
        index: 0,
        fields,
    }))
}

impl Oracle {
    fn new(fix: &Fixture, period: (u64, u64), seed: u32) -> Oracle {
        let lang = wb_run::language_of(fix.ck, &fix.eval, &fix.program).expect("language");
        let (sess, _) = fix.open();
        Oracle {
            sess,
            ty: lang.state_ty.expect("a state"),
            ck: fix.ck,
            ports: lang
                .ports
                .iter()
                .map(|p| (matches!(p.kind, wb_run::PortKind::Time), p.ty))
                .collect(),
            period,
            rng: seed,
            tick: 0,
            prev_t: 0.0,
            has_text: lang.has_text,
        }
    }

    fn seen(&mut self) -> Seen {
        let hash = hex(&self.sess.hash(self.ck, self.ty).expect("hash"));
        let text = self.has_text.then(|| {
            let done = self.sess.call("text", vec![], Budget::default(), Some(self.ck));
            match done.result.expect("text").value {
                Val::Str(ref s) => s.to_string(),
                v => panic!("text is not a string: {v:?}"),
            }
        });
        Seen {
            hash,
            live: self.sess.live_blocks(),
            text,
        }
    }

    /// One step; `Err` is the trap.
    fn step(&mut self) -> Result<(), bench_rt::Trap> {
        let t = (self.tick * self.period.0) as f64 / self.period.1 as f64;
        let dt = if self.tick == 0 { 0.0 } else { t - self.prev_t };
        self.prev_t = t;
        let ports: Vec<Val> = self
            .ports
            .iter()
            .map(|(time, ty)| {
                if *time {
                    record_of(self.ck, *ty, vec![Val::F64(t), Val::F64(dt)])
                } else {
                    record_of(self.ck, *ty, vec![Val::Int(i64::from(self.rng))])
                }
            })
            .collect();
        let done = self.sess.call("step", ports, Budget::default(), Some(self.ck));
        match done.result {
            Ok(d) => {
                for v in d.inouts {
                    if let Val::Record(ref r) = v {
                        self.rng = r.fields[0].as_int() as u32;
                    }
                }
                self.tick += 1;
                Ok(())
            }
            Err(CallError::Run(bench_rt::RunError::Trap(t))) => Err(t),
            Err(e) => panic!("the step failed another way: {e:?}"),
        }
    }
}

/// A program built, with its files in a scratch folder.
pub(crate) struct Built {
    pub dir: PathBuf,
    pub prefix: String,
    pub s: Session,
    /// The state's table; none for a Program whose `init` traps (it has no state to describe).
    desc: Option<bench_export::desc::Desc>,
}

pub(crate) fn build(fix: &mut Fixture) -> Built {
    let lang = wb_run::language_of(fix.ck, &fix.eval, &fix.program).expect("language");
    let (sess, ir) = fix.open();
    let (_, ty, _) = sess.memory();
    let desc = describe(fix.ck, lang.state_ty.expect("state"), &ir.types, ty).expect("descriptor");
    build_with(fix, Some(desc))
}

fn build_with(fix: &mut Fixture, desc: Option<bench_export::desc::Desc>) -> Built {
    let s = session(fix.ck, &mut fix.eval, &fix.program, Budgets::Keep).unwrap_or_else(|e| panic!("{}: {e}", fix.name));
    let dir = scratch(&format!("session-{}", fix.name));
    let put = |name: &str, text: &str| std::fs::write(dir.join(name), text).expect("write");
    put("wb.h", WB_H);
    put(&format!("{}.h", s.header.prefix), &s.header.text);
    put(&format!("{}.c", s.header.prefix), &s.c);
    put("bench_math.h", bench_c::MATH_H);
    put("bench_math.c", bench_c::MATH_C);
    Built {
        dir,
        prefix: s.header.prefix.clone(),
        s,
        desc,
    }
}

/// The driver's main: opens, then steps `argv[1]` times, printing after each what a run gives.
fn driver_main(b: &Built, has_step: bool, has_text: bool) -> String {
    let p = &b.prefix;
    let text = if has_text {
        format!(
            "{{ wb_text t; wb_status s = {p}_text(run, &t); if (s != WB_OK) printf(\"text %d\\n\", s); else {{ printf(\"T \"); hex((const uint8_t *)t.utf8, t.len); printf(\"\\n\"); }} }}"
        )
    } else {
        String::new()
    };
    let step = if has_step {
        format!("s = {p}_step(run); printf(\"step %d\\n\", s); if (s != WB_OK) break;")
    } else {
        "break;".to_string()
    };
    format!(
        r#"
#define WB_TEST_HOOKS 1
#include "{p}.c"
#include <stdio.h>
#include <stdlib.h>
#include "hash.h"
{desc}
static void hex(const uint8_t *b, size_t n) {{ size_t i; for (i = 0; i < n; i++) printf("%02x", b[i]); }}
static void report({p}_run *run) {{
  uint8_t out[32]; bh_frame frames[256];
  int r = bh_state_hash(&st_desc, run->bs.x.mem, run->bs.x.mem_len, bs_{p}_prog.state_home, frames, 256, out);
  printf("H "); if (r) printf("E%d", r); else hex(out, 32);
  printf(" L %u\n", {p}_test_live(run));
  {text}
}}
int main(int argc, char **argv) {{
  int steps = argc > 1 ? atoi(argv[1]) : 0, i;
  unsigned seed = argc > 2 ? (unsigned)atoi(argv[2]) : 0u;
  size_t size = argc > 3 ? (size_t)atol(argv[3]) : (size_t)1 << 22;
  unsigned char *buf = malloc(size + 3);
  wb_options o; wb_text none;
  {p}_run *run = NULL; wb_status s;
  (void)none;
  memset(&o, 0, sizeof o); o.seed = seed;
  s = {p}_open(buf + 3, size, NULL, &o, &run);
  printf("open %d\n", s);
  if (s == WB_OK) {{
    report(run);
    for (i = 0; i < steps; i++) {{
      {step}
      report(run);
    }}
  }}
  if (run) {{
    wb_trap t = {p}_trap(run);
    if (t.kind != WB_TRAP_NONE) printf("trap %d %s %s %u %u %s\n", (int)t.kind, t.name, t.file, t.line, t.column, t.function);
    {step_after}
    printf("close %d\n", {p}_close(run));
    printf("L %u\n", {p}_test_live(run));
  }}
  free(buf);
  return 0;
}}
"#,
        desc = b.desc.as_ref().expect("a state").to_c("st"),
        step_after = if has_step {
            format!("printf(\"after-trap step %d\\n\", {p}_step(run));")
        } else {
            String::new()
        }
    )
}

pub(crate) fn compile_driver(b: &Built, main: &str, exe: &str, flags: &[&str]) -> PathBuf {
    let src = b.dir.join("main.c");
    std::fs::write(&src, main).expect("write main");
    let hash = c_dir().join("hash.c");
    let math = b.dir.join("bench_math.c");
    let dir = b.dir.to_str().expect("utf-8").to_string();
    let mut f: Vec<&str> = vec!["-I", &dir];
    f.extend(flags);
    f.push("-lm");
    let mut srcs: Vec<&Path> = vec![&src, &hash];
    if !b.s.math.is_empty() {
        srcs.push(&math);
    }
    // The build is shared, as ports' compile_driver's is: a key over everything the compile reads
    // answers a prior build's binary, so one Program at one flavor compiles once for every test.
    let mut texts = vec![
        main.to_string(),
        b.s.c.clone(),
        b.s.header.text.clone(),
        WB_H.to_string(),
    ];
    texts.push(std::fs::read_to_string(&hash).expect("hash.c reads"));
    if !b.s.math.is_empty() {
        texts.push(bench_c::MATH_C.to_string());
        texts.push(bench_c::MATH_H.to_string());
    }
    let refs: Vec<&str> = texts.iter().map(|s| s.as_str()).collect();
    let key = crate::cc::build_key(exe, flags, &refs);
    crate::cc::compile_shared(&key, exe, &srcs, &f).unwrap_or_else(|e| panic!("{}: does not compile:\n{e}", b.prefix))
}

fn run_driver(bin: &Path, steps: u32, seed: u32, size: usize) -> String {
    let out = Command::new(bin)
        .args([steps.to_string(), seed.to_string(), size.to_string()])
        .output()
        .expect("runs");
    assert!(
        out.status.success(),
        "the driver ended {:?}: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("utf-8")
}

/// The driver's lines read as what the oracle sees: `open 0`, then H/T pairs, `step 0` between.
fn parse_seen(out: &str, has_text: bool) -> Vec<Seen> {
    let mut seen = Vec::new();
    let mut lines = out.lines().peekable();
    while let Some(l) = lines.next() {
        if let Some(rest) = l.strip_prefix("H ") {
            let (hash, live) = rest.split_once(" L ").expect("H line");
            let text = if has_text {
                let t = lines.next().expect("T line");
                let h = t.strip_prefix("T ").expect("T line");
                let bytes: Vec<u8> = (0..h.len() / 2)
                    .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).expect("hex"))
                    .collect();
                Some(String::from_utf8(bytes).expect("utf-8 text"))
            } else {
                None
            };
            seen.push(Seen {
                hash: hash.to_string(),
                live: live.parse().expect("live"),
                text,
            });
        }
    }
    seen
}

/// 1,000 steps (or the program's own count) through the C equal the interpreter after every step.
fn parity(fix: Fixture, period: (u64, u64), steps: u32, seed: u32, flags: &[&str]) {
    parity_in(fix, period, steps, seed, flags, 1 << 22);
}

/// [`parity`] in a buffer of `size` bytes.
fn parity_in(mut fix: Fixture, period: (u64, u64), steps: u32, seed: u32, flags: &[&str], size: usize) {
    let found = compilers();
    if found.is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    let b = build(&mut fix);
    let has = |f: &str| b.s.header.protos.iter().any(|p| p.name == format!("{}_{f}", b.prefix));
    let (has_step, has_text) = (has("step"), has("text"));
    let main = driver_main(&b, has_step, has_text);
    for (name, exe) in found {
        let bin = compile_driver(&b, &main, &exe, flags);
        let out = run_driver(&bin, steps, seed, size);
        assert!(
            out.starts_with("open 0\n"),
            "{}: {name}: {}",
            fix.name,
            &out[..out.len().min(300)]
        );
        let got = parse_seen(&out, has_text);
        let mut oracle = Oracle::new(&fix, period, seed);
        let mut want = vec![oracle.seen()];
        if has_step {
            for _ in 0..steps {
                oracle
                    .step()
                    .unwrap_or_else(|t| panic!("{}: the oracle trapped: {t:?}", fix.name));
                want.push(oracle.seen());
            }
        }
        assert_eq!(
            got.len(),
            want.len(),
            "{} ({name} {flags:?}): one report per step",
            fix.name
        );
        for (i, (g, w)) in got.iter().zip(&want).enumerate() {
            assert_eq!(g, w, "{} ({name} {flags:?}): after step {i}", fix.name);
        }
        assert!(
            out.contains("close 0\nL 0\n"),
            "{}: close lets every block go: {out}",
            fix.name
        );
    }
}

#[test]
fn epidemic_opens_runs_init_and_closes_with_the_interpreters_state_and_text() {
    for flags in [&["-O0"][..], &["-O1"]] {
        parity(epidemic(), (1, 1), 0, 0, flags);
    }
}

/// A typeface (grotesk: outlines for every glyph, a non-game Program with a large `p` and state, no
/// step) opens with the interpreter's state and text, with the sanitizers on.
#[test]
fn a_typeface_opens_with_the_interpreters_state_and_text() {
    for flags in [&["-O1"][..], &["-O0", "-DBOUNDS", "-fsanitize=address,undefined"]] {
        parity_in(
            Fixture::example("grotesk", "grotesk.bench"),
            (1, 1),
            0,
            0,
            flags,
            1 << 26,
        );
    }
}

#[test]
fn an_fm_voice_runs_a_thousand_steps_with_the_interpreters_hash_and_text() {
    for flags in [&["-O0"][..], &["-O1"]] {
        parity(voice(), (1, 100), 1000, 7, flags);
    }
}

#[test]
fn a_lens_trace_runs_a_thousand_steps_with_the_interpreters_hash_and_text() {
    for flags in [&["-O0"][..], &["-O1"]] {
        parity(lens(), (1, 20), 1000, 0, flags);
    }
}

#[test]
fn the_voice_under_bounds_and_the_sanitizers_agrees_and_leaks_nothing() {
    parity(
        voice(),
        (1, 100),
        200,
        3,
        &[
            "-O1",
            "-DBOUNDS",
            "-fsanitize=address,undefined",
            "-fno-sanitize-recover=undefined",
        ],
    );
}

#[test]
fn epidemic_under_bounds_and_the_sanitizers_agrees_and_leaks_nothing() {
    parity(
        epidemic(),
        (1, 1),
        0,
        0,
        &[
            "-O1",
            "-DBOUNDS",
            "-fsanitize=address,undefined",
            "-fno-sanitize-recover=undefined",
        ],
    );
}

#[test]
fn a_trap_in_step_answers_the_interpreters_kind_site_and_line_and_the_run_is_discarded() {
    let found = compilers();
    let Some((_, exe)) = found.first() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = boom();
    let b = build(&mut fix);
    let main = driver_main(&b, true, true);
    let bin = compile_driver(&b, &main, exe, &["-O1", "-DBOUNDS"]);
    let out = run_driver(&bin, 10, 0, 1 << 22);
    let mut oracle = Oracle::new(&fix, (1, 2), 0);
    let mut trap = None;
    for _ in 0..10 {
        match oracle.step() {
            Ok(()) => {}
            Err(t) => {
                trap = Some(t);
                break;
            }
        }
    }
    let t = trap.expect("the oracle traps on the fourth step");
    let text = &fix.ck.file(t.file).text;
    let pos = OffsetMap::new(text).position(t.span.start).expect("position");
    let want = format!(
        "trap {} {} {} {} {} {}",
        bench_lir::run_block::trap_code(t.kind),
        t.kind.code(),
        fix.ck.file(t.file).path,
        pos.line,
        pos.column + 1,
        t.function
    );
    assert!(out.contains(&want), "want `{want}` in:\n{out}");
    assert!(out.contains("step 2\n"), "a trap is the status WB_TRAPPED (2): {out}");
    assert!(
        out.contains("after-trap step 6\n"),
        "a call after a trap is WB_BAD_CALL (6): {out}"
    );
    assert!(out.contains("close 0\n"), "close is still safe: {out}");
    assert!(!out.contains("text 2"), "no text was asked of a trapped run");
}

#[test]
fn a_buffer_too_small_answers_too_small_and_sets_run_to_null() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = voice();
    let b = build(&mut fix);
    let main = driver_main(&b, true, true);
    let bin = compile_driver(&b, &main, &exe, &["-O1"]);
    let out = run_driver(&bin, 1, 0, 100);
    assert!(out.starts_with(&format!("open {}\n", 5)), "WB_TOO_SMALL is 5: {out}");
    assert!(
        !out.contains("close"),
        "*run is NULL, so the driver has nothing to close: {out}"
    );
    let h = header(fix.ck, &mut fix.eval, &fix.program).expect("header");
    let min = h.memory_min as usize;
    let out = run_driver(&bin, 1, 0, min);
    assert!(out.starts_with("open 0\n"), "MEMORY_MIN opens it: {out}");
}

#[test]
fn two_runs_of_one_program_do_not_touch_each_other() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = voice();
    let b = build(&mut fix);
    let p = &b.prefix;
    let main = format!(
        r#"
#define WB_TEST_HOOKS 1
#include "{p}.c"
#include <stdio.h>
#include <stdlib.h>
#include "hash.h"
{desc}
static void hex(const uint8_t *b, size_t n) {{ size_t i; for (i = 0; i < n; i++) printf("%02x", b[i]); }}
static void report(const char *tag, {p}_run *run) {{
  uint8_t out[32]; bh_frame frames[256]; wb_text t;
  int r = bh_state_hash(&st_desc, run->bs.x.mem, run->bs.x.mem_len, bs_{p}_prog.state_home, frames, 256, out);
  printf("%s H ", tag); if (r) printf("E%d", r); else hex(out, 32);
  {p}_text(run, &t);
  printf(" T "); hex((const uint8_t *)t.utf8, t.len); printf("\n");
}}
int main(int argc, char **argv) {{
  int steps = argc > 1 ? atoi(argv[1]) : 0, i;
  size_t size = (size_t)1 << 22;
  unsigned char *ba = malloc(size), *bb = malloc(size);
  wb_options oa, ob; {p}_run *a = NULL, *bq = NULL;
  memset(&oa, 0, sizeof oa); memset(&ob, 0, sizeof ob);
  oa.seed = 1; ob.seed = 2;
  if ({p}_open(ba, size, NULL, &oa, &a) || {p}_open(bb, size, NULL, &ob, &bq)) return 3;
  report("A", a); report("B", bq);
  for (i = 0; i < steps; i++) {{
    if ({p}_step(a)) return 4;
    report("A", a);
    if ({p}_step(bq)) return 5;
    report("B", bq);
    if (i % 3 == 0) {{ if ({p}_step(a)) return 6; report("A", a); }}
  }}
  {p}_close(a); {p}_close(bq);
  free(ba); free(bb);
  return 0;
}}
"#,
        desc = b.desc.as_ref().expect("a state").to_c("st")
    );
    let bin = compile_driver(&b, &main, &exe, &["-O1", "-fsanitize=address,undefined"]);
    let out = Command::new(&bin).arg("90").output().expect("runs");
    assert!(
        out.status.success(),
        "{:?}: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    let mut oa = Oracle::new(&fix, (1, 100), 1);
    let mut ob = Oracle::new(&fix, (1, 100), 2);
    let line = |o: &mut Oracle, tag: &str| {
        let s = o.seen();
        let t = s.text.unwrap_or_default();
        format!("{tag} H {} T {}", s.hash, hex(t.as_bytes()))
    };
    let mut want = vec![line(&mut oa, "A"), line(&mut ob, "B")];
    for i in 0..90 {
        oa.step().unwrap();
        want.push(line(&mut oa, "A"));
        ob.step().unwrap();
        want.push(line(&mut ob, "B"));
        if i % 3 == 0 {
            oa.step().unwrap();
            want.push(line(&mut oa, "A"));
        }
    }
    let got: Vec<&str> = text.lines().collect();
    assert_eq!(got.len(), want.len());
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        assert_eq!(g, w, "report {i}");
    }
    let (a, b2): (Vec<&&str>, Vec<&&str>) = got.iter().partition(|l| l.starts_with('A'));
    assert_ne!(a.last(), b2.last(), "two seeds make two different runs");
}

/// Whether an assembly line opens or names a section a writable global lives in. A `const` table that
/// holds pointers (the tables here do: function pointers and text) sits in the const data section the
/// loader fixes up (`__DATA,__const`, `.data.rel.ro`), which nothing writes at run time.
fn writable_section(l: &str) -> bool {
    if l.starts_with(".comm") || l.starts_with(".lcomm") || l.starts_with(".zerofill") || l.starts_with(".bss") {
        return true;
    }
    let Some(rest) = l.strip_prefix(".section") else {
        return l == ".data" || l.starts_with(".data ");
    };
    let sect = rest.split_whitespace().collect::<String>().to_ascii_lowercase();
    if sect.starts_with("__data,__const") || sect.starts_with(".data.rel.ro") {
        return false;
    }
    sect.starts_with("__data,")
        || sect.starts_with(".data")
        || sect.starts_with(".bss")
        || sect.starts_with(".tdata")
        || sect.starts_with(".tbss")
}

#[test]
fn the_generated_c_has_no_writable_file_scope_object() {
    let Some((name, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    for mut fix in [voice(), epidemic()] {
        let b = build(&mut fix);
        let dir = b.dir.to_str().expect("utf-8");
        let asm = b.dir.join("unit.s");
        let src = b.dir.join(format!("{}.c", b.prefix));
        compile(&exe, &[&src], &asm, &["-O1", "-S", "-I", dir]).unwrap_or_else(|e| panic!("{name}: {e}"));
        for line in std::fs::read_to_string(&asm).unwrap().lines() {
            let l = line.trim();
            assert!(
                !writable_section(l),
                "{}: a writable object in the generated C: {l}",
                fix.name
            );
        }
        // and at the source: every file-scope object is `const` (a function has a parenthesis)
        for l in b.s.c.lines() {
            let object = (l.starts_with("static ")
                || l.starts_with("uint8_t ")
                || l.starts_with("int ")
                || l.starts_with("double "))
                && !l.contains('(')
                && (l.contains('=') || l.ends_with(';'));
            assert!(
                !object || l.contains("const"),
                "{}: a mutable file-scope object: {l}",
                fix.name
            );
        }
    }
}

#[test]
fn the_run_object_fits_the_headers_estimate() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = voice();
    let b = build(&mut fix);
    let p = &b.prefix;
    let main = format!(
        "#define WB_TEST_HOOKS 1\n#include \"{p}.c\"\n#include <stdio.h>\nint main(void) {{ printf(\"%zu\\n\", {p}_test_run_bytes()); return 0; }}\n"
    );
    let bin = compile_driver(&b, &main, &exe, &["-O1"]);
    let out = Command::new(bin).output().expect("runs");
    let bytes: u64 = String::from_utf8(out.stdout).unwrap().trim().parse().unwrap();
    eprintln!("the run object is {bytes} bytes");
    assert!(bytes + 16 <= b.s.header.memory.run_object, "{bytes}");
}

/// What the readers give: the epidemic's state read through the generated accessors equals the
/// interpreter's values.
#[test]
fn the_state_and_its_handles_read_back_through_the_generated_accessors() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = epidemic();
    let b = build(&mut fix);
    let p = &b.prefix;
    let main = format!(
        r#"
#include "{p}.c"
#include <stdio.h>
#include <stdlib.h>
int main(void) {{
  size_t size = (size_t)1 << 22;
  unsigned char *buf = malloc(size);
  {p}_run *run = NULL;
  {p}_State s; {p}_Outbreak b; uint32_t i, n;
  if ({p}_open(buf, size, NULL, NULL, &run)) return 1;
  s = {p}_state(run); b = {p}_builder(run);
  n = {p}_list_f64_count(run, s.healthy);
  printf("%d %.17g %.17g %d %d\n", b.people, b.spread, b.recovery, b.sick, b.days);
  printf("%u %.17g %.17g %.17g\n", n, s.peakDay, s.peakSick, s.finalRecovered);
  for (i = 0; i < n; i++) printf("%.17g %.17g %.17g\n", {p}_list_f64_at(run, s.healthy, i), {p}_list_f64_at(run, s.ill, i), {p}_list_f64_at(run, s.recovered, i));
  printf("%.17g\n", {p}_list_f64_at(run, s.healthy, n));
  {p}_close(run);
  /* after close every read answers zero */
  printf("%u\n", {p}_list_f64_count(run, s.healthy));
  free(buf);
  return 0;
}}
"#
    );
    let (exe, flags) = (exe, ["-O1", "-fsanitize=address,undefined"]);
    let bin = compile_driver(&b, &main, &exe, &flags);
    let out = run_driver_plain(&bin);
    let (sess, _) = fix.open();
    let state = sess.state().expect("state");
    let Val::Record(ref r) = state else { panic!("record") };
    let list = |i: usize| -> Vec<f64> {
        match &r.fields[i] {
            Val::List(xs) => xs.iter().map(|v| v.as_f64()).collect(),
            v => panic!("{v:?}"),
        }
    };
    let (h, ill, rec) = (list(0), list(1), list(2));
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "10000 0.29999999999999999 0.10000000000000001 10 160");
    let head: Vec<&str> = lines[1].split(' ').collect();
    assert_eq!(head[0].parse::<usize>().unwrap(), h.len());
    for (i, l) in lines[2..2 + h.len()].iter().enumerate() {
        let got: Vec<f64> = l.split(' ').map(|x| x.parse().unwrap()).collect();
        assert_eq!(got, vec![h[i], ill[i], rec[i]], "day {i}");
    }
    assert_eq!(lines[2 + h.len()], "0", "an index past the end reads zero");
    assert_eq!(lines[3 + h.len()], "0", "a closed run reads zero");
}

fn run_driver_plain(bin: &Path) -> String {
    let out = Command::new(bin).output().expect("runs");
    assert!(
        out.status.success(),
        "{:?}: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("utf-8")
}

/// The kinds source without its held `Param` (a held param is read through the param table, which the
/// ports leaf owns), and a step that fills a set, a map, names and lists.
fn kinds_without_param() -> Fixture {
    let src = crate::fixtures::KINDS
        .replace("let boost = param(10, in: 0...100)\n", "")
        .replace("  held: Param<int>,\n", "")
        .replace("held: boost, ", "")
        .replace("gain {st.held.value}", "gain {st.osc.level:.1}")
        .replace(
            "    st.n += 1\n",
            "    st.n += 1\n    st.seen.insert(st.n)\n    st.counts[\"a{st.n}\"] = st.n\n    st.names.push(\"n{st.n}\")\n    st.grid.push([f64(st.n), 2.0])\n    st.by[Mode.low] = [\"x\", \"y\"]\n",
        );
    Fixture::source("kinds2", &src)
}

#[test]
fn every_kind_of_value_reads_back_through_the_generated_accessors() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = kinds_without_param();
    let b = build(&mut fix);
    let main = r#"
#include "b.c"
#include <stdio.h>
#include <stdlib.h>
static void show(const b_run *run, b_String s) { wb_text t = b_String_text(run, s); printf("%.*s", (int)t.len, t.utf8); }
int main(void) {
  size_t size = (size_t)1 << 22;
  unsigned char *buf = malloc(size);
  b_run *run = NULL;
  uint32_t i, n;
  b_State s; b_Tree tr, l, r; b_Key_value kv; int32_t v; b_list_String ls; b_list_f64 row; b_B bb;
  if (b_open(buf, size, NULL, NULL, &run)) return 1;
  if (b_step(run) || b_step(run)) return 2;
  s = b_state(run);
  printf("n=%d level=%.1f gain=%.1f\n", s.n, s.osc.level, s.gain);
  tr = b_ref_Tree_get(run, s.tree);
  l = b_ref_Tree_get(run, tr.node.l);
  r = b_ref_Tree_get(run, tr.node.r);
  printf("tree %d %d %d\n", tr.is == b_Tree_node, l.leaf.n, r.leaf.n);
  printf("seen %u %d %d %d %d\n", b_set_int_count(run, s.seen), b_set_int_has(run, s.seen, 1), b_set_int_has(run, s.seen, 2), b_set_int_has(run, s.seen, 3), b_set_int_at(run, s.seen, 5));
  v = 0;
  printf("counts %u %d %d %d\n", b_map_String_int_count(run, s.counts), b_map_String_int_get(run, s.counts, "a2", &v), v, b_map_String_int_get(run, s.counts, "zz", &v));
  printf("pos %.1f %.1f %.1f posf %.1f %.1f\n", s.pos.x, s.pos.y, s.pos.z, (double)s.posf.x, (double)s.posf.y);
  printf("pair %d ", s.pair._0); show(run, s.pair._1); printf("\n");
  printf("maybe %d\n", s.maybe.has);
  printf("raw %u %d %d %d\n", b_Bytes_count(run, s.raw), b_Bytes_data(run, s.raw)[0], b_Bytes_data(run, s.raw)[1], b_Bytes_data(run, s.raw)[2]);
  ls = s.names;
  printf("names %u ", b_list_String_count(run, ls)); show(run, b_list_String_at(run, ls, 0)); printf(" "); show(run, b_list_String_at(run, ls, 1)); printf("\n");
  printf("cur "); show(run, s.cur); printf("\n");
  printf("table %u", b_map_String_Key_value_count(run, s.table));
  for (i = 0; i < 2; i++) {
    kv = b_map_String_Key_value_value(run, s.table, i);
    printf(" "); show(run, b_map_String_Key_value_key(run, s.table, i));
    printf(":%d:", kv.is);
    if (kv.is == b_Key_value_float) printf("%g", kv.float_); else printf("%d", kv.int_);
  }
  printf("\n");
  printf("tget %d %d %d\n", b_map_String_Key_value_get(run, s.table, "count", &kv), kv.is, kv.int_);
  printf("blob %d %u\n", s.blob.has, b_list_Blob_count(run, s.blobs));
  printf("c %u mode %d scalars %u %d %d %.1f %d\n", s.c, s.mode, s.small, s.short_, s.ranged, s.rf, s.flag);
  printf("opts %u\n", b_list_opt_int_count(run, s.opts));
  n = b_list_list_f64_count(run, s.grid);
  row = b_list_list_f64_at(run, s.grid, 0);
  printf("grid %u %u %.1f %.1f %.1f\n", n, b_list_f64_count(run, row), b_list_f64_at(run, row, 0), b_list_f64_at(run, row, 1), b_list_f64_at(run, b_list_list_f64_at(run, s.grid, 1), 0));
  ls = b_list_String_at(run, ls, 0).at_ ? ls : ls;
  {
    b_list_String got;
    printf("by %u %d ", b_map_Mode_list_String_count(run, s.by), b_map_Mode_list_String_key(run, s.by, 0) == b_Mode_low);
    got = b_map_Mode_list_String_value(run, s.by, 0);
    printf("%u ", b_list_String_count(run, got)); show(run, b_list_String_at(run, got, 0)); printf(" "); show(run, b_list_String_at(run, got, 1));
    printf(" %d\n", b_map_Mode_list_String_get(run, s.by, b_Mode_low, &got));
  }
  bb = b_builder(run);
  printf("builder %d %u ", bb.x, b_map_String_f64_count(run, bb.voice)); show(run, b_map_String_f64_key(run, bb.voice, 1)); printf(" %.1f\n", b_map_String_f64_value(run, bb.voice, 1));
  b_close(run);
  free(buf);
  return 0;
}
"#;
    let bin = compile_driver(&b, main, &exe, &["-O1", "-fsanitize=address,undefined"]);
    let out = run_driver_plain(&bin);
    let want = "n=2 level=2.5 gain=2.5
tree 1 2 1
seen 2 1 1 0 0
counts 2 1 2 0
pos 0.0 1.0 2.0 posf 0.0 1.0
pair 1 a
maybe 0
raw 3 1 2 3
names 2 n1 n2
cur lead
table 2 gain:1:0.5 count:0:3
tget 1 0 3
blob 0 0
c 120 mode 0 scalars 0 0 0 0.5 0
opts 0
grid 2 2 1.0 2.0 2.0
by 1 1 2 x y 1
builder 0 2 pad 2.0
";
    assert_eq!(out, want);
}

/// Every Program of the corpus and the examples is either refused by name (a port, a clock or a form
/// the later leaves own) or its C compiles warning-free and runs under the sanitizers: open, text and
/// close, and a step when it has one.
#[test]
fn the_corpus_exports_or_is_refused_by_name_and_runs_clean_under_the_sanitizers() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fixtures = Fixture::corpus();
    for (dir, entry) in [
        ("epidemic", "epidemic.bench"),
        ("csv-explorer", "program.bench"),
        ("habit-tracker", "habits.bench"),
        ("fm-synth", "fm-synth.bench"),
        ("lens-bench", "lens-bench.bench"),
        ("data-desk", "roastery.bench"),
        ("grotesk", "grotesk.bench"),
        ("reaction-diffusion", "reaction.bench"),
    ] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples")
            .join(dir)
            .join(entry);
        // A silent skip lets a renamed example vanish from the sweep: the path must exist.
        assert!(path.exists(), "the sweep names {} but it is not there", path.display());
        fixtures.push(Fixture::example(dir, entry));
    }
    let (mut exported, mut refused) = (Vec::new(), Vec::new());
    for mut fix in fixtures {
        for name in fix.eval.programs() {
            let label = format!("{}:{name}", fix.name);
            match session(fix.ck, &mut fix.eval, &name, Budgets::Keep) {
                Err(e) => refused.push(format!("{label}: {e}")),
                Ok(s) => {
                    let dir = scratch("corpus");
                    let put = |n: &str, t: &str| std::fs::write(dir.join(n), t).expect("write");
                    let p = s.header.prefix.clone();
                    put("wb.h", WB_H);
                    put(&format!("{p}.h"), &s.header.text);
                    put(&format!("{p}.c"), &s.c);
                    put("bench_math.h", bench_c::MATH_H);
                    put("bench_math.c", bench_c::MATH_C);
                    let has = |f: &str| s.header.protos.iter().any(|x| x.name == format!("{p}_{f}"));
                    let main = format!(
                        "#include \"{p}.h\"\n#include <stdio.h>\n#include <stdlib.h>\nint main(void) {{\n  size_t size = (size_t)1 << 26;\n  unsigned char *buf = malloc(size);\n  {p}_run *run = NULL;\n  wb_text t;\n  wb_status s = {p}_open(buf, size, NULL, NULL, &run);\n  (void)t;\n  printf(\"open %d\\n\", s);\n  if (s == WB_OK) {{\n    {step}{text}\n  }}\n  if (run) {p}_close(run);\n  free(buf);\n  return 0;\n}}\n",
                        step = if has("step") {
                            // a Program that reads the wall clock takes it as the step's argument
                            let wall = s
                                .header
                                .protos
                                .iter()
                                .any(|x| x.name == format!("{p}_step") && x.params.len() > 1);
                            let arg = if wall { ", now" } else { "" };
                            let now = if wall {
                                "wb_WallTime now = {1767268800000ll, 0};"
                            } else {
                                ""
                            };
                            format!("{now} {p}_step(run{arg}); {p}_step(run{arg});")
                        } else {
                            String::new()
                        },
                        text = if has("text") {
                            format!("{p}_text(run, &t);")
                        } else {
                            String::new()
                        },
                    );
                    put("main.c", &main);
                    let unit = dir.join(format!("{p}.c"));
                    let mainc = dir.join("main.c");
                    let dir_s = dir.to_str().expect("utf-8");
                    let math = dir.join("bench_math.c");
                    let mut srcs: Vec<&Path> = vec![&mainc, &unit];
                    if !s.math.is_empty() {
                        srcs.push(&math);
                    }
                    // The sanitizers' compiles are the sweep's cost: -O0 builds carry the same
                    // ASan/UBSan checks about three times faster than -O1 (measured 2026-12-12: the
                    // notes unit, 1.26 s at -O1 against 0.36 s at -O0), and the suite keeps the -O1
                    // sanitizer level where it runs the bounds tests and the host rigs.
                    let flags = [
                        "-O0",
                        "-I",
                        dir_s,
                        "-fsanitize=address,undefined",
                        "-fno-sanitize-recover=undefined",
                        "-lm",
                    ];
                    // The build is shared, so a Program the corpus meets twice (habit-tracker is in
                    // both the corpus and the examples list) compiles once.
                    let mut texts = vec![main.clone(), s.c.clone(), s.header.text.clone(), WB_H.to_string()];
                    texts.push(std::fs::read_to_string(c_dir().join("hash.c")).expect("hash.c reads"));
                    if !s.math.is_empty() {
                        texts.push(bench_c::MATH_C.to_string());
                        texts.push(bench_c::MATH_H.to_string());
                    }
                    let refs: Vec<&str> = texts.iter().map(|x| x.as_str()).collect();
                    let key = crate::cc::build_key(&exe, &flags, &refs);
                    let bin = crate::cc::compile_shared(&key, &exe, &srcs, &flags)
                        .unwrap_or_else(|e| panic!("{label}: does not compile:\n{e}"));
                    let out = Command::new(&bin).output().expect("runs");
                    assert!(
                        out.status.success(),
                        "{label}: {:?}: {}",
                        out.status,
                        String::from_utf8_lossy(&out.stderr)
                    );
                    let text = String::from_utf8_lossy(&out.stdout).to_string();
                    assert!(text.starts_with("open 0"), "{label}: opens: {text}");
                    exported.push(label);
                }
            }
        }
    }
    eprintln!("exported: {exported:?}\nrefused:\n{}", refused.join("\n"));
    assert!(exported.len() >= 2, "{exported:?}");
    for leg in ["data-sonnet", "data-haiku"] {
        let label = format!("{leg}:sales");
        assert!(
            exported.contains(&label),
            "{label} exports (its builder's function-valued field is left out of the C record): {exported:?}"
        );
    }
    // data-desk's roastery is refused, not skipped: its `act` port holds `Col?`, which has no C form
    // (parity.rs's REFUSED lists the same reason).
    assert!(
        refused
            .iter()
            .any(|r| r.contains("data-desk:roastery") && r.contains("port `act` holds `Col?`")),
        "data-desk:roastery is refused for its `act` port: {refused:?}"
    );
    for r in &refused {
        assert!(
            r.contains("ports leaf")
                || r.contains("host leaf")
                || r.contains("one input for each declared name")
                || r.contains("builder has no descriptor")
                || r.contains("has no C form")
                || r.contains("refused by name")
                || r.contains("Decode")
                || r.contains("no init")
                || r.contains("blobs")
                || r.contains("Param")
                || r.contains("does not lower")
                || r.contains("composition")
                || r.contains("audio")
                || r.contains("cannot give as plain arguments"),
            "refused for a reason that is not a named one: {r}"
        );
    }
}

/// The data legs: the Program's builder holds a function value (the pipelines' steps), which has no
/// C form, so the builder record leaves that field out and names it. The run still opens and steps,
/// and `<p>_builder` reads the fields the record has: the counts are the builder's own.
#[test]
fn the_data_legs_export_and_read_their_builder() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    for (leg, reads, want) in [
        (
            "data-sonnet",
            "  sales_Analysis b = sales_builder(run);\n\
             printf(\"source %u\\n\", sales_map_String_Source_count(run, b.source));\n\
             printf(\"chart %u\\n\", sales_map_String_Chart_count(run, b.chart));\n",
            "source 1\nchart 1\nstep idle 1\n",
        ),
        (
            "data-haiku",
            "  sales_Analysis b = sales_builder(run);\n\
             printf(\"numberColumn %u\\n\", sales_list_String_count(run, b.numberColumn));\n\
             printf(\"textColumn %u\\n\", sales_list_String_count(run, b.textColumn));\n\
             printf(\"flagColumn %u\\n\", sales_list_String_count(run, b.flagColumn));\n\
             printf(\"source %u\\n\", sales_map_String_SourceSpec_count(run, b.source));\n\
             printf(\"chart %u\\n\", sales_map_String_ChartSpec_count(run, b.chart));\n",
            "numberColumn 2\ntextColumn 2\nflagColumn 1\nsource 1\nchart 1\nstep idle 1\n",
        ),
    ] {
        let mut fix = Fixture::leg(leg);
        let s = session(fix.ck, &mut fix.eval, "sales", Budgets::Keep).unwrap_or_else(|e| panic!("{leg}: {e}"));
        let p = s.header.prefix.clone();
        assert!(
            s.header.text.contains("Left out, with no C form: table"),
            "{leg}: the header names the field the record leaves out"
        );
        let dir = scratch(&format!("data-{leg}"));
        let put = |n: &str, t: &str| std::fs::write(dir.join(n), t).expect("write");
        put("wb.h", WB_H);
        put(&format!("{p}.h"), &s.header.text);
        put(&format!("{p}.c"), &s.c);
        put("bench_math.h", bench_c::MATH_H);
        put("bench_math.c", bench_c::MATH_C);
        let main = format!(
            "#include \"{p}.h\"\n#include <stdio.h>\n#include <stdlib.h>\nint main(void) {{\n  size_t size = (size_t)1 << 26;\n  unsigned char *buf = malloc(size);\n  {p}_run *run = NULL;\n  wb_status s = {p}_open(buf, size, NULL, NULL, &run);\n  if (s != WB_OK) {{ printf(\"open %d\\n\", s); return 1; }}\n{reads}  wb_status s2 = {p}_step(run);\n  printf(\"step idle %d\\n\", s2 == WB_IDLE);\n  if (run) {p}_close(run);\n  free(buf);\n  return 0;\n}}\n"
        );
        put("main.c", &main);
        let bin = dir.join("data");
        let dir_s = dir.to_str().expect("utf-8");
        let mainc = dir.join("main.c");
        let unit = dir.join(format!("{p}.c"));
        let math = dir.join("bench_math.c");
        let mut srcs: Vec<&Path> = vec![&mainc, &unit];
        if !s.math.is_empty() {
            srcs.push(&math);
        }
        compile(&exe, &srcs, &bin, &["-O1", "-I", dir_s, "-lm"])
            .unwrap_or_else(|e| panic!("{leg}: does not compile:\n{e}"));
        let out = Command::new(&bin).output().expect("runs");
        assert!(
            out.status.success(),
            "{leg}: {:?}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        assert_eq!(text, want, "{leg}");
    }
}

/// `open` runs `init`, so a trap there is `open`'s answer, and `*run` is still set so `trap` and
/// `close` work; the buffer running out is the language's `memory` trap, a status and not an abort.
const BADINIT: &str = r#"
pub builder Bad { n: int = 1 }
record State { got: int = 0 }
pub language Bad {
  fn init(p: Bad) -> State {
    let xs = [1, 2, 3]
    return State(got: xs[p.n + 9])
  }
}
pub let bad = Bad()
"#;

const GROW: &str = r#"
pub builder Grow { n: int = 1000 }
record State { xs: [String] = [], at: int = 0 }
pub language Grow {
  fn clock(p: Grow) -> Clock { return .tick(seconds: 1) }
  fn init(p: Grow) -> State { return State() }
  fn step(st: inout State, p: Grow, t: Time) {
    st.xs.push("a string of some length number {st.at} ........................................")
    st.at += 1
  }
}
pub let grow = Grow()
"#;

#[test]
fn a_trap_in_init_is_opens_answer_and_the_run_is_still_there_to_ask_and_close() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = Fixture::source("badinit", BADINIT);
    let b = build_with(&mut fix, None);
    let p = &b.prefix;
    let main = format!(
        r#"
#include "{p}.c"
#include <stdio.h>
#include <stdlib.h>
int main(void) {{
  size_t size = (size_t)1 << 20;
  unsigned char *buf = malloc(size);
  {p}_run *run = NULL;
  wb_status s = {p}_open(buf, size, NULL, NULL, &run);
  wb_trap t;
  printf("open %d\n", s);
  if (run) {{
    t = {p}_trap(run);
    printf("trap %d %s %s %u %u %s\n", (int)t.kind, t.name, t.file, t.line, t.column, t.function);
    printf("close %d\n", {p}_close(run));
  }}
  free(buf);
  return 0;
}}
"#
    );
    let bin = compile_driver(&b, &main, &exe, &["-O1", "-DBOUNDS", "-fsanitize=address,undefined"]);
    let out = run_driver(&bin, 0, 0, 1 << 20);
    let file = fix.ck.file(bench_check::FileId(0));
    let (line, text) = file
        .text
        .lines()
        .enumerate()
        .find(|(_, l)| l.contains("xs[p.n + 9]"))
        .expect("the line");
    let col = text.find("xs[p.n + 9]").expect("column") + 1;
    assert!(out.starts_with("open 2\n"), "WB_TRAPPED: {out}");
    // a hook of a `language` block has no function name of its own, as the interpreter's trap says
    let want = format!("trap 1 index {} {} {col} \n", file.path, line + 1);
    assert!(out.contains(&want), "want `{want}` in {out}");
    assert!(out.contains("close 0\n"), "{out}");
}

#[test]
fn running_out_of_the_buffer_is_the_memory_trap_and_not_an_abort() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let mut fix = Fixture::source("grow", GROW);
    let b = build(&mut fix);
    let min = b.s.header.memory_min as usize;
    let main = driver_main(&b, true, false);
    let bin = compile_driver(&b, &main, &exe, &["-O1", "-DBOUNDS", "-fsanitize=address,undefined"]);
    let out = run_driver(&bin, 500, 0, min + 4096);
    assert!(out.contains("step 2\n"), "a step ends in WB_TRAPPED: {out}");
    assert!(
        out.contains("trap 12 memory "),
        "kind 12 is the language's memory trap: {out}"
    );
    assert!(out.contains("close 0\n"), "{out}");
}
