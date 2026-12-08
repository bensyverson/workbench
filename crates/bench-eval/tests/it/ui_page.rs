//! VIEWS.md `[ui.page]`, built: a `ui` block's `page` entry is read as a tree of panes a host lays out.

use bench_check::{UiEntryKind, check_source};
use bench_eval::{Budget, PageTree, Program};

const SOURCE: &str = "bench 1
use \"view\" { Node, Box, View, el, text, col }
record State { n: int }
pub builder Lens { title: String }
pub language Lens {
  fn init(p: Lens) -> State { return State(n: 0) }
  fn text(st: State, p: Lens) -> String { return p.title }
}
pub ui Lens {
  fn left(st: State, p: Lens, v: View) -> Node { return text(\"l\") }
  fn right(st: State, p: Lens, v: View) -> Box { return col(.(), []) }
  fn lower(st: State, p: Lens, v: View) -> Node { return text(\"d\") }
  page = .row(items: [(2.5, .pane(view: left)), (1, .column(items: [(1, .pane(view: right)), (3, .tabs(items: [.pane(view: lower), .controls]))]))])
}
pub let a = Lens().title(\"hello\")
";

const BARE: &str = "bench 1
use \"view\" { Node, View, el, text }
record State { n: int }
pub builder Lens { title: String }
pub language Lens {
  fn init(p: Lens) -> State { return State(n: 0) }
  fn text(st: State, p: Lens) -> String { return p.title }
}
pub ui Lens {
  fn left(st: State, p: Lens, v: View) -> Node { return text(\"l\") }
}
pub let a = Lens().title(\"hello\")
";

#[test]
fn a_page_entry_reads_as_a_tree_of_named_panes() {
    let c = check_source(SOURCE);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let mut p = Program::build(&c, Budget::default()).expect("builds").program;
    let root = c.uis[0].root;
    let tree = p.page_tree(root).expect("reads").expect("a page entry");
    let pane = |n: &str| PageTree::Pane(n.to_owned());
    assert_eq!(
        tree,
        PageTree::Row(vec![
            (2.5, pane("left")),
            (
                1.0,
                PageTree::Column(vec![
                    (1.0, pane("right")),
                    (
                        3.0,
                        PageTree::Tabs(vec![pane("lower"), PageTree::Generated("controls".into())])
                    ),
                ])
            ),
        ])
    );
    assert!(c.uis[0].entries.iter().any(|e| e.kind == UiEntryKind::Page));
}

#[test]
fn a_block_with_no_page_gives_none() {
    let c = check_source(BARE);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let mut p = Program::build(&c, Budget::default()).expect("builds").program;
    assert_eq!(p.page_tree(c.uis[0].root).expect("reads"), None);
}
