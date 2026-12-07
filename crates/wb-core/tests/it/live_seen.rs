//! A release outside what the page sees of the view cancels, as kit/page does (leaf p8UBsO): the page sends `Seen` with the
//! pointer-up, and the core judges the release by it instead of by the marked box alone.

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

/// What the page sees: 800 of the 1000 pixels the marked box is, the rest cut off by a scrolling cell.
fn seen_800() -> Seen {
    Seen {
        view: [0.0, 0.0, 800.0, 1000.0],
        overflow: [0.0, 0.0, 1000.0, 1000.0],
        area: None,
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
fn a_release_inside_what_the_page_sees_commits() {
    let (reply, _, _) = drag(700.0, Some(&seen_800()));
    assert!(reply.commit.is_some());
}

#[test]
fn a_release_in_the_part_of_the_box_the_page_cannot_see_cancels_and_takes_the_preview_back() {
    let (reply, in_force, base) = drag(900.0, Some(&seen_800()));
    assert!(
        reply.commit.is_none(),
        "900 is inside the 1000 pixel box and outside the 800 seen"
    );
    assert_eq!(in_force, base);
}

#[test]
fn an_event_with_nothing_seen_is_judged_by_the_marked_box_as_before() {
    let (reply, _, _) = drag(900.0, None);
    assert!(reply.commit.is_some());
}

#[test]
fn a_framed_view_is_judged_by_its_own_box_not_the_overflow_one() {
    let wide = Seen {
        view: [0.0, 0.0, 800.0, 1000.0],
        overflow: [0.0, 0.0, 5000.0, 5000.0],
        area: None,
    };
    let (reply, _, _) = drag(900.0, Some(&wide));
    assert!(reply.commit.is_none(), "the lens's view has a frame");
}
