//! Review probes for abe1ae4d (package file writes), rev67c.

use super::session_bench_package_write::{LENS_PATH, at, camera, job, lensbench, opened};
use wb_abi::schema::event;
use wb_core::session_run::Taken;

/// A Control drag on a package literal previews a new version of the package files. A text-only job (same files as the
/// run last had) arriving mid-drag ends the drag, but the preview's files stay in force while the editor holds the base.
#[test]
fn a_text_job_mid_drag_puts_the_package_files_back_to_the_editors() {
    let (mut s, node) = opened();
    s.bench_event(&at(event::INPUT, node, "55"));
    assert!(
        s.bench()
            .unwrap()
            .package_file(LENS_PATH)
            .unwrap()
            .contains("radius: 55.0")
    );
    let a = s.take(&job(2, &format!("{}\n", camera()), &lensbench()), None);
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
    assert_eq!(
        s.bench().unwrap().package_file(LENS_PATH),
        Some(lensbench().as_str()),
        "the editor holds the base package file; the run must too"
    );
}

const TWICE: &str = r#"bench 1
use "view" { Node, View, el, text }

record Poke { value: f64 in 0...1 = 0.5 }
record State { n: int = 0 }
pub builder Probe { title: String = "p" }
pub language Probe {
  fn init(p: Probe) -> State { return State() }
  fn step(st: inout State, p: Probe, poke: [Poke max 4]) { st.n += 1 }
}
pub let probe = Probe()

pub ui Probe {
  control poke = .number(step: 0.5)
  fn wide(st: State, p: Probe, v: View) -> Node { return el(.div, .(), [text("wide")]) }
  page = .row(items: [(1, .pane(view: wide)), (1, .controls), (1, .controls)])
}
"#;

/// The workbench's `.show` refuses a generated view placed twice (S-check); the package `page` accepts it, and the page
/// is told one pane twice.
#[test]
#[ignore = "red probe: rev67c finding 2, to file"]
fn red_probe_a_page_entry_placing_the_controls_twice_is_refused() {
    let opened = wb_core::live::Live::open("probe.bench", TWICE);
    let page = opened.as_ref().ok().and_then(|l| l.as_ref()).and_then(|l| l.page());
    assert!(opened.is_err() || page.is_none(), "accepted: {page:?}");
}
