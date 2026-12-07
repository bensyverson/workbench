//! Probes from the independent review (rev59c) of the live views: each is the reproduction of a finding.

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

fn open() -> Live {
    Live::open("lens.bench", LENS).expect("opens").expect("has views")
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

fn pointer(kind: u32, node: u32, at: [f32; 2], id: u32) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: id,
        x: at[0],
        y: at[1],
        box_w: 1000.0,
        box_h: 1000.0,
        value: String::new(),
        under: vec![],
    }
}

#[test]
fn a_second_pointers_press_mid_drag_does_not_change_what_the_commit_is_described_against() {
    let mut live = open();
    let hs = handles(&live.show(0));
    let base = live.in_force();
    live.event(&pointer(event::POINTER_DOWN, hs[0], [400.0, 500.0], 1));
    live.event(&pointer(event::POINTER_MOVE, hs[0], [500.0, 500.0], 1));
    live.tick();
    assert_ne!(live.in_force(), base, "the preview is in force");
    // a second finger lands on a handle: the desk ignores it
    live.event(&pointer(event::POINTER_DOWN, hs[1], [400.0, 500.0], 2));
    let up = live.event(&pointer(event::POINTER_UP, hs[0], [500.0, 500.0], 1));
    let c = up.commit.expect("the first pointer's release commits");
    assert_eq!(
        c.base_hash,
        wb_abi::text_hash(base.encode_utf16()),
        "described against the text the editor holds, not the preview"
    );
}

#[test]
fn choosing_a_view_mid_drag_takes_the_preview_back() {
    let mut live = open();
    let patches = live.show(0);
    let hs = handles(&patches);
    let picker = patches
        .iter()
        .find_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::CHANGE => Some(*id),
            _ => None,
        })
        .expect("a chooser");
    let base = live.in_force();
    live.event(&pointer(event::POINTER_DOWN, hs[0], [400.0, 500.0], 1));
    live.event(&pointer(event::POINTER_MOVE, hs[0], [600.0, 500.0], 1));
    live.tick();
    assert_ne!(live.in_force(), base);
    live.choose(picker, event::CHANGE, 1);
    assert_eq!(
        live.in_force(),
        base,
        "no drag holds the preview, so nothing may keep it in force"
    );
}

// The memory probe of a long drag is `tests/live_memory.rs`, in its own binary: it reads the process's resident size.
