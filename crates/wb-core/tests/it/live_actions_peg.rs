//! The PEG playground's actions (leaf 6lrRmc), as the dogfood's kept leg wrote them: the parse tree as a text file, in
//! slices with progress, and a chosen node's subtree in one call, over the `langplay` package of the view dogfood's kit.

use bench_check::MemorySources;
use wb_core::actions::{Gives, Step};
use wb_core::live::Live;

const ACTIONS: &str = include_str!("../../../../scripts/bench-page-dogfood/kept/peg/peg.bench");
const LANGPLAY: &str = include_str!("../../../../scripts/bench-view-dogfood/kits/peg/packages/langplay/langplay.bench");

/// The kept leg's file with a Program of `pairs` additions, `1 + 1 + …`, which holds more nodes than one slice writes.
fn open(pairs: usize) -> Live {
    let source = vec!["1"; pairs].join(" + ");
    let text = format!(
        "{ACTIONS}\npub let many = Play()\n  .grammar(\"Seq <- (Number / Op / Group)*\")\n  .source(\"{source}\")\n"
    );
    let provider = MemorySources::new().with_package_files("langplay", &[("langplay.bench", LANGPLAY)]);
    Live::open_in("peg.bench", &text, provider)
        .unwrap_or_else(|e| panic!("opens: {e}"))
        .expect("has views")
}

#[test]
fn the_playgrounds_two_actions_are_listed_the_whole_tree_one_in_slices() {
    let mut l = open(3);
    let a: Vec<(String, String, bool)> = l.actions().into_iter().map(|a| (a.name, a.label, a.sliced)).collect();
    assert_eq!(
        a,
        vec![
            (
                "wholeTree".to_owned(),
                "Parse tree, all nodes: a text file with a line for every node, written in slices".to_owned(),
                true
            ),
            (
                "chosenSubtree".to_owned(),
                "Chosen node and what is inside it: a text file, in one call".to_owned(),
                false
            ),
        ]
    );
}

#[test]
fn the_whole_tree_is_exported_a_slice_at_a_time_with_a_line_for_every_node() {
    // 60 numbers and 59 operators: 119 leaves and the root, 40 nodes a slice
    let mut l = open(60);
    let (mut step, mut work) = l.action_slice("wholeTree", None).expect("first slice");
    let mut slices = 1;
    let mut last = 0.0;
    while let Step::More(p) = step {
        assert!(p > last && p < 1.0, "progress climbs: {p} after {last}");
        last = p;
        (step, work) = l.action_slice("wholeTree", work).expect("a slice");
        slices += 1;
    }
    assert_eq!(slices, 3, "120 nodes in slices of 40, the last one finishes");
    let Step::Finished(Gives::Text { name, kind, text }) = step else {
        panic!("{step:?}")
    };
    assert_eq!((name.as_str(), kind.as_str()), ("parse-tree.txt", "text/plain"));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 120, "{text}");
    assert!(lines[0].starts_with("0 Seq 0..<"), "the root first: {}", lines[0]);
    assert!(
        lines[1].starts_with("  1 Number 0..<1 \"1\""),
        "a child, indented, with its piece: {}",
        lines[1]
    );
}

#[test]
fn a_ui_of_actions_alone_opens_with_no_pane_and_still_shows_its_actions_section() {
    let text = format!(
        "{ACTIONS}\npub let many = Play()\n  .grammar(\"Seq <- (Number / Op / Group)*\")\n  .source(\"1 + 1\")\n"
    );
    let job = wb_abi::RunJob {
        job: 1,
        name: "peg.bench".into(),
        text,
        step: 1,
        files: vec![wb_abi::RunFile {
            path: "langplay/langplay.bench".into(),
            bytes: LANGPLAY.into(),
            pkg: 1,
        }],
        kind: wb_abi::schema::job_kind::TEXT,
        ..wb_abi::RunJob::default()
    };
    let mut s = wb_core::session_run::SessionRun::new();
    let answer = s.take(&job, None);
    assert_eq!(answer.report.views, Some(Vec::new()), "no pane");
    s.pane_patches();
    let m = s.package_markup();
    assert!(m.contains("Actions") && m.contains("Parse tree, all nodes"), "{m}");
    let mut l = open(1);
    assert!(l.views().is_empty());
    assert!(l.show(0).is_empty(), "nothing to draw");
}

#[test]
fn a_subtree_with_no_node_chosen_says_so_and_gives_no_file() {
    let mut l = open(3);
    let (step, work) = l.action_slice("chosenSubtree", None).expect("one call");
    assert!(work.is_none());
    let Step::Finished(Gives::Nothing(why)) = step else {
        panic!("{step:?}")
    };
    assert!(why.contains("No node is chosen"), "{why}");
}
