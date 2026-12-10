//! The workbenches the composed run's tests play: the designed camera and the survey (bench-check's
//! fixtures over the stage 4 dogfood's packages), and `relay`, a test package made for what crosses a
//! wire (renames, sets, names, overflow, param wires). Shared by `tests/it/workbench.rs` and the wasm
//! example (`examples/wasm_replay.rs`), so both run the same scenarios.

#![allow(dead_code)]

use bench_check::{Checked, MemorySources, check};
use bench_eval::{Budget, Program};
use wb_run::{Composed, EngineKind, Input, RunOptions, Seconds, WorkbenchRun, hex, replay_workbench};

pub const LENSBENCH: &str =
    include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/lensbench/lensbench.bench");
pub const SCENE: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/scene/scene.bench");
pub const CAMERA: &str = include_str!("../../../bench-check/tests/fixtures/workbench/camera/camera.bench");
pub const SITE: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/site/site.bench");
pub const ROVER: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/rover/rover.bench");
pub const TALLY: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/tally/tally.bench");
pub const SURVEY: &str = include_str!("../../../bench-check/tests/fixtures/workbench/survey/survey.bench");

/// A part made to test what crosses a wire. `rate` 0 is a demand clock, else a tick of that many
/// seconds; each `poke` sends one `Hit` per declared tag on `sent` and `burst` counts on `made`; every
/// step sends its count and level as value outputs. What arrives is kept in the state.
pub const RELAY: &str = r#"bench 1

export name Tag

export record Poke { n: int }
export record Hit { tag: Tag, n: int }
export record Count { n: int }
export record Note { k: int, label: String }

export builder Relay {
  tag: [new Tag],
  rate: f64 = 0.0,
  burst: int = 0,
  gain: Param<f64>,
}

record State {
  out count: Count,
  out level: f64,
  steps: int = 0,
  tags: [Tag max 64] = [],
  got: [int max 64] = [],
  labels: [String max 64] = [],
  seen: Note = Note(k: 0, label: ""),
  heard: f64 = 0.0,
}

pub language Relay {
  fn clock(p: Relay) -> Clock {
    if p.rate > 0.0 {
      return .tick(seconds: p.rate)
    }
    return .demand
  }

  fn init(p: Relay) -> State {
    return State(count: Count(n: 0), level: 0.0)
  }

  fn step(st: inout State, p: Relay, poke: [Poke max 4], hits: [Hit max 8], notes: [Note max 4], note: Note = Note(k: 0, label: ""), warm: f64 = 0.0, sent: inout [Hit max 8], made: inout [Count max 4]) {
    st.steps += 1
    for k in poke {
      for tg in p.tag {
        sent.push(Hit(tag: tg, n: k.n))
      }
    }
    for i in 0 ..< p.burst {
      made.push(Count(n: st.steps * 10 + i))
    }
    for h in hits {
      st.tags.push(h.tag)
      st.got.push(h.n)
    }
    for x in notes {
      st.got.push(x.k)
      st.labels.push(x.label)
    }
    st.seen = note
    st.heard = warm
    st.count = Count(n: st.steps)
    st.level = f64(st.steps) * p.gain.value
  }

  fn text(st: State, p: Relay) -> String {
    return "{p.name}: {st.steps} steps, got {st.got.count}"
  }
}
"#;

/// A checked workbench file and its composed record.
pub struct Fixture {
    pub ck: Checked,
    pub composed: Composed,
}

pub fn fixture(sources: &MemorySources, entry: &str, workbench: &str) -> Fixture {
    let ck = check("main.bench", entry, sources);
    assert!(
        ck.ok(),
        "the fixture does not check: {:?}",
        ck.diagnostics
            .iter()
            .map(|d| format!("{} {}", d.diagnostic.code, d.diagnostic.message))
            .collect::<Vec<_>>()
    );
    let mut built = Program::build(&ck, Budget::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let c = wb_workbench::compose(&ck, &mut built.program, workbench);
    let errors: Vec<String> = c
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.severity == wb_base::Severity::Error)
        .map(|d| format!("{} {}", d.diagnostic.code, d.diagnostic.message))
        .collect();
    let composed = c
        .record
        .unwrap_or_else(|| panic!("the fixture does not compose: {errors:?}"));
    drop(built);
    Fixture { ck, composed }
}

pub fn camera() -> Fixture {
    let m = MemorySources::new()
        .with_package("lensbench", LENSBENCH)
        .with_package("scene", SCENE);
    fixture(&m, CAMERA, "camera")
}

pub fn survey() -> Fixture {
    let m = MemorySources::new()
        .with_package("site", SITE)
        .with_package("rover", ROVER)
        .with_package("tally", TALLY);
    fixture(&m, SURVEY, "survey")
}

/// A workbench `w` of `relay` parts: `lets` (after the `use` lines and a slider `gain`), then `steps`
/// after the `.part` calls.
pub fn relay(lets: &str, parts: &[&str], steps: &str) -> Fixture {
    let m = MemorySources::new().with_package("relay", RELAY);
    let parts_text: String = parts.iter().map(|p| format!("  .part({p})\n")).collect();
    let entry = format!(
        "bench 1\nuse workbench {{ Workbench }}\nuse relay {{ Relay }}\nlet gain = param(1.0, in: 0.0...100.0)\n{lets}\n\
         pub let w = Workbench()\n{parts_text}{steps}\n  .show({})\n",
        parts[0]
    );
    fixture(&m, &entry, "w")
}

pub fn s(n: i64, d: i64) -> Seconds {
    Seconds::new(n, d).unwrap_or(Seconds::ZERO)
}

pub fn json(text: &str) -> wb_base::Value {
    wb_base::parse(text).unwrap_or(wb_base::Value::Null)
}

/// The camera's scripted scenario: the object distance moved at 0, a tap at 1 s on the left shape and
/// one at 2 s on the right, run to 3 s.
pub fn camera_inputs() -> Vec<Input> {
    vec![
        Input::param(s(0, 1), "objdist", json("2000")),
        Input::event(s(1, 1), "stage.tap", json(r#"{"x": 0.2}"#)),
        Input::event(s(2, 1), "stage.tap", json(r#"{"x": 0.9}"#)),
    ]
}

/// The survey's: the rover driven north-east for six ticks (from (20, 50) to (29, 41), within reach of
/// the sample at (30, 40)), the reach slider widened, then east.
pub fn survey_inputs() -> Vec<Input> {
    let ne = r#"{"up": true, "down": false, "left": false, "right": true}"#;
    let east = r#"{"up": false, "down": false, "left": false, "right": true}"#;
    let mut out: Vec<Input> = (2..8)
        .map(|k| Input::event(s(k, 20), "scout.drive", json(ne)))
        .collect();
    out.push(Input::param(s(1, 1), "reachSlider", json("12")));
    out.extend((24..30).map(|k| Input::event(s(k, 20), "scout.drive", json(east))));
    out
}

/// A seeded run of `f` with `inputs` to `until`, as text: every instant's part hashes, each part's
/// text at the end, and the replay's verdict. The goldens pin it; the wasm build gives the same.
pub fn scenario_text(f: &Fixture, inputs: &[Input], until: Seconds, engine: EngineKind) -> String {
    let options = RunOptions {
        seed: 7,
        engine,
        ..Default::default()
    };
    let mut run = WorkbenchRun::start(&f.ck, &f.composed, options).unwrap_or_else(|e| panic!("{e:?}"));
    for i in inputs {
        run.input(i.clone()).unwrap_or_else(|e| panic!("{e:?}"));
    }
    run.run_until(until);
    // The engine asked for is the engine used: a part that fell back would pass parity as the tree.
    for p in run.part_names() {
        let used = run.part(p).expect("a part").engine();
        assert_eq!(used.used, engine, "part `{p}`: {:?}", used.reason);
    }
    let mut out = format!("workbench {}\n", f.composed.workbench);
    for (part, h) in run.init_hashes() {
        out.push_str(&format!("init {part} {}\n", hex(&h)));
    }
    for at in run.hashes() {
        for (part, h) in &at.parts {
            out.push_str(&format!(
                "@ {} {part} {}\n",
                at.t.text(),
                hex(&h.expect("the golden run hashes every step"))
            ));
        }
    }
    for p in &f.composed.parts {
        let text = run.text(&p.name).unwrap_or_else(|e| panic!("{e:?}"));
        out.push_str(&format!("text {}: {text}\n", p.name));
    }
    let record = run.record();
    let again = replay_workbench(&f.ck, &f.composed, &record, options).unwrap_or_else(|e| panic!("{e:?}"));
    match again.diverged {
        None => out.push_str("replay: same hashes\n"),
        Some(e) => out.push_str(&format!("replay: {} {}\n", e.code, e.message)),
    }
    out
}

pub fn camera_text() -> String {
    scenario_text(&camera(), &camera_inputs(), s(3, 1), EngineKind::Tree)
}

pub fn survey_text() -> String {
    scenario_text(&survey(), &survey_inputs(), s(2, 1), EngineKind::Tree)
}
