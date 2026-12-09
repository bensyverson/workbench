//! revA81 probes of f9c950cb (leaf IS9AOD): a retext the run's own `prepare_rebuild_in` refuses releases the Version it
//! just held. The released box must be the only one taken back: a drag in flight keeps the Version its preview stands
//! on, its release still commits, every Version a logged rebuild names stays in the record, and a refused hold of the
//! same files again and again (a new box at a reused address) leaves the held count unchanged. Run under AddressSanitizer
//! as well, since `Owned` hands out its boxes' borrows through `unsafe`.

use super::session_bench_package_write::{camera, files, lensbench};
use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live_bench::LiveBench;

const INIT: &str = "return State(camera: camera(p, p.objdist.value), requested: false)";

fn trapping_init() -> String {
    let lens = lensbench();
    assert!(lens.contains(INIT), "the lens package's init moved");
    lens.replace(
        INIT,
        "let a: [int] = [1]\n    let i: int = a.count + 4\n    return State(camera: camera(p, p.objdist.value), requested: a[i] == 0)",
    )
}

fn control_input(b: &mut LiveBench, label: &str) -> u32 {
    let shown = b.show();
    let at = shown
        .iter()
        .position(|p| matches!(p, Patch::TextNode { text, .. } if text == label))
        .unwrap_or_else(|| panic!("no Control labeled `{label}`"));
    shown[at..]
        .iter()
        .find_map(|p| match p {
            Patch::Create { id, tag, .. } if tag == "input" => Some(*id),
            _ => None,
        })
        .expect("the label has an input")
}

fn event_at(kind: u32, node: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.to_owned(),
        under: vec![],
    }
}

/// Each non-empty version a logged rebuild names is in the record's versions.
fn every_logged_version_recorded(b: &LiveBench) {
    let r = b.record();
    for i in r.inputs.iter().filter(|i| i.kind == wb_run::InputKind::Rebuild) {
        if i.name.is_empty() {
            continue;
        }
        assert!(
            r.versions.iter().any(|v| v.version == i.name),
            "the log names version `{}` and the record holds none",
            i.name
        );
    }
}

#[test]
fn a_refused_retext_files_during_a_drag_keeps_the_drags_version_and_commit() {
    let text = camera();
    let mut b = LiveBench::open("camera.bench", &text, &files(&lensbench()))
        .expect("composes")
        .expect("holds a workbench");
    let node = control_input(&mut b, "Front radius");
    b.event(&event_at(event::INPUT, node, "55"));
    let (held, _) = b.versions_held();
    for _ in 0..8 {
        b.retext_files(&text, &files(&trapping_init()))
            .expect_err("the part cannot build the files");
        assert_eq!(b.versions_held().0, held, "a refused retext changed what is held");
    }
    b.event(&event_at(event::INPUT, node, "56"));
    b.event(&event_at(event::CHANGE_VALUE, node, "56"));
    let last = b
        .record()
        .inputs
        .iter()
        .rfind(|i| i.kind == wb_run::InputKind::Rebuild)
        .map(|i| (i.phase, i.name.clone()));
    assert!(
        matches!(&last, Some((wb_run::Phase::Commit, name)) if !name.is_empty()),
        "the drag's commit on the package files was lost: {last:?}"
    );
    every_logged_version_recorded(&b);
    // a sound edit after refusals and a drag is taken, then refused again, then taken
    for n in 0..4 {
        let fixed = format!("{}\n// touched {n}\n", lensbench());
        b.retext_files(&text, &files(&fixed)).expect("a sound edit is taken");
        b.retext_files(&text, &files(&trapping_init()))
            .expect_err("the part cannot build the files");
        b.event(&event_at(event::INPUT, node, "57"));
        b.event(&event_at(event::CHANGE_VALUE, node, "57"));
    }
    every_logged_version_recorded(&b);
    let _ = b.frame(0.05);
    let _ = b.redraw();
}
