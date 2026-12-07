//! Review probes (rev64b-wb) for the workbench slider commit and Grips: a slider and a Grip held at once.

use wb_abi::schema::event;
use wb_abi::{Event, Patch, RunFile};
use wb_core::live::Commit;
use wb_core::live_bench::LiveBench;
use wb_core::sources::sources_of;

const PAGE: &str = include_str!("../fixtures/plots-page/plots-page.bench");
const PLOTS: &str = include_str!("../fixtures/plots-page/packages/plots/plots.bench");

fn page() -> String {
    PAGE.replace(
        "let stakes = Plots()",
        "let gain = param(2.0, in: 0.0...10.0)\nlet stakes = Plots()\n  .gain(gain)",
    )
    .replace(
        "(2, stakes.view.marks),",
        "(2, stakes.view.marks),\n    (1, .controls),",
    )
}

fn plots() -> String {
    PLOTS
        .replace("  spot: [Spot max 16],", "  gain: Param<f64>,\n  spot: [Spot max 16],")
        .replace(
            "export let benchmarks = Plots()",
            "export let benchmarks = Plots()\n  .gain(param(1.0, in: 0.0...2.0))",
        )
        .replace(
            "{p.name}: {st.marks} marks",
            "{p.name}: {st.marks} marks {p.gain.value}",
        )
}

fn open() -> LiveBench {
    let files = vec![RunFile {
        pkg: 0,
        path: "plots/plots.bench".into(),
        text: plots(),
    }];
    LiveBench::open("plots-page.bench", &page(), sources_of(&files))
        .expect("composes")
        .expect("holds a workbench")
}

fn ev(kind: u32, node: u32, at: [f32; 2], value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: at[0],
        y: at[1],
        box_w: 1000.0,
        box_h: 1000.0,
        value: value.into(),
        under: vec![],
    }
}

fn apply(text: &str, c: &Commit) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out = units[..c.start as usize].to_vec();
    out.extend_from_slice(&c.text);
    out.extend_from_slice(&units[(c.start + c.del) as usize..]);
    String::from_utf16(&out).expect("text")
}

fn handles(patches: &[Patch]) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_DOWN => Some(*id),
            _ => None,
        })
        .collect()
}

fn slider(patches: &[Patch]) -> u32 {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::Attr { id, name, value } if name == "data-slider" && value == "gain" => Some(*id),
            _ => None,
        })
        .expect("a slider")
}

/// A Grip pressed while a slider's drag is in flight: each commit is against the text the editor then holds.
#[test]
fn a_grip_pressed_during_a_slider_drag_commits_against_the_editor_text() {
    let mut b = open();
    let shown = b.show();
    let (hs, sl) = (handles(&shown), slider(&shown));
    let mut editor = b.in_force().to_owned();
    let take = |b: &mut LiveBench, editor: &mut String| {
        if let Some(c) = b.take_commit() {
            assert_eq!(
                c.base_hash,
                wb_abi::text_hash(editor.encode_utf16()),
                "commit is against the editor's text"
            );
            *editor = apply(editor, &c);
        }
    };
    b.event(&ev(event::INPUT, sl, [0.0, 0.0], "5"));
    b.event(&ev(event::POINTER_DOWN, hs[0], [200.0, 500.0], ""));
    take(&mut b, &mut editor);
    b.event(&ev(event::POINTER_MOVE, hs[0], [300.0, 500.0], ""));
    b.frame(0.016);
    b.event(&ev(event::POINTER_UP, hs[0], [300.0, 500.0], ""));
    take(&mut b, &mut editor);
    b.event(&ev(event::CHANGE_VALUE, sl, [0.0, 0.0], "5"));
    take(&mut b, &mut editor);
    assert_eq!(b.in_force(), editor, "the run's text is the editor's");
}

#[test]
fn probe_the_fixture_has_the_slider_and_the_handles() {
    let mut b = open();
    let shown = b.show();
    let _ = slider(&shown);
    assert_eq!(handles(&shown).len(), 4);
}

/// A slider moved while a Grip is held: the editor holds `base` and gets the commits; the run must end on the text the
/// editor then holds.
#[test]
fn a_slider_moved_during_a_grip_drag_leaves_the_run_on_the_text_the_editor_holds() {
    let mut b = open();
    let shown = b.show();
    let (hs, sl) = (handles(&shown), slider(&shown));
    let base = b.in_force().to_owned();
    b.event(&ev(event::POINTER_DOWN, hs[0], [200.0, 500.0], ""));
    b.event(&ev(event::POINTER_MOVE, hs[0], [300.0, 500.0], ""));
    b.frame(0.016);
    assert_ne!(b.in_force(), base, "grip preview in force");
    b.event(&ev(event::INPUT, sl, [0.0, 0.0], "5"));
    b.event(&ev(event::CHANGE_VALUE, sl, [0.0, 0.0], "5"));
    let mut editor = base.clone();
    if let Some(c) = b.take_commit() {
        assert_eq!(
            c.base_hash,
            wb_abi::text_hash(editor.encode_utf16()),
            "commit is against the editor's text"
        );
        editor = apply(&editor, &c);
    }
    b.event(&ev(event::POINTER_UP, hs[0], [300.0, 500.0], ""));
    if let Some(c) = b.take_commit() {
        assert_eq!(
            c.base_hash,
            wb_abi::text_hash(editor.encode_utf16()),
            "commit is against the editor's text"
        );
        editor = apply(&editor, &c);
    }
    assert_eq!(b.in_force(), editor, "the run's text is the editor's");
}
