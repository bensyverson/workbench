//! One spelling for a view (leaf UWngXD): the book writes `<part>.<view>`; the dock key `<part>.view.<view>` stays inside
//! the page. Names, rows, `show`, `print`, `shot` and `expect` print the book's; both are accepted as input. And a shot
//! of a pane that stacks the same view name of two parts names each file by its part (leaf fHpOpW).

use super::headless_page::example;
use wb_core::headless::{Batch, Page, Row, batch_text};
use wb_core::texts::{Doc, Open, PackageDoc};

fn lens() -> Page {
    Page::open(example("lens-bench", "lens-bench.bench"))
}

fn files(b: &Batch, block: usize) -> Vec<String> {
    b.blocks[block]
        .rows
        .iter()
        .filter_map(|r| match r {
            Row::File { path, .. } => Some(path.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn names_and_rows_print_a_view_as_the_book_writes_it() {
    let mut page = lens();
    let b = page.run_script("names\nprint pane=design.crossSection\nshow pane=design.prescription\nprint\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let text = batch_text(&b);
    assert!(text.contains("show pane=design.crossSection"), "{text}");
    assert!(!text.contains(".view."), "the dock key does not leak: {text}");
    assert!(text.contains("view design.crossSection"), "{text}");
}

#[test]
fn both_spellings_are_accepted_as_input() {
    let mut page = lens();
    let b = page.run_script(
        "print pane=design.crossSection\nprint pane=design.view.crossSection\nshow pane=design.view.prescription\nshow pane=design.prescription\nexpect pane=design.view.crossSection has=\"<svg\"\nexpect pane=design.crossSection changed=no\nshot file=a pane=design.view.crossSection\nshot file=a pane=design.crossSection\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
    let (a, z) = (&b.blocks[0].rows, &b.blocks[1].rows);
    assert_eq!(a.len(), z.len());
    assert!(!a.is_empty());
    assert_eq!(files(&b, 6), files(&b, 7));
    assert!(files(&b, 7).iter().all(|f| f.starts_with("a-design.crossSection")));
}

#[test]
fn an_element_path_starts_with_the_pane_in_either_spelling() {
    let mut page = lens();
    let b = page.run_script("names\n");
    let first = batch_text(&b)
        .lines()
        .find(|l| l.contains("grip=design.surface[0].radius"))
        .is_some();
    assert!(first);
    let b =
        page.run_script("expect path=design.surface[0].radius above=0\ndrag grip=design.surface[0].radius by=1,0\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

const DIAL: &str = r#"bench 1
use view { Node, View, Extent, el, text }

frame Plane: 2

export builder Dial {
  level: f64 = 0.0,
}

record State {
  out value: f64,
}

pub language Dial {
  fn init(p: Dial) -> State { return State(value: p.level) }
  fn step(st: inout State, p: Dial) { }
  fn text(st: State, p: Dial) -> String { return "dial" }
}

pub ui Dial {
  frame Plane(st: State, p: Dial) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(10.0, 10.0)) }
  /// Face
  fn face(st: State, p: Dial, v: View) -> Node @ Plane { return el(.svg, .(), []) }
}
"#;

#[test]
fn the_same_view_of_two_parts_in_one_pane_is_two_files_named_by_part() {
    let text = "bench 1\nuse workbench { Workbench }\nuse dial { Dial }\nlet a = Dial()\nlet b = Dial()\npub let w = Workbench()\n  .part(a)\n  .part(b)\n  .edge(from: a.frame.Plane, to: b.frame.Plane, scale: [2.0], offset: [1.0, 3.0])\n  .clock(.none)\n  .show(.stack(items: [a.view.face, .over(view: b.view.face, hits: .all)]))\n";
    let mut page = Page::open(Open {
        book: Vec::new(),
        program: Some(("w.bench".into(), text.into())),
        packages: vec![PackageDoc {
            label: "dial".into(),
            files: vec![Doc {
                path: "dial.bench".into(),
                bytes: DIAL.as_bytes().to_vec(),
            }],
        }],
    });
    let b = page.run_script("diagnostics\nshot file=s\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let f = files(&b, 1);
    assert_eq!(f.len(), 2, "{f:?}\n{}", batch_text(&b));
    assert_ne!(f[0], f[1], "one file each");
    assert!(f.iter().all(|p| !p.contains(".view.")), "{f:?}");
}
