//! rev79b probes: the relay without a phase floor (2bb38ffd) agrees with the run's own log phases after every tail
//! across a param drag, its landing as a text job, a second drag released on the value the text holds, and a rewind.

use wb_abi::schema::event;
use wb_abi::schema::job_kind;
use wb_abi::{Event, LogEntry, Patch, RunJob};
use wb_core::session_run::SessionRun;

const SOURCE: &str = r#"bench 1
use view { Node, View, el, text }

record State { v: f64 }
pub builder Dev { n: f64 in -2...4 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(v: 0.0) }
  fn step(st: inout State, p: Dev) { st.v = gain.value }
}

let gain = param(0.5, in: 0.0...2.0)
pub let dev = Dev().n(0.5)

pub ui Dev {
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("gain {gain.value:.2}")]) }
}
"#;

fn ev(node: u32, kind: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.to_owned(),
        under: vec![],
    }
}

fn job(n: u32, text: &str) -> RunJob {
    RunJob {
        job: n,
        name: "dev.bench".into(),
        text: text.into(),
        step: n,
        kind: job_kind::TEXT,
        ..RunJob::default()
    }
}

fn tail(s: &mut SessionRun, all: &mut Vec<LogEntry>) {
    if let Some(t) = s.take_log_tail() {
        all.truncate(t.cut_to as usize);
        all.extend(t.entries);
    }
}

fn relay_phases(all: &[LogEntry]) -> Vec<bool> {
    all.iter().skip(1).map(|e| e.value.contains("preview")).collect()
}

fn record_phases(s: &SessionRun) -> Vec<bool> {
    s.live()
        .unwrap()
        .log_from(0)
        .iter()
        .map(|i| i.phase == wb_run::Phase::Preview)
        .collect()
}

fn agree(s: &SessionRun, all: &[LogEntry], when: &str) {
    assert_eq!(relay_phases(all), record_phases(s), "{when}");
}

#[test]
fn relay_agrees_across_a_param_drag_its_landing_a_same_value_drag_and_a_rewind() {
    let mut s = SessionRun::new();
    s.take(&job(1, SOURCE), None);
    let mut all = Vec::new();
    tail(&mut s, &mut all);
    let view = s
        .live()
        .unwrap()
        .views()
        .iter()
        .position(|v| v.params)
        .expect("params view");
    let shown = s.live_mut().unwrap().show(view);
    let gain = shown
        .iter()
        .find_map(|p| match p {
            Patch::Attr { id, name, value } if name == "data-slider" && value == "gain" => Some(*id),
            _ => None,
        })
        .expect("slider");
    for (kind, v) in [
        (event::INPUT, "1.0"),
        (event::INPUT, "1.5"),
        (event::CHANGE_VALUE, "1.5"),
    ] {
        s.live_mut().unwrap().event(&ev(gain, kind, v));
        tail(&mut s, &mut all);
        agree(&s, &all, &format!("drag {kind} {v}"));
    }
    // the gesture's commit lands as a text job
    let landed = SOURCE.replace("param(0.5", "param(1.5");
    s.take(&job(2, &landed), None);
    tail(&mut s, &mut all);
    agree(&s, &all, "landing");
    // a drag back and a release on the value in force
    for (kind, v) in [
        (event::INPUT, "0.7"),
        (event::INPUT, "1.5"),
        (event::CHANGE_VALUE, "1.5"),
    ] {
        s.live_mut().unwrap().event(&ev(gain, kind, v));
        tail(&mut s, &mut all);
        agree(&s, &all, &format!("second drag {kind} {v}"));
    }
    if s.timeline().is_some() {
        s.seek(0.0);
        tail(&mut s, &mut all);
        agree(&s, &all, "seek 0");
        s.live_mut().unwrap().event(&ev(gain, event::INPUT, "0.9"));
        tail(&mut s, &mut all);
        agree(&s, &all, "branch after a rewind");
        s.live_mut().unwrap().event(&ev(gain, event::CHANGE_VALUE, "0.9"));
        tail(&mut s, &mut all);
        agree(&s, &all, "branch release");
    }
}
