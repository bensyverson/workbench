//! The parity bar for hooks, written once for the native tests (`tests/it/engines.rs`) and for the
//! wasm check (`crates/bench-wasm-check`, which includes this file by path and gives the engines
//! its own compiler): a scripted run's record is the tree walker's on every other engine. The record
//! is the init hash, every rebuild's init hash, every step's instant, hash and inputs, the emitted
//! records, where it stopped, the notes, and the state and text after it; held at the default budget
//! and with each of steps, depth and cells cut one short of what a step used. Every check answers
//! `Err(why)` instead of panicking, so a wasm host can report it.
#![allow(dead_code)]

use bench_check::Checked;
use bench_rt::Budget;
use wb_run::{CompilerRef, EngineKind, Input, Run, RunError, RunOptions, Seconds, hex, replay};

/// An FM-shaped Program: a demand-clock voice manager taking key events (a list of voices, bounded,
/// notes held and released).
pub const FM_VOICES: &str = r#"
union Key { down(note: int, vel: f64), up(note: int) }
record Voice { note: int, phase: f64, env: f64, held: bool }
pub builder Mgr { }
record Voices { out active: int = 0, voices: [Voice] = [Voice](), age: int = 0 }
pub language Mgr {
  fn clock(p: Mgr) -> Clock { return .demand }
  fn init(p: Mgr) -> Voices { return Voices() }
  fn step(st: inout Voices, p: Mgr, keys: [Key max 8]) {
    st.age += 1
    for k in keys {
      match k {
        .down(note, vel) => {
          if st.voices.count < 8 {
            st.voices.push(Voice(note: note, phase: 0.0, env: vel, held: true))
          }
        }
        .up(note) => {
          var i = 0
          while i < st.voices.count {
            if st.voices[i].note == note { st.voices[i].held = false }
            i += 1
          }
        }
      }
    }
    st.active = st.voices.count
  }
  fn text(st: Voices, p: Mgr) -> String { return "{st.active} voices after {st.age}" }
}
pub let mgr = Mgr()
"#;

/// An FM-shaped tick Program: each step renders a block of samples through a two-operator chain
/// (a modulator into a carrier) into its state.
pub const FM_SYNTH: &str = r#"
pub builder Synth { ratio: f64 = 2.0, index: f64 = 1.5 }
record State { out n: int = 0, phase: f64 = 0.0, block: [f64] = [f64](), peak: f64 = 0.0 }
pub language Synth {
  fn clock(p: Synth) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Synth) -> State { return State() }
  fn step(st: inout State, p: Synth, t: Time) {
    var out = [f64]()
    var ph = st.phase
    for _ in 0..<16 {
      let mod = sin(ph * p.ratio) * p.index
      let s = sin(ph + mod)
      out.push(s)
      if s > st.peak { st.peak = s }
      ph += 0.05
    }
    st.phase = ph
    st.block = out
    st.n += 1
  }
  fn text(st: State, p: Synth) -> String { return "block {st.n} peak {st.peak:.4}" }
}
pub let synth = Synth()
"#;

pub fn s(n: i64, d: i64) -> Seconds {
    Seconds::new(n, d).unwrap_or(Seconds::ZERO)
}

fn json(text: &str) -> wb_base::Value {
    wb_base::parse(text).unwrap_or(wb_base::Value::Null)
}

pub fn ev(t: (i64, i64), case: &str, value: &str) -> Input {
    Input::event(s(t.0, t.1), case, json(value))
}

/// One scripted run: the Program, its inputs and where to run to.
pub struct Script {
    pub program: &'static str,
    pub inputs: Vec<Input>,
    pub until: (i64, i64),
}

pub fn fm_voices() -> Script {
    Script {
        program: "mgr",
        inputs: vec![
            ev((1, 4), "down", r#"{"note": 60, "vel": 0.8}"#),
            ev((1, 2), "down", r#"{"note": 64, "vel": 0.5}"#),
            ev((1, 2), "up", r#"{"note": 60}"#),
            ev((1, 1), "down", r#"{"note": 67, "vel": 1.0}"#),
            ev((3, 2), "up", r#"{"note": 64}"#),
        ],
        until: (2, 1),
    }
}

pub fn fm_synth() -> Script {
    Script {
        program: "synth",
        inputs: Vec::new(),
        until: (3, 1),
    }
}

/// The playground legs (`langplay-*`); `program` is the leg's own name for it.
pub fn playground(program: &'static str) -> Script {
    let mut inputs = vec![
        ev((1, 2), "pick", r#"{"language": "logic", "example": 2}"#),
        ev((1, 1), "select", r#"{"node": 1}"#),
        ev((3, 2), "depth", r#"{"levels": 3}"#),
        ev((2, 1), "grammar", r#"{"text": "x <- 'y'"}"#),
    ];
    for k in 1..=10 {
        inputs.push(ev((5, 2), "source", &format!(r#"{{"text": "(+ {k} 1)"}}"#)));
    }
    Script {
        program,
        inputs,
        until: (3, 1),
    }
}

/// The data legs (`data-*`).
pub fn data() -> Script {
    Script {
        program: "sales",
        inputs: vec![
            Input::param(s(1, 2), "minUnits", json("120")),
            ev((1, 1), "pick", r#"{"table": "big", "row": 4}"#),
            Input::param(s(3, 2), "minUnits", json("10")),
            ev((2, 1), "pick", r#"{"table": "monthly", "row": 3}"#),
            ev((2, 1), "pick", r#"{"table": "monthly", "row": 1}"#),
        ],
        until: (3, 1),
    }
}

/// The seeded scenario's (`tests/seeded/mod.rs`) run on a Program that draws from its `Rng`.
pub fn seeded() -> Script {
    Script {
        program: "walker",
        inputs: crate::seeded::inputs(),
        until: (4, 1),
    }
}

/// Where a script runs: the engines it is held on and the host's compiler for the wasm one.
#[derive(Clone, Copy)]
pub struct Host<'a> {
    pub others: &'a [EngineKind],
    pub compiler: Option<CompilerRef<'static>>,
    /// The C engine's backend, for a host that runs child processes.
    pub c: Option<&'static dyn bench_lir::session::Backend>,
}

impl Host<'_> {
    pub fn options(&self, engine: EngineKind, budget: Budget) -> RunOptions<'static> {
        RunOptions {
            engine,
            budget,
            compiler: self.compiler,
            c: self.c,
            ..RunOptions::default()
        }
    }
}

/// Everything a run's record and its reads give, one line each.
pub fn record_lines(run: &mut Run) -> Vec<String> {
    let mut out = vec![format!("init {}", hex(&run.init_hash()))];
    for h in run.rebuild_inits() {
        out.push(format!("rebuild init {}", hex(h)));
    }
    for h in run.hashes() {
        out.push(format!(
            "step {} {} {:?}",
            h.t.text(),
            hex(&h.hash.expect("hashed every step")),
            h.inputs
        ));
    }
    for e in run.emitted() {
        out.push(format!("emitted {} {} {:?}", e.t.text(), e.port, e.record));
    }
    out.push(format!("stopped {:?}", run.stopped()));
    out.push(format!("notes {:?}", run.notes()));
    out.push(format!("state {}", wb_base::canonical(&run.state_json())));
    out.push(format!("text {:?}", run.text()));
    out
}

/// A script's run on `engine` under `budget`: the start's refusal, or the record's lines and the
/// run. `Err` is a run that was not on the engine asked for (a fallback is a failure here).
pub type Scripted = Result<(Vec<String>, Run<'static>), RunError>;

pub fn scripted(
    host: Host,
    ck: &'static Checked,
    script: &Script,
    engine: EngineKind,
    budget: Budget,
) -> Result<Scripted, String> {
    let program = script.program;
    let mut run = match Run::start(ck, program, host.options(engine, budget)) {
        Ok(r) => r,
        Err(e) => return Ok(Err(e)),
    };
    if run.engine().used != engine {
        return Err(format!(
            "{program}: ran on {:?}, not {engine:?}: {:?}",
            run.engine().used,
            run.engine().reason
        ));
    }
    for i in &script.inputs {
        run.input(i.clone())
            .map_err(|e| format!("{program}: input refused: {e:?}"))?;
    }
    let ran = run.run_until(s(script.until.0, script.until.1));
    let mut lines = record_lines(&mut run);
    lines.push(format!("ran {ran:?}"));
    Ok(Ok((lines, run)))
}

fn lines_of(r: &Scripted) -> Result<Vec<String>, RunError> {
    match r {
        Ok((l, _)) => Ok(l.clone()),
        Err(e) => Err(e.clone()),
    }
}

/// The script on the tree and on each of `host.others` at the default budget, the tree's record
/// replayed on each, then with each of steps, depth and cells one short of the most a step used;
/// gives how many cut runs stopped in a step.
pub fn same_on_all(host: Host, ck: &'static Checked, script: &Script) -> Result<usize, String> {
    let program = script.program;
    let tree_host = Host { compiler: None, ..host };
    let full = scripted(tree_host, ck, script, EngineKind::Tree, Budget::default())?
        .map_err(|e| format!("{program}: the tree does not start: {e:?}"))?;
    for other in host.others {
        let got = scripted(host, ck, script, *other, Budget::default())?;
        if lines_of(&got) != Ok(full.0.clone()) {
            return Err(format!(
                "{program}: the record on {other:?} differs from the tree's at the default budget"
            ));
        }
        drop(got);
        let record = full.1.record();
        let rp = replay(ck, &record, host.options(*other, Budget::default()))
            .map_err(|e| format!("{program}: the tree's record does not replay on {other:?}: {e:?}"))?;
        if rp.run.engine().used != *other {
            return Err(format!(
                "{program}: the replay asked for {other:?} ran on {:?}",
                rp.run.engine()
            ));
        }
        if let Some(d) = rp.diverged {
            return Err(format!("{program}: the tree's record diverged on {other:?}: {d:?}"));
        }
    }
    let peak = full.1.peak();
    let d = Budget::default();
    // A count no step used (a step that allocates nothing) has nothing to cut.
    let cuts = [
        (peak.steps > 0).then(|| Budget {
            steps: peak.steps - 1,
            ..d
        }),
        (peak.depth > 0).then(|| Budget {
            depth: peak.depth - 1,
            ..d
        }),
        (peak.cells > 0).then(|| Budget {
            cells: peak.cells - 1,
            ..d
        }),
    ];
    let mut stopped = 0;
    for b in cuts.into_iter().flatten() {
        let tree = scripted(tree_host, ck, script, EngineKind::Tree, b)?;
        for other in host.others {
            let got = scripted(host, ck, script, *other, b)?;
            if lines_of(&tree) != lines_of(&got) {
                return Err(format!(
                    "{program}: cut to {b:?}: the record on {other:?} differs from the tree's"
                ));
            }
        }
        if let Ok((_, run)) = &tree {
            if run.stopped().is_none() {
                return Err(format!(
                    "{program}: {b:?} is one short of a step, which traps, and the run did not stop"
                ));
            }
            stopped += 1;
        }
    }
    Ok(stopped)
}

/// A Program a rebuild can land on unchanged: the text's key changes (a comment), the IR does not.
const REBUILDABLE: &str = r#"bench 1
union Edit { add(n: int), reset }
let gain = param(1, in: 0...9)
pub builder B { x: int = 0 }
record State { total: int = 0, steps: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, edits: [Edit max 2]) {
    st.steps += 1
    st.total += gain.value
    for e in edits {
      match e {
        .add(n) => { st.total += n }
        .reset => { st.total = 0 }
      }
    }
  }
}
pub let b = B()
"#;

/// A rebuild whose text is new and whose program is the same lowers to the module the run in force
/// already holds a session on: the new build must still run on `engine`, and the record is the
/// tree's. Gives the run's revision.
pub fn rebuild_of_an_unchanged_program(host: Host, engine: EngineKind) -> Result<u32, String> {
    let play = |engine: EngineKind| -> Result<(Vec<String>, u32, EngineKind), String> {
        let provider = Box::leak(Box::new(bench_check::MemorySources::new()));
        let source = wb_run::Source::new(provider, "main.bench", REBUILDABLE);
        let mut run = Run::start_source(&source, "b", host.options(engine, Budget::default()))
            .map_err(|e| format!("does not start on {engine:?}: {e:?}"))?;
        let edited = format!("{REBUILDABLE}\n// a comment: another key, the same program\n");
        for i in [
            ev((1, 4), "add", r#"{"n": 2}"#),
            Input::rebuild(s(1, 1), &edited),
            ev((3, 2), "add", r#"{"n": 3}"#),
        ] {
            run.input(i).map_err(|e| format!("input refused: {e:?}"))?;
        }
        let ran = run.run_until(s(2, 1));
        let mut lines = record_lines(&mut run);
        lines.push(format!("ran {ran:?}"));
        Ok((lines, run.revision(), run.engine().used))
    };
    let tree = play(EngineKind::Tree)?;
    let got = play(engine)?;
    if got.2 != engine {
        return Err(format!("the rebuilt run is on {:?}, not {engine:?}", got.2));
    }
    if got.1 != 2 {
        return Err(format!("the rebuild did not land: revision {}", got.1));
    }
    if got.0 != tree.0 {
        return Err(format!("the record on {engine:?} differs from the tree's"));
    }
    Ok(got.1)
}

/// A run dropped while the host holds its compiler borrowed (a panic unwinding through a host
/// call, a host that drops a run inside a compiler call) must still let go of its session: the
/// close waits for the compiler's next use. Gives the sessions left open once the compiler is used
/// again (none).
pub fn drop_under_a_borrow(
    compiler: &'static std::cell::RefCell<bench_wasm::engine::Compiler>,
    ck: &'static Checked,
    script: &Script,
) -> Result<usize, String> {
    let host = Host {
        others: &[],
        compiler: Some(CompilerRef(compiler)),
        c: None,
    };
    let before = compiler.borrow().open_sessions();
    let run = Run::start(ck, script.program, host.options(EngineKind::Wasm, Budget::default()))
        .map_err(|e| format!("does not start: {e:?}"))?;
    if run.engine().used != EngineKind::Wasm {
        return Err(format!("ran on {:?}: {:?}", run.engine().used, run.engine().reason));
    }
    if compiler.borrow().open_sessions() != before + 1 {
        return Err("the run holds no session".to_string());
    }
    let guard = compiler.borrow_mut();
    drop(run);
    drop(guard);
    // The next use of the compiler lets go of what the drop could not.
    let again = Run::start(ck, script.program, host.options(EngineKind::Wasm, Budget::default()))
        .map_err(|e| format!("does not start again: {e:?}"))?;
    drop(again);
    Ok(compiler.borrow().open_sessions() - before)
}
