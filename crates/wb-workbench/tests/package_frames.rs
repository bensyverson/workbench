//! `[wb.frames]` over a package of two files: a frame the package declares in a file other than the
//! part's language resolves for `.edge`, as the checker's `part_frames` lists it (issue `0B2a4n`).

use bench_check::{MemorySources, check};
use bench_eval::{Budget, Program};
use wb_workbench::{Composition, compose};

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

const GRID: &str = "bench 1\n\n/// Cells of the far plate.\nframe far: 1\n";

fn duo(steps: &str) -> (Composition, Vec<String>) {
    let m = MemorySources::new().with_package_files("duo", &[("duo.bench", DUO), ("grid.bench", GRID)]);
    let text = format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"duo\" {{ Duo }}\nlet p = Duo()\nlet q = Duo()\npub let w = Workbench()\n  .part(p)\n  .part(q)\n{steps}\n  .show(p)\n"
    );
    let c = check("main.bench", &text, &m);
    assert!(
        c.ok(),
        "{:?}",
        c.diagnostics
            .iter()
            .map(|d| format!("{} {}", d.diagnostic.code, d.diagnostic.message))
            .collect::<Vec<_>>()
    );
    let mut built = Program::build(&c, Budget::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let out = compose(&c, &mut built.program, "w");
    let listed = out
        .record
        .as_ref()
        .map(|r| r.parts[0].frames.clone())
        .unwrap_or_default();
    (out, listed)
}

#[test]
fn the_record_lists_a_frame_declared_in_the_packages_other_file() {
    let (c, listed) = duo("");
    assert!(c.record.is_some());
    assert_eq!(listed, ["far"]);
}

#[test]
fn the_record_names_a_part_by_its_package_not_by_the_file_of_its_language() {
    // A package of files (a disk host's) is the manifest's name, not `duo.bench`.
    let (c, _) = duo("");
    let r = c.record.expect("composes");
    assert_eq!(r.parts[0].package, "duo");
}

#[test]
fn an_edge_on_a_frame_of_the_packages_other_file_is_checked_and_planned() {
    // The edge is read, not skipped: a zero scale is refused (S257) ...
    let (bad, _) = duo("  .edge(from: p.frame.far, to: q.frame.far, scale: [0.0])");
    let codes: Vec<&str> = bad.diagnostics.iter().map(|d| d.diagnostic.code.as_str()).collect();
    assert!(codes.contains(&"S257"), "{codes:?}");
    // ... and a good one is in the record.
    let (ok, _) = duo("  .edge(from: p.frame.far, to: q.frame.far, scale: [2.0])");
    let r = ok.record.expect("composes");
    assert_eq!(r.edges.len(), 1);
}
