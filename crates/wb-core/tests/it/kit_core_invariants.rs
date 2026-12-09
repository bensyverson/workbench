//! Tests the retired JS core module invariant audit (leaf `eWoDnA`) found missing: each quotes the retired JS core module rule it holds
//! (the retired JS core module's README.md, "Invariants"). The table of every invariant and its test is in wb-core's README.

use wb_abi::RunJob;
use wb_abi::schema::{job_kind, severity};
use wb_core::live::Live;
use wb_core::session_run::{SessionRun, Taken};

const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

/// A tick Program (an FM-shaped voice) whose `init` can trap, with a view the renamed variants drop.
const VOICE: &str = r#"bench 1
use view { Node, View, el, text }

record State { n: int = 0 }
pub builder Voice { ratio: f64 = 2.0 }
pub language Voice {
  fn clock(p: Voice) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Voice) -> State { let xs: [int] = []
    return State(n: xs[3]) }
  fn step(st: inout State, p: Voice, t: Time) { st.n += 1 }
}
pub let voice = Voice()

pub ui Voice {
  /// Meter
  /// The count.
  fn meter(st: State, p: Voice, v: View) -> Node { return el(.div, .(), [text("n {st.n}")]) }
}
"#;

fn job(n: u32, name: &str, text: &str) -> RunJob {
    RunJob {
        job: n,
        name: name.into(),
        text: text.into(),
        step: n,
        base_step: n.saturating_sub(1),
        kind: job_kind::TEXT,
        ..RunJob::default()
    }
}

/// "A part whose init throws is shown stopped and listed under `run`" (the retired JS core module, "An open ... does not reject"):
/// changed here. A Program whose `init` traps has no live run at all: the open answers `NoRun` with the one warning,
/// WB001 naming the trap, and a text that then fixes it opens a run. (A text taken while a good run exists and whose
/// new run would trap is refused with nothing moved: `session_run.rs`.)
#[test]
fn a_program_whose_init_traps_has_no_run_and_says_why_and_a_fix_opens_one() {
    let mut s = SessionRun::new();
    let first = s.take(&job(1, "voice.bench", VOICE), None);
    assert_eq!(first.taken, Taken::NoRun, "{:?}", first.report.diags);
    let d = first
        .report
        .diags
        .iter()
        .find(|d| d.code == "WB001")
        .expect("the trap is listed");
    assert_eq!(
        d.severity,
        severity::WARNING,
        "the file checks; its live views did not open"
    );
    assert!(d.message.contains("N015"), "{}", d.message);
    assert!(s.live().is_none());
    let fixed = VOICE.replace("return State(n: xs[3])", "return State(n: xs.count)");
    let a = s.take(&job(2, "voice.bench", &fixed), None);
    assert_eq!(a.taken, Taken::Opened, "{:?}", a.report.diags);
}

#[test]
fn a_refused_releases_preview_is_taken_out_by_the_job_of_the_text_the_editor_holds() {
    let mut s = SessionRun::new();
    assert_eq!(s.take(&job(1, "lens.bench", LENS), None).taken, Taken::Opened);
    let base: String = s.live().expect("a run").in_force();
    assert_eq!(base, LENS);
    let live: &mut Live = s.live_mut().expect("a run");
    let handle = {
        let patches = live.show(0);
        patches
            .iter()
            .find_map(|p| match p {
                wb_abi::Patch::Listen { id, event } if *event == wb_abi::schema::event::POINTER_DOWN => Some(*id),
                _ => None,
            })
            .expect("a handle")
    };
    let ev = |kind: u32, x: f32| wb_abi::Event {
        node: handle,
        target: handle,
        kind,
        mods: 0,
        pointer: 1,
        x,
        y: 500.0,
        box_w: 1000.0,
        box_h: 1000.0,
        value: String::new(),
        under: vec![],
    };
    live.event(&ev(wb_abi::schema::event::POINTER_DOWN, 400.0));
    live.event(&ev(wb_abi::schema::event::POINTER_MOVE, 600.0));
    live.tick();
    assert_ne!(live.in_force(), base, "the preview is in force");
    // the release is refused (no commit comes back to the worker); the editor's next job carries its own text
    let a = s.take(&job(2, "lens.bench", LENS), None);
    assert_ne!(a.taken, Taken::Refused, "{:?}", a.report.diags);
    assert_eq!(s.live().expect("a run").in_force(), base, "no preview stays in force");
}
