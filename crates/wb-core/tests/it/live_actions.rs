//! Actions on the live run (leaf XbeuRt), over Lens Bench with two actions added to its `ui` block: the prescription as CSV
//! (a file) and a tidy-up that rounds the radii (edits), as the dogfood legs wrote them.

use wb_core::actions::{Edit, Gives, Step};
use wb_core::live::Live;

const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

const ACTIONS: &str = "pub ui Lens {
  /// Export CSV
  action exportCsv(st: State, p: Lens) -> Gives {
    var out = \"radius\\n\"
    for s in p.surface { out += \"{s.radius}\\n\" }
    return .text(name: \"lens.csv\", type: \"text/csv\", text: out)
  }
  /// Tidy radii
  action tidy(st: State, p: Lens, w: inout Rounding) -> Step {
    w.done += 1
    if w.done < 2 { return .more(progress: 0.5) }
    return .finished(gives: .edits(changes: [edit(p.surface[0].radius, 60.0)]))
  }
  /// Bad edit
  action computed(st: State, p: Lens) -> Gives {
    return .edits(changes: [edit(p.surface[0].radius, 60.0), edit(p.surface[0].radius, 61.0)])
  }
";

pub(crate) fn lens_with_actions() -> String {
    let text = LENS.replacen("pub ui Lens {\n", ACTIONS, 1);
    let text = text.replacen("{ Node, Box,", "{ Gives, Step, edit, Node, Box,", 1);
    text.replacen(
        "pub builder Lens {",
        "record Rounding { done: int = 0 }\npub builder Lens {",
        1,
    )
}

fn open() -> Live {
    Live::open("lens.bench", &lens_with_actions())
        .expect("opens")
        .expect("has views")
}

#[test]
fn the_actions_the_ui_blocks_declare_are_listed_with_their_labels_and_whether_they_slice() {
    let mut l = open();
    let a = l.actions();
    let names: Vec<(&str, &str, bool)> = a
        .iter()
        .map(|x| (x.name.as_str(), x.label.as_str(), x.sliced))
        .collect();
    assert_eq!(
        names,
        vec![
            ("exportCsv", "Export CSV", false),
            ("tidy", "Tidy radii", true),
            ("computed", "Bad edit", false)
        ]
    );
}

#[test]
fn a_one_call_action_gives_a_file_and_a_sliced_one_keeps_its_work_between_calls() {
    let mut l = open();
    let (step, work) = l.action_slice("exportCsv", None).expect("runs");
    let Step::Finished(Gives::Text { name, kind, text }) = step else {
        panic!("{step:?}")
    };
    assert_eq!((name.as_str(), kind.as_str()), ("lens.csv", "text/csv"));
    assert!(text.starts_with("radius\n61.5\n"), "{text}");
    assert!(work.is_none());
    let (step, work) = l.action_slice("tidy", None).expect("first slice");
    assert_eq!(step, Step::More(0.5));
    let (step, _) = l.action_slice("tidy", work).expect("second slice");
    let Step::Finished(Gives::Edits(edits)) = step else {
        panic!("{step:?}")
    };
    assert_eq!(edits.len(), 1);
    assert!(edits[0].target.ends_with("surface[0].radius"), "{:?}", edits[0]);
}

#[test]
fn edits_land_as_one_text_edit_and_a_refusal_lists_each_place_with_nothing_written() {
    let mut l = open();
    let (Step::Finished(Gives::Edits(edits)), _) = l.action_slice("tidy", Some(done())).expect("runs") else {
        panic!("edits")
    };
    let c = l.action_commit(&edits).expect("lands");
    let applied = {
        let mut u: Vec<u16> = lens_with_actions().encode_utf16().collect();
        u.splice(c.start as usize..(c.start + c.del) as usize, c.text.iter().copied());
        String::from_utf16(&u).unwrap()
    };
    assert!(
        applied.contains("surface(radius: 60.0") || applied.contains("surface(radius: 60,"),
        "{applied}"
    );
    // two edits to one place: nothing lands, and the line says which
    let both = vec![
        Edit {
            target: edits[0].target.clone(),
            value: "60.0".into(),
        },
        Edit {
            target: edits[0].target.clone(),
            value: "61.0".into(),
        },
    ];
    let refused = l.action_commit(&both).expect_err("refused");
    assert!(refused.iter().any(|r| r.starts_with("H013")), "{refused:?}");
    // a target that is not a place of the Program is refused with its code
    let none = vec![Edit {
        target: "a.nothing".into(),
        value: "1".into(),
    }];
    assert!(l.action_commit(&none).is_err());
}

/// A work record with one slice done, as the first slice leaves it.
fn done() -> bench_eval::Val {
    let mut l = open();
    l.action_slice("tidy", None).expect("first").1.expect("work")
}
