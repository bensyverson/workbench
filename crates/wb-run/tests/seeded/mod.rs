//! The seeded scenario a native test and the wasm example (`examples/wasm_replay.rs`) both run:
//! a ticking Program that draws from its `Rng` every step, takes union events, a value input and a
//! param, and does float math, run to 4 s and replayed. Its text is the record's hashes and the
//! replay's verdict; `tests/golden/seeded.txt` pins it, so the same text from the wasm build shows
//! the replay gives the same hashes natively and in wasm.

use bench_check::{MemorySources, check};
use wb_run::{CompilerRef, EngineKind, Input, Run, RunOptions, Seconds, hex, replay};

pub const SOURCE: &str = r#"bench 1
union Kick { push(force: f64), stop }

pub builder Walker {
  start: f64 = 0.0,
  rate: f64 = 0.125,
}

record State {
  out x: f64,
  v: f64 = 0.0,
  draws: int = 0,
  path: [f64] = [f64](),
}

let friction = param(0.5, in: 0.0...1.0)

pub language Walker {
  fn clock(p: Walker) -> Clock { return .tick(seconds: p.rate) }
  fn init(p: Walker) -> State { return State(x: p.start) }
  fn step(st: inout State, p: Walker, kicks: [Kick max 2], wind: f64 = 0.0, t: Time, rng: inout Rng) {
    for k in kicks {
      match k {
        .push(force) => { st.v += force }
        .stop => { st.v = 0.0 }
      }
    }
    let jitter = rng.next() - 0.5
    st.draws += 1
    st.v = st.v * (1.0 - friction.value * t.dt) + wind * t.dt + jitter * 0.01
    st.x += st.v * t.dt + sin(t.now) * 0.001
    st.path.push(st.x)
  }
  fn text(st: State, p: Walker) -> String { return "x {st.x:.6} after {st.draws} draws" }
}

pub let walker = Walker().start(1.0)
"#;

fn s(n: i64, d: i64) -> Seconds {
    Seconds::new(n, d).unwrap_or(Seconds::ZERO)
}

fn json(text: &str) -> wb_base::Value {
    wb_base::parse(text).unwrap_or(wb_base::Value::Null)
}

/// The scenario's inputs: pushes, a value input, a param and a stop.
pub fn inputs() -> Vec<Input> {
    vec![
        Input::event(s(1, 3), "push", json(r#"{"force": 1.5}"#)),
        Input::event(s(1, 3), "push", json(r#"{"force": -0.25}"#)),
        Input::event(s(1, 3), "push", json(r#"{"force": 0.75}"#)),
        Input::value(s(1, 1), "wind", json("0.2")),
        Input::param(s(2, 1), "friction", json("0.9")),
        Input::event(s(5, 2), "stop", json("null")),
        Input::event(s(3, 1), "push", json(r#"{"force": 2}"#)),
    ]
}

/// The scenario's text on bench-eval.
#[allow(dead_code)]
pub fn run_text() -> String {
    run_text_on(EngineKind::Tree, None)
}

/// The scenario's text: one line per instant, `<T> <hash>`, then the text hook, then the
/// replay's verdict, with the run and the replay on `engine`. Any failure is a line saying so,
/// a build that fell back to another engine included.
pub fn run_text_on(engine: EngineKind, compiler: Option<CompilerRef<'_>>) -> String {
    run_text_with(RunOptions {
        engine,
        compiler,
        ..RunOptions::default()
    })
}

/// The scenario under `options` (the engine and what it runs on).
pub fn run_text_with(options: RunOptions<'_>) -> String {
    let engine = options.engine;
    let ck = check("main.bench", SOURCE, &MemorySources::new());
    if !ck.ok() {
        return format!("does not check: {:?}\n", ck.codes());
    }
    let mut run = match Run::start(&ck, "walker", RunOptions { seed: 2026, ..options }) {
        Ok(r) => r,
        Err(e) => return format!("does not start: {e:?}\n"),
    };
    if run.engine().used != engine {
        return format!(
            "runs on {:?}, not {engine:?}: {:?}\n",
            run.engine().used,
            run.engine().reason
        );
    }
    let inputs = inputs();
    for i in inputs {
        if let Err(e) = run.input(i) {
            return format!("input refused: {e:?}\n");
        }
    }
    if let Err(e) = run.run_until(s(4, 1)) {
        return format!("stopped: {e:?}\n");
    }
    let mut out = format!("init {}\n", hex(&run.init_hash()));
    for h in run.hashes() {
        out.push_str(&format!(
            "{} {}\n",
            h.t.text(),
            hex(&h.hash.expect("the golden run hashes every step"))
        ));
    }
    out.push_str(&run.text().unwrap_or_else(|e| format!("text: {e:?}")));
    out.push('\n');
    let record = run.record();
    let parsed = wb_base::parse(&record.to_text())
        .map_err(|e| format!("{e:?}"))
        .and_then(|j| wb_run::RunRecord::from_json(&j));
    let verdict = match parsed {
        Err(e) => format!("record does not read back: {e}"),
        Ok(r) => match replay(&ck, &r, options) {
            Ok(rp) if rp.run.engine().used != engine => format!("replayed elsewhere: {:?}", rp.run.engine()),
            Ok(rp) => match rp.diverged {
                None => "replay: same hashes".to_string(),
                Some(e) => format!("replay diverged: {e:?}"),
            },
            Err(e) => format!("replay refused: {e:?}"),
        },
    };
    out.push_str(&verdict);
    out.push('\n');
    out
}
