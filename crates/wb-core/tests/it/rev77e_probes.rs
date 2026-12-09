//! Review probes (rev77e): an alias that a package imports from one of its own modules, under a rename and through a
//! chain, still resolves to its point type, while another package's own `Spot` stays a plain vector.

use wb_core::headless::{Page, batch_text};
use wb_core::texts::{Doc, Open, PackageDoc};

const TYPES: &str =
    "bench 1\nuse units { mm }\npub frame Plane: 2\npub type Where = point2 @ Plane\npub type Chain = Where\n";

const ONE: &str = r#"bench 1
use view { Node, View, Extent, el, send }
use "types.bench" { Plane, Chain as Spot }

record Click { to: Spot = vec2(7.0, 7.0), tag: int in 0...9 = 0 }
record State { out count: int, out x: f64, out y: f64 }
export builder Pad { gain: int in 1...5 = 1 }
pub language Pad {
  fn init(p: Pad) -> State { return State(count: 0, x: -1.0, y: -1.0) }
  fn step(st: inout State, p: Pad, click: [Click max 8]) {
    for c in click {
      st.count += 1
      st.x = c.to.x
      st.y = c.to.y
    }
  }
  fn text(st: State, p: Pad) -> String { return "n {st.count}" }
}

pub ui Pad {
  control click = .record
  frame Plane(st: State, p: Pad) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(100.0, 50.0)) }
  /// Board
  fn board(st: State, p: Pad, w: View) -> Node @ Plane {
    return el(.svg, .(), [
      el(.rect, .(x: 0.0, y: 0.0, width: 100.0, height: 50.0, on: send(click, Click(tag: 1))), []),
    ])
  }
}
"#;

const TWO: &str = r#"bench 1
use view { Node, View, Extent, el, send }

frame Plane: 2
type Spot = vec2
record Click { to: Spot = vec2(3.0, 4.0), tag: int in 0...9 = 0 }
record State { out count: int, out x: f64, out y: f64 }
export builder Pad { gain: int in 1...5 = 1 }
pub language Pad {
  fn init(p: Pad) -> State { return State(count: 0, x: -1.0, y: -1.0) }
  fn step(st: inout State, p: Pad, click: [Click max 8]) {
    for c in click {
      st.count += 1
      st.x = c.to.x
      st.y = c.to.y
    }
  }
  fn text(st: State, p: Pad) -> String { return "n {st.count}" }
}

pub ui Pad {
  control click = .record
  frame Plane(st: State, p: Pad) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(10.0, 10.0), y: .up) }
  /// Board
  fn board(st: State, p: Pad, w: View) -> Node @ Plane {
    return el(.svg, .(), [
      el(.rect, .(x: 0.0, y: 0.0, width: 10.0, height: 10.0, on: send(click, Click(tag: 2))), []),
    ])
  }
}
"#;

const ENTRY: &str = "bench 1\nuse workbench { Workbench }\nuse one { Pad }\nuse two { Pad as TwoPad }\nlet a = Pad()\nlet b = TwoPad().gain(1)\npub let w = Workbench()\n  .part(a)\n  .part(b)\n  .show(.row(items: [(1.0, a.view.board), (1.0, b.view.board), (1.0, .controls)]))\n";

fn doc(label: &str, main: &str, extra: Vec<Doc>) -> PackageDoc {
    let modules: Vec<String> = std::iter::once(format!("{label}.bench"))
        .chain(extra.iter().map(|d| d.path.clone()))
        .collect();
    let hashes: Vec<String> = std::iter::once((format!("{label}.bench"), main.as_bytes().to_vec()))
        .chain(extra.iter().map(|d| (d.path.clone(), d.bytes.clone())))
        .map(|(p, b)| format!("\"{p}\": \"{}\"", wb_package::hash::hash_bytes(&b)))
        .collect();
    let quoted: Vec<String> = modules.iter().map(|m| format!("\"{m}\"")).collect();
    let manifest = format!(
        "{{\"name\": \"{label}\", \"version\": \"1.0.0\", \"modules\": [{}], \"files\": {{{}}}}}",
        quoted.join(", "),
        hashes.join(", ")
    );
    let mut files = vec![
        Doc {
            path: "wb-package.json".into(),
            bytes: manifest.into_bytes(),
        },
        Doc {
            path: format!("{label}.bench"),
            bytes: main.as_bytes().to_vec(),
        },
    ];
    files.extend(extra);
    PackageDoc {
        label: label.into(),
        files,
    }
}

fn run(page: &mut Page, script: &str) -> (bool, String) {
    let b = page.run_script(script);
    (b.failed(), batch_text(&b))
}

#[test]
fn an_alias_imported_under_a_rename_through_a_chain_is_still_a_point() {
    let types = Doc {
        path: "types.bench".into(),
        bytes: TYPES.as_bytes().to_vec(),
    };
    let mut page = Page::open(Open {
        program: Some(("w.bench".into(), ENTRY.into())),
        packages: vec![doc("one", ONE, vec![types]), doc("two", TWO, vec![])],
        book: Vec::new(),
    });
    let (_, diag) = run(&mut page, "diagnostics\n");
    let (_, text) = run(&mut page, "press view=a.board at=25,10\npress view=b.board at=2,3\n");
    let (failed, got) = run(
        &mut page,
        "expect out=a.x value=25 within=0.5\nexpect out=a.y value=10 within=0.5\nexpect out=b.x value=3 within=0.01\nexpect out=b.y value=4 within=0.01\n",
    );
    assert!(!failed, "{got} ({text}) {diag}");
}
