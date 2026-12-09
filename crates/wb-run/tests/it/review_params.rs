//! Review probes (rev79d) for the params record: a default that is awkward as a float must replay ok
//! after the record goes through its text.

use crate::common::{checked, s};
use wb_run::{Run, RunOptions, RunRecord, replay};

fn src(default: &str) -> String {
    format!(
        r#"
let gain = param({default}, in: -1e308...1e308)
pub builder B {{ x: int = 0 }}
record State {{ total: int = 0 }}
pub language B {{
  fn clock(p: B) -> Clock {{ return .tick(seconds: 0.25) }}
  fn init(p: B) -> State {{ return State() }}
  fn step(st: inout State, p: B) {{ st.total += 1 }}
  fn text(st: State, p: B) -> String {{ return "{{gain.value}}" }}
}}
pub let b = B()
"#
    )
}

fn through_text(default: &str) -> Option<String> {
    let source = src(default);
    let mut run = Run::start(checked(&source), "b", RunOptions::default()).unwrap();
    run.run_until(s(1, 1)).unwrap();
    let text = run.record().to_text();
    let rec = RunRecord::from_json(&wb_base::parse(&text).unwrap()).unwrap();
    assert_eq!(rec.to_text(), text);
    let r = replay(checked(&source), &rec, RunOptions::default()).unwrap();
    r.diverged.map(|e| e.message)
}

#[test]
fn awkward_defaults_replay_ok() {
    for d in ["-0.0", "0.1", "1e300", "5e-324", "123456789.123456789", "-1.5e-9", "7"] {
        assert_eq!(through_text(d), None, "default {d}");
    }
}
