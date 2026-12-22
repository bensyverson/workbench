//! The kit's own Bench packages (`bench/packages/`: `workbench`, `units`, `view`) check clean through
//! `bench/packages/check.bench`, so a stale manifest hash or a bad edit fails the suite.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn wb(args: &[&str]) -> Output {
    Command::new(WB).args(args).output().expect("run wb")
}
fn all(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}
pub(super) fn kit_packages() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/packages")
}

pub(super) fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("mkdir");
    for entry in std::fs::read_dir(from).expect("read_dir") {
        let entry = entry.expect("entry");
        let path = entry.path();
        let dest = to.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &dest);
        } else {
            std::fs::copy(&path, &dest).expect("copy");
        }
    }
}

#[test]
fn the_kit_packages_check_clean_with_warnings_denied() {
    let entry = kit_packages().join("check.bench");
    let o = wb(&["bench", "check", "--deny-warnings", entry.to_str().expect("utf-8")]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "bench/packages/check.bench must check clean; after editing a package, run \
         `wb package hash bench/packages/<package>`:\n{}",
        all(&o)
    );
    assert!(all(&o).contains("ok "), "{}", all(&o));
}

#[test]
fn an_edit_without_a_rehash_fails_the_check() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-kit-packages-stale");
    let _ = std::fs::remove_dir_all(&dir);
    // The folder keeps its name: `use <name>` looks for `packages/<name>/` upward.
    let packages = dir.join("packages");
    copy_dir(&kit_packages(), &packages);
    let module = packages.join("workbench/workbench.bench");
    let mut text = std::fs::read_to_string(&module).expect("read");
    text.push_str("// an edit after hashing\n");
    std::fs::write(&module, text).expect("write");
    let entry = packages.join("check.bench");
    let o = wb(&["bench", "check", "--deny-warnings", entry.to_str().expect("utf-8")]);
    assert_eq!(o.status.code(), Some(1), "{}", all(&o));
    assert!(all(&o).contains("K006"), "{}", all(&o));
}

/// A view written against the `view` package (bench/VIEWS.md), over a fixture state: a framed
/// view with a length Grip on each surface's radius (Lens Bench's case) and a recursive tree with a
/// click that sends a Control's record (the PEG playground's). The views are `ui` entries; the demo
/// runs the functions they return (an entry is a host's to call, so `demo` cannot).
pub(super) const VIEW_FIXTURE: &str = r#"bench 1
use view { Node, View, Extent, el, text, grip, send }

record Item { label: String, at: int, kids: [Item] }
record Pick { node: int }
record State { root: Item, chosen: int = -1 }
record Surface { radius: f64 in -500...500, thickness: f64 in 0...100 = 5.0 }
pub builder Lens { surface: [Surface] }
frame cross: 2
pub language Lens {
  fn init(p: Lens) -> State {
    return State(root: Item(label: "sum", at: 0, kids: [Item(label: "term", at: 1, kids: [])]))
  }
  fn step(st: inout State, p: Lens, pick: [Pick max 4]) {
    for r in pick { st.chosen = r.node }
  }
}

pub let sample = Lens().surface(radius: 20.0).surface(radius: -35.0)

fn sectionNodes(st: State, p: Lens, v: View) -> Node {
  var kids: [Node] = []
  for (i, s) in p.surface.indexed() {
    let x = f64(i) * 10.0
    kids.push(el(.line, .(x1: x, y1: -5, x2: x, y2: 5), []))
    kids.push(el(.circle, .(at: vec2(x, 5.0), r: 6, on: grip(.length(to: p.surface[i].radius, axis: vec2(0, 1)))), []))
  }
  return el(.svg, .(), kids)
}

fn branch(it: Item) -> Node {
  return el(.li, .(key: "{it.at}"), [
    el(.span, .(on: send(pick, Pick(node: it.at))), [text(it.label)]),
    el(.ul, .(), it.kids.map(branch)),
  ])
}

fn treeNodes(st: State, p: Lens, v: View) -> Node {
  return el(.ul, .(), [branch(st.root)])
}

pub ui Lens {
  control pick = .record
  fn section(st: State, p: Lens, v: View) -> Node @ cross { return sectionNodes(st, p, v) }
  frame cross(st: State, p: Lens) -> Extent { return Extent(min: vec2(0.0, -10.0), max: vec2(30.0, 10.0), y: .up) }
  fn tree(st: State, p: Lens, v: View) -> Node { return treeNodes(st, p, v) }
}

fn fixtureState() -> State {
  return State(root: Item(label: "sum", at: 0, kids: [Item(label: "term", at: 1, kids: [])]))
}

fn fixtureView() -> View { return View(time: 0, paused: false, live: true, extent: none) }

fn demo() -> [Node] {
  let st = State(root: Item(label: "sum", at: 0, kids: [Item(label: "term", at: 1, kids: [])]))
  let v = View(time: 0, paused: false, live: true, extent: none)
  return [sectionNodes(st, sample, v), treeNodes(st, sample, v)]
}
"#;

#[test]
fn a_view_over_a_fixture_state_returns_nodes() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-kit-view-fixture");
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&kit_packages(), &dir.join("packages"));
    let file = dir.join("views.bench");
    std::fs::write(&file, VIEW_FIXTURE).expect("write");
    let path = file.to_str().expect("utf-8");
    let checked = wb(&["bench", "check", "--deny-warnings", path]);
    assert_eq!(checked.status.code(), Some(0), "{}", all(&checked));
    let ran = wb(&["bench", "run", path, "demo"]);
    assert_eq!(ran.status.code(), Some(0), "{}", all(&ran));
    let out = String::from_utf8_lossy(&ran.stdout);
    for want in [
        r#""tag":"circle""#,
        r#""grip""#,
        r#""length""#,
        r#""tag":"li""#,
        r#""send""#,
        r#""control":"pick""#,
    ] {
        assert!(out.contains(want), "no {want} in {out}");
    }
}

#[test]
fn a_ui_entry_runs_as_a_host_calls_it() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-kit-ui-entry");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("views.bench");
    std::fs::write(&file, VIEW_FIXTURE).expect("write");
    let path = file.to_str().expect("utf-8");
    let tree = wb(&["bench", "run", path, "ui:tree", "fixtureState", "sample", "fixtureView"]);
    assert_eq!(tree.status.code(), Some(0), "{}", all(&tree));
    assert!(
        String::from_utf8_lossy(&tree.stdout).contains(r#""tag":"li""#),
        "{}",
        all(&tree)
    );
    let extent = wb(&["bench", "run", path, "ui:frame:cross", "fixtureState", "sample"]);
    assert_eq!(extent.status.code(), Some(0), "{}", all(&extent));
    assert!(
        String::from_utf8_lossy(&extent.stdout).contains("30"),
        "{}",
        all(&extent)
    );
    // A name the block lacks lists the entries it has.
    let miss = wb(&["bench", "run", path, "ui:trea", "fixtureState", "sample", "fixtureView"]);
    assert_ne!(miss.status.code(), Some(0));
    assert!(all(&miss).contains("tree"), "{}", all(&miss));
}

/// A finding inside a package built into `wb` has a line and a column like any other: there is no file on disk to
/// read them from, so they come from the text that was checked.
#[test]
fn a_finding_inside_a_built_in_package_names_its_line_and_column() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-kit-packages-place");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let entry = dir.join("shader.bench");
    std::fs::write(
        &entry,
        "bench 1\nuse roots { solveQuadratic }\n\npub builder B { n: int = 1 }\nrecord State { out n: int = 0 }\n\
pub language B {\n  fn init(p: B) -> State { return State() }\n  fn step(st: inout State, p: B) {\n    \
let r = solveQuadratic(1.0, -1.0, 0.0)\n    st.n = r.count\n  }\n}\npub let b = B()\n",
    )
    .expect("write");
    // a whole-Program target check names each cause where it is, inside the package too
    let o = wb(&["bench", "check", entry.to_str().expect("utf-8"), "--target", "gpu"]);
    let text = all(&o);
    assert_eq!(o.status.code(), Some(1), "{text}");
    assert!(!text.contains(":@"), "a byte offset where a line belongs:\n{text}");
    assert!(
        text.lines()
            .any(|l| l.starts_with("packages/roots/roots:") && l.contains(" R002 ")),
        "{text}"
    );
}
