//! A release off the page cancels (Ben, 2026-12-07): the page sends its viewport (`Seen`) with the pointer-up, and the core
//! judges the release by it. A release anywhere in the page commits, whatever view it is outside.

use wb_abi::schema::event;
use wb_abi::{Event, Patch, Seen};
use wb_core::live::Live;

const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

fn pointer(kind: u32, node: u32, at: [f32; 2]) -> Event {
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
        value: String::new(),
        under: vec![],
    }
}

fn first_handle(patches: &[Patch]) -> u32 {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_DOWN => Some(*id),
            _ => None,
        })
        .expect("a handle")
}

/// What the page reports: a viewport 800 pixels wide, the box being 1000.
fn page_800() -> Seen {
    Seen {
        viewport: [0.0, 0.0, 800.0, 1000.0],
    }
}

/// A drag from 400 to 500, released at `release_at`: the release's reply, the text in force after it and before.
fn drag(release_at: f32, seen: Option<&Seen>) -> (wb_core::live::Reply, String, String) {
    let mut live = Live::open("lens.bench", LENS).expect("opens").expect("views");
    let handle = first_handle(&live.show(0));
    let base = live.in_force();
    live.event(&pointer(event::POINTER_DOWN, handle, [400.0, 500.0]));
    live.event(&pointer(event::POINTER_MOVE, handle, [500.0, 500.0]));
    live.tick();
    let up = pointer(event::POINTER_UP, handle, [release_at, 500.0]);
    let reply = match seen {
        Some(s) => live.event_seen(&up, s),
        None => live.event(&up),
    };
    (reply, live.in_force(), base)
}

#[test]
fn a_release_inside_the_page_commits() {
    let (reply, _, _) = drag(700.0, Some(&page_800()));
    assert!(reply.commit.is_some());
}

#[test]
fn a_release_outside_the_view_and_inside_the_page_commits() {
    // the view is the box the event names: 1000 pixels. A release at -50 is left of it, inside a page that reaches -100.
    let wide = Seen {
        viewport: [-100.0, 0.0, 2000.0, 1000.0],
    };
    let (reply, _, _) = drag(-50.0, Some(&wide));
    assert!(reply.commit.is_some());
    let (reply, _, _) = drag(1500.0, Some(&wide));
    assert!(reply.commit.is_some(), "past the box's right edge, inside the page");
}

#[test]
fn a_release_off_the_page_cancels_and_takes_the_preview_back() {
    let (reply, in_force, base) = drag(900.0, Some(&page_800()));
    assert!(
        reply.commit.is_none(),
        "900 is inside the 1000 pixel box and off the 800 pixel page"
    );
    assert_eq!(in_force, base);
}

#[test]
fn an_event_with_no_viewport_commits_wherever_it_is() {
    let (reply, _, _) = drag(900.0, None);
    assert!(reply.commit.is_some());
    let (reply, _, _) = drag(5000.0, None);
    assert!(reply.commit.is_some());
}
