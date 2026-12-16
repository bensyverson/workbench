//! An edit taken in place reaches the parts that read the edited one with no further input (leaf `TzOSGr`): the
//! page runs a delayed wire's crossing after a rebuild as it does after an input.

use wb_core::live_bench::LiveBench;

const DIAL: &str = r#"bench 1

export builder Dial { k: int = 1 }

record Dialed { out n: int }

pub language Dial {
  fn clock(p: Dial) -> Clock { return .demand }
  fn init(p: Dial) -> Dialed { return Dialed(n: p.k) }
  fn step(st: inout Dialed, p: Dial) {}
  fn text(st: Dialed, p: Dial) -> String { return "dial {st.n}" }
}
"#;

const GAUGE: &str = r#"bench 1

export builder Gauge {}

record Read { seen: int = 0 }

pub language Gauge {
  fn clock(p: Gauge) -> Clock { return .demand }
  fn init(p: Gauge) -> Read { return Read() }
  fn step(st: inout Read, p: Gauge, got: int = 0) { st.seen = got }
  fn text(st: Read, p: Gauge) -> String { return "read {st.seen}" }
}
"#;

fn entry(k: i64) -> String {
    format!(
        "bench 1
use workbench {{ Workbench }}
use dial {{ Dial }}
use gauge {{ Gauge }}
let dial = Dial().k({k})
let gauge = Gauge()
pub let w = Workbench()
  .part(dial)
  .part(gauge)
  .wire(from: dial.out.n, to: gauge.in.got, delay: true)
  .show(dial)
"
    )
}

#[test]
fn an_edit_s_delayed_crossing_runs_without_an_input() {
    let file = |pkg, path: &str, bytes: &str| wb_abi::RunFile {
        pkg,
        path: path.into(),
        bytes: bytes.into(),
    };
    let files = [file(0, "dial/dial.bench", DIAL), file(1, "gauge/gauge.bench", GAUGE)];
    let mut b = LiveBench::open("w.bench", &entry(3), &files)
        .expect("composes")
        .expect("holds a workbench");
    b.show();
    b.retext(&entry(4)).expect("taken in place");
    let gauge = b.part_state_json("gauge").expect("a state");
    assert_eq!(wb_base::canonical(&gauge), r#"{"seen":4}"#);
}
