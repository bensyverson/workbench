//! Probes from review 56f of `wb check/play/show` (commit 6296e4af): `frame_decl` against the checker's
//! `part_frames` over a package of two files.
use crate::common;
use bench_check::{MemorySources, check};
use bench_eval::{Budget, Program};
use common::*;
use wb_workbench::compose;

const DUO: &str = r#"bench 1

export builder Duo {
  note: String = "",
}

record State {
  ticks: int = 0,
}

pub language Duo {
  fn clock(p: Duo) -> Clock {
    return .demand
  }

  fn init(p: Duo) -> State {
    return State()
  }

  fn step(st: inout State, p: Duo) {
    st.ticks += 1
  }

  fn text(st: State, p: Duo) -> String {
    return "duo {st.ticks}"
  }
}
"#;

/// A sibling file of the package imports the kit's units; the language's own file does not.
const SIBLING: &str = "bench 1\nuse \"units\" { mm, m }\n";

fn duo(steps: &str) -> wb_workbench::Composition {
    let m: MemorySources = packages().with_package_files("duo", &[("duo.bench", DUO), ("side.bench", SIBLING)]);
    let text = format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"duo\" {{ Duo }}\nlet p = Duo()\nlet q = Duo()\npub let w = Workbench()\n  .part(p)\n  .part(q)\n{steps}\n  .show(p)\n"
    );
    let c = check("main.bench", &text, &m);
    assert!(c.ok(), "{:?}", c.codes());
    let mut built = Program::build(&c, Budget::default()).unwrap_or_else(|e| panic!("{e:?}"));
    compose(&c, &mut built.program, "w")
}

/// The checker lists `mm` among the part's frames (a sibling file imports it); `frame_decl` must
/// resolve it too, so the edge below is read (and refused: S257, an edge between two units) rather
/// than skipped in silence.
#[test]
fn a_unit_a_sibling_file_imports_is_listed_and_resolves_for_an_edge() {
    let listed = duo("").record.expect("composes").parts[0].frames.clone();
    assert!(listed.contains(&"mm".to_string()), "{listed:?}");
    let c = duo("  .edge(from: p.frame.mm, to: q.frame.m, scale: [1000.0])");
    let codes: Vec<&str> = c.diagnostics.iter().map(|d| d.diagnostic.code.as_str()).collect();
    assert!(codes.contains(&"S257"), "the edge was skipped in silence: {codes:?}");
}
