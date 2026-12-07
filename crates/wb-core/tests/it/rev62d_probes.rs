//! rev62d's probes of the views-as-panes commit (6d3a7478). A probe that is green says what was checked and found sound;
//! one marked `red_probe_` and ignored is a finding the author has not fixed yet.

use wb_abi::schema::event;
use wb_abi::{Event, Frame, Request, RunJob, RunReport};
use wb_core::Session;
use wb_core::live::Live;
use wb_core::page;

const DOC: &str = "bench 1\nfn one() -> int { return 1 }\n";

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn opened(name: &str) -> (Session, f64) {
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load(name, &units(DOC), 0.0);
    (s, 0.0)
}

fn report(s: &mut Session, now: &mut f64, views: Option<&[&str]>) -> Frame {
    let at = s.text_units().len();
    s.edit(at, at, &units("\n"), *now).expect("an edit");
    *now += 300.0;
    let f = s.tick(*now).expect("due");
    let job = f
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Run { bytes, .. } => Some(RunJob::decode(bytes).expect("a job")),
            _ => None,
        })
        .expect("a run request");
    let r = RunReport {
        job: job.job,
        views: views.map(|v| v.iter().map(|n| (*n).to_owned()).collect()),
        ..RunReport::default()
    };
    s.apply_report(&r.encode()).expect("a report").expect("current")
}

fn pane_id(s: &Session, title: &str) -> u32 {
    s.dock()
        .panes()
        .iter()
        .find(|p| p.title == title)
        .unwrap_or_else(|| panic!("no pane {title}"))
        .id
}

/// Two names whose pane ids the hash gives alike (30 bits: about 2^15 names find a pair).
fn colliding_pair() -> (String, String) {
    let mut seen = std::collections::HashMap::new();
    for i in 0u32.. {
        let n = format!("v{i}");
        if let Some(other) = seen.insert(page::view_pane_id(&n), n.clone()) {
            return (other, n);
        }
    }
    unreachable!()
}

#[test]
fn views_never_take_a_fixed_panes_id() {
    for i in 0..200_000u32 {
        let id = page::view_pane_id(&format!("n{i}"));
        assert!(id >= 1 << 30, "{id}");
    }
}

#[test]
fn a_hostile_views_count_is_refused_without_allocating() {
    let mut bytes = RunReport::default().encode();
    let n = bytes.len();
    bytes[n - 8..n - 4].copy_from_slice(&1u32.to_le_bytes());
    bytes[n - 4..].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(RunReport::decode(&bytes).is_err());
}

#[test]
fn colliding_names_get_distinct_ids() {
    let (a, b) = colliding_pair();
    let (mut s, mut now) = opened("x.bench");
    report(&mut s, &mut now, Some(&[&a, &b]));
    assert_ne!(pane_id(&s, &a), pane_id(&s, &b));
}

/// A collision makes a pane's id depend on the order of the list: a person's arrangement saved for `a` is found under
/// `b`'s title after the two swap in the text.
#[test]
fn red_probe_a_colliding_name_keeps_its_id_when_the_views_reorder() {
    let (a, b) = colliding_pair();
    let (mut s, mut now) = opened("x.bench");
    report(&mut s, &mut now, Some(&[&a, &b]));
    let (ia, ib) = (pane_id(&s, &a), pane_id(&s, &b));
    report(&mut s, &mut now, Some(&[&b, &a]));
    assert_eq!((pane_id(&s, &a), pane_id(&s, &b)), (ia, ib));
}

/// A Program that no longer checks keeps the last good panes (by design); loading another file must not carry the first
/// one's views into it.
#[test]
fn red_probe_loading_another_file_drops_the_old_programs_views() {
    let (mut s, mut now) = opened("a.bench");
    report(&mut s, &mut now, Some(&["alpha"]));
    s.load("b.bench", &units("bench 1\nfn (\n"), now);
    report(&mut s, &mut now, None);
    let titles: Vec<String> = s.dock().panes().iter().map(|p| p.title.clone()).collect();
    assert!(
        !titles.contains(&"alpha".to_owned()),
        "alpha carried into b.bench: {titles:?}"
    );
}

#[test]
fn a_release_on_another_views_node_still_ends_the_drag_of_the_view_that_began_it() {
    let lens = include_str!("../../../../examples/lens-bench-live/lens.bench");
    let mut live = Live::open("lens.bench", lens).expect("opens").expect("views");
    let shown = live.show(0);
    let handle = shown
        .iter()
        .find_map(|p| match p {
            wb_abi::Patch::Listen { id, event: e } if *e == event::POINTER_DOWN => Some(*id),
            _ => None,
        })
        .expect("a handle");
    let other = wb_abi::schema::VIEW_NODE_BASE + (wb_core::live::FIRST_VIEW_SLOT + 1) * wb_abi::schema::VIEW_NODE_SPAN;
    let ev = |kind, node, target, x: f32| Event {
        node,
        target,
        kind,
        mods: 0,
        pointer: 1,
        x,
        y: 500.0,
        box_w: 1000.0,
        box_h: 1000.0,
        value: String::new(),
        under: vec![],
    };
    live.event(&ev(event::POINTER_DOWN, handle, handle, 400.0));
    live.event(&ev(event::POINTER_MOVE, handle, handle, 500.0));
    live.tick();
    let up = live.event(&ev(event::POINTER_UP, handle, other, 500.0));
    assert!(up.commit.is_some(), "the drag still commits");
}
