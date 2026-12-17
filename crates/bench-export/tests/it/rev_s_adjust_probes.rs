//! Review probes (leaf FFx2k5, s-rev) over `<p>_adjust_<control>`: the C run against `wb-run`'s run of the same
//! `target` entries, on the clocks the authors' tests do not reach (tick, stepless tick).

use crate::cc::compilers;
use crate::fixtures::Fixture;
use crate::record::{SAN, read, replays};
use crate::session::{build, compile_driver};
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
  size_t size = (size_t)1 << 24;
  void *buf = malloc(size);
  FILE *rec = argc > 1 ? fopen(argv[1], "wb") : NULL;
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

fn drive(fix: &mut Fixture, body: &str) -> Option<(String, RunRecord)> {
    let (_, exe) = compilers().into_iter().next()?;
    let b = build(fix);
    let main = COMMON.replace("@BODY@", body).replace("@P@", &b.prefix);
    let mut flags = SAN.to_vec();
    flags.push("-DWB_TEST_HOOKS");
    let bin = compile_driver(&b, &main, &exe, &flags);
    let record = b.dir.join("record.json");
    let out = Command::new(bin).arg(&record).output().expect("runs");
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

fn inputs(rec: &RunRecord) -> String {
    canonical(&rec.log.to_json())
}

/// What `wb-run` records with `targets` (stamp in ms, name, JSON) played to `until` ms.
fn oracle(fix: &Fixture, name: &str, targets: &[(i64, &str, &str)], until: i64) -> RunRecord {
    let mut run = Run::start(fix.ck, name, RunOptions::default()).expect("a run");
    for (t, n, v) in targets {
        run.input(Input::target(ms(*t), n, parse(v).expect("json")))
            .unwrap_or_else(|e| panic!("{n}: {e:?}"));
    }
    run.run_until(ms(until)).expect("runs");
    run.record()
}

/// The instants, and each hash the C record kept (it keeps them sparsely) against wb-run's.
fn same_hashes(got: &RunRecord, want: &RunRecord) {
    let t = |r: &RunRecord| r.hashes.iter().map(|h| h.t.text()).collect::<Vec<_>>();
    assert_eq!(t(got), t(want), "the instants");
    for (g, w) in got.hashes.iter().zip(&want.hashes) {
        if let Some(h) = g.hash {
            assert_eq!(Some(h), w.hash, "the hash at {}", g.t.text());
        }
    }
}

const TICK: &str = "
use view { Node, View, el, text }
record State { total: int = 0, dts: f64 = 0.0, born: int = 0 }
pub builder Tk { k: int in 0...99 = 1 }
pub language Tk {
  fn clock(p: Tk) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: Tk) -> State { return State(born: p.k) }
  fn step(st: inout State, p: Tk, t: Time) {
    st.total += p.k
    st.dts += t.dt
  }
  fn text(st: State, p: Tk) -> String { return \"{st.total} {st.dts:.3} {st.born}\" }
}
pub ui Tk {
  fn face(st: State, p: Tk, v: View) -> Node { return el(.div, .(), [text(\"\")]) }
  control k = .number(to: (p) => p.k)
}
pub let tk = Tk()
";

/// A tick Program: the state stands, the step at the instant reads the new builder, and the record is wb-run's.
#[test]
fn a_tick_program_takes_an_adjust_as_wb_run_does() {
    let mut fix = Fixture::source("tk", TICK);
    fix.program = "tk".to_string();
    let body = r#"
  S(tk_step(run));
  S(tk_step(run));
  S(tk_adjust_k(run, 5));
  S(tk_step(run));
  S(tk_step(run));
  show(run, "end");
"#;
    let Some((out, rec)) = drive(&mut fix, body) else {
        return;
    };
    // wb-run: steps at 0, 250, 500, 750 ms; the adjust is taken by the third step (500 ms)
    let want = oracle(&fix, "tk", &[(500, "k", "5")], 750);
    assert_eq!(inputs(&rec), inputs(&want), "{out}");
    same_hashes(&rec, &want);
    replays(&fix, &rec);
}

const BARE: &str = "
use view { Node, View, el, text }
record State { born: int = 0 }
pub builder Bare { k: int in 0...99 = 1 }
pub language Bare {
  fn clock(p: Bare) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: Bare) -> State { return State(born: p.k) }
  fn text(st: State, p: Bare) -> String { return \"{st.born} {p.k}\" }
}
pub ui Bare {
  fn face(st: State, p: Bare, v: View) -> Node { return el(.div, .(), [text(\"\")]) }
  control k = .number(to: (p) => p.k)
}
pub let bare = Bare()
";

/// A tick Program with no step hook: an adjust still reaches an instant, and the run is wb-run's.
///
/// The state stands at an adjust (born 1, text `1 5`): the clock's class is the declared one, not demand. A grid
/// instant that takes no adjust is none, as wb-run makes none for a Program with no `step`.
#[test]
fn a_stepless_tick_program_takes_an_adjust_as_wb_run_does() {
    let mut fix = Fixture::source("bare", BARE);
    fix.program = "bare".to_string();
    let body = r#"
  S(bare_step(run));
  S(bare_adjust_k(run, 5));
  S(bare_step(run));
  S(bare_step(run));
  show(run, "end");
"#;
    let Some((out, rec)) = drive(&mut fix, body) else {
        return;
    };
    replays(&fix, &rec);
    let want = oracle(&fix, "bare", &[(250, "k", "5")], 500);
    assert_eq!(inputs(&rec), inputs(&want), "{out}");
    same_hashes(&rec, &want);
    replays(&fix, &rec);
}

/// The stepless tick Program's twin on the frame clock (a frame is 1/60 s). A stepless demand Program (re-init at an
/// adjust) is covered by the parity test's `INIT_ONLY` list.
#[test]
fn a_stepless_frame_program_takes_an_adjust_as_wb_run_does() {
    let mut fix = Fixture::source("bare", &BARE.replace(".tick(seconds: 0.25)", ".frame"));
    fix.program = "bare".to_string();
    let body = r#"
  S(bare_step(run));
  S(bare_adjust_k(run, 5));
  S(bare_step(run));
  S(bare_step(run));
  show(run, "end");
"#;
    let Some((out, rec)) = drive(&mut fix, body) else {
        return;
    };
    let frame = Seconds::new(1, 60).expect("a time");
    let mut run = Run::start(fix.ck, "bare", RunOptions::default()).expect("a run");
    run.input(Input::target(frame, "k", parse("5").expect("json")))
        .expect("a target");
    run.run_until(Seconds::new(2, 60).expect("a time")).expect("runs");
    let want = run.record();
    assert_eq!(inputs(&rec), inputs(&want), "{out}");
    same_hashes(&rec, &want);
    replays(&fix, &rec);
}

const SHARED: &str = "
use view { Node, View, el, text }
record Look { zoom: f64 in 1.0...8.0 = 2.0, tag: String = \"x\" }
record State { n: int = 0 }
let SHARED_LOOK: Look = Look(zoom: 3.0, tag: \"shared\")
let SHARED_TITLE: String = \"shared title\"
pub builder Sh { look: Look = Look(), title: String = \"t\" }
pub language Sh {
  fn init(p: Sh) -> State { return State() }
  fn step(st: inout State, p: Sh) { st.n += 1 }
  fn text(st: State, p: Sh) -> String {
    return \"{p.look.zoom:.1} {p.look.tag} {p.title} const {SHARED_LOOK.zoom:.1} {SHARED_LOOK.tag} {SHARED_TITLE}\"
  }
}
pub ui Sh {
  fn face(st: State, p: Sh, v: View) -> Node { return el(.div, .(), [text(\"\")]) }
  control zoom = .number(to: (p) => p.look.zoom)
  control tag = .text(max: 40, to: (p) => p.look.tag)
  control title = .text(max: 40, to: (p) => p.title)
}
pub let sh = Sh().title(SHARED_TITLE)
";

/// A builder field built from a shared constant: an adjust writes a copy, never the constant, so a later read of
/// the constant still shows what it was (wb-run's answer).
#[test]
fn an_adjust_never_writes_a_shared_constant_in_place() {
    let mut fix = Fixture::source("sh", SHARED);
    fix.program = "sh".to_string();
    let body = r#"
  S(sh_step(run));
  S(sh_adjust_zoom(run, 5.0));
  S(sh_adjust_tag(run, "changed"));
  S(sh_adjust_title(run, "new title"));
  S(sh_step(run));
  S(sh_step(run));
  show(run, "end");
"#;
    let Some((out, rec)) = drive(&mut fix, body) else {
        return;
    };
    assert!(
        out.contains("end text 5.0 changed new title const 3.0 shared shared title"),
        "{out}"
    );
    let want = oracle(
        &fix,
        "sh",
        &[
            (1, "look.zoom", "5.0"),
            (1, "look.tag", "\"changed\""),
            (1, "title", "\"new title\""),
        ],
        4,
    );
    assert_eq!(inputs(&rec), inputs(&want), "{out}");
    same_hashes(&rec, &want);
    replays(&fix, &rec);
}
