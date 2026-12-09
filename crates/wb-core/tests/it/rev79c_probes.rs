//! rev79c: an independent review's probes of the fail-closed release a branch from a scrubbed moment makes (abb69748)
//! and of the editor core's refusal path (7f6db708).

use wb_abi::Event;
use wb_abi::Patch;
use wb_abi::schema::event;
use wb_core::live::Live;
use wb_run::Seconds;

fn ev(kind: u32, value: &str) -> Event {
    Event {
        node: 0,
        target: 0,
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

fn at(t: f64) -> Seconds {
    Seconds::from_f64(t).expect("seconds")
}

/// Every readout text a reply drew.
fn said(patches: &[Patch]) -> Vec<String> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

const HOLD: &str = r#"bench 1
use view { Node, View, el, text }

record Notes { index: int in 0...127, on: bool, velocity: f64 in 0...1 }
record State { held: int, played: int }
pub builder Synth { n: f64 in 0...1 = 0.5 }
pub language Synth {
  fn clock(p: Synth) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Synth) -> State { return State(held: 0, played: 0) }
  fn step(st: inout State, p: Synth, notes: [Notes max 8]) {
    for n in notes {
      if n.on { st.held += 1
        st.played += 1 } else { st.held -= 1 }
    }
  }
}
pub let synth = Synth().n(0.5)

pub ui Synth {
  control notes = .triggers(count: 4, first: 60, keys: [.keyA, .keyS, .keyD, .keyF], midi: .(channel: 1))
  /// Board
  /// A readout.
  fn board(st: State, p: Synth, v: View) -> Node {
    return el(.div, .(), [text("held {st.held} played {st.played}")])
  }
}
"#;

struct Probe {
    live: Live,
    seen: Vec<String>,
}

impl Probe {
    fn open() -> Probe {
        let mut live = Live::open("h.bench", HOLD).expect("opens").expect("views");
        live.show(0);
        live.event(&ev(event::GESTURE, ""));
        Probe { live, seen: Vec::new() }
    }
    fn key(&mut self, down: bool, code: &str) {
        let r = self
            .live
            .event(&ev(if down { event::KEY_DOWN } else { event::KEY_UP }, code));
        self.seen.extend(said(&r.patches));
    }
    fn play(&mut self, frames: usize) {
        for _ in 0..frames {
            let r = self.live.frame(0.05);
            self.seen.extend(said(&r.patches));
        }
    }
    fn seek(&mut self, t: f64) {
        let p = self.live.seek(at(t));
        self.seen.extend(said(&p));
    }
    /// The run's log, as (Control, index, on) of each `notes` record.
    fn notes(&self) -> Vec<(f64, bool)> {
        self.live
            .log_from(0)
            .iter()
            .filter(|i| i.name == "notes")
            .filter_map(|i| {
                Some((
                    i.value.get("index")?.as_f64()?,
                    matches!(i.value.get("on"), Some(wb_base::Value::Bool(true))),
                ))
            })
            .collect()
    }
}

/// Whether every release in `log` lets go of a place the log holds, and every place ends up: the brief's invariant.
fn releases_match_presses(log: &[(f64, bool)]) -> Result<(), String> {
    let mut on: std::collections::BTreeSet<i64> = Default::default();
    for (i, down) in log {
        let k = *i as i64;
        if *down {
            on.insert(k);
        } else if !on.remove(&k) {
            return Err(format!("a release of {k} with no press: {log:?}"));
        }
    }
    Ok(())
}

/// F1: a key held across a branch the kept log released (its `branch_released` mark), then a second seek: the seek
/// clears the mark (`clocked.rs` `seek_to`), so the key's physical up logs a release of a place the kept log no
/// longer holds. Here the second seek lands after the branch, still scrubbed: the up branches and logs `held -1`.
#[test]
#[ignore = "red probe for Nnfj9g: a seek clears a released mark (rev79c F1)"]
fn red_probe_a_seek_after_a_branch_unmarks_a_released_hold_so_its_up_logs_a_release_with_no_press() {
    let mut p = Probe::open();
    p.play(20);
    p.key(true, "KeyA");
    p.play(10);
    // the kept log holds A here, and A is still down on the page
    p.seek(1.25);
    assert!(p.live.holds_later());
    // S branches: the kept log's A is released, and A marked for its up
    p.key(true, "KeyS");
    assert!(!p.live.holds_later());
    p.play(4);
    p.key(false, "KeyS");
    p.play(10);
    // a second scrub, to after the branch's release of A
    let top = p.live.timeline().expect("a timeline").top;
    p.seek(top - 0.25);
    assert!(p.live.holds_later());
    p.key(false, "KeyA");
    assert!(!p.seen.iter().any(|s| s.contains("held -")), "{:?}", p.seen);
    releases_match_presses(&p.notes()).unwrap();
}

/// F1, the same at the live head: the second seek goes back to the top, and A's up is simply logged.
#[test]
#[ignore = "red probe for Nnfj9g: a seek clears a released mark (rev79c F1)"]
fn red_probe_a_seek_back_to_the_head_after_a_branch_unmarks_a_released_hold() {
    let mut p = Probe::open();
    p.play(20);
    p.key(true, "KeyA");
    p.play(10);
    p.seek(1.25);
    p.key(true, "KeyS");
    p.play(4);
    p.key(false, "KeyS");
    p.play(10);
    let top = p.live.timeline().expect("a timeline").top;
    p.seek(top - 0.25);
    p.seek(top);
    assert!(!p.live.holds_later());
    p.key(false, "KeyA");
    assert!(!p.seen.iter().any(|s| s.contains("held -")), "{:?}", p.seen);
    releases_match_presses(&p.notes()).unwrap();
}

/// F2 (a branch suppressed): an orphan mark outlives a seek by design, but here the seek goes back to where the kept
/// log does hold the place (an earlier press of it). The up of a place the kept log holds is a real input (the chord
/// test's seek, then up, branches), yet the stale orphan mark swallows it and the history stays.
#[test]
#[ignore = "red probe for Nnfj9g: an orphan mark outlives a seek (rev79c F2)"]
fn red_probe_an_orphan_mark_swallows_the_up_of_a_place_the_kept_log_holds_after_a_seek() {
    let mut p = Probe::open();
    p.play(10);
    p.key(true, "KeyA"); // ~0.5
    p.play(6);
    p.key(false, "KeyA"); // ~0.8
    p.play(8);
    p.key(true, "KeyA"); // ~1.2, still down from here
    p.play(8);
    p.seek(1.0);
    // D branches: A is held only by the discarded part, so it is marked an orphan
    p.key(true, "KeyD");
    p.key(false, "KeyD");
    p.play(4);
    // back to where the kept log holds A (its first press)
    p.seek(0.6);
    assert!(p.live.holds_later());
    p.key(false, "KeyA");
    assert!(
        !p.live.holds_later(),
        "the up of a place the kept log holds was swallowed and kept the history"
    );
    releases_match_presses(&p.notes()).unwrap();
}

/// Sound, kept as a check of the brief's hunt: a MIDI note-off of a place only a key held in the discarded part is
/// swallowed (one place, whatever device holds it), and a MIDI note-on of it lands.
#[test]
fn a_midi_note_of_a_place_a_key_held_in_the_discarded_part_is_that_place() {
    let mut p = Probe::open();
    p.play(20);
    p.key(true, "KeyA");
    p.play(10);
    p.seek(0.5);
    p.key(true, "KeyS");
    let midi = |on: bool| {
        ev(
            event::MIDI,
            &format!(r#"{{"t": 10, "bytes": [{}, 60, 100]}}"#, if on { 144 } else { 128 }),
        )
    };
    p.seen.clear();
    let r = p.live.event(&midi(false));
    p.seen.extend(said(&r.patches));
    p.play(2);
    assert!(!p.seen.iter().any(|s| s.contains("held 0")), "{:?}", p.seen);
    let r = p.live.event(&midi(true));
    p.seen.extend(said(&r.patches));
    assert!(p.seen.iter().any(|s| s == "held 2 played 2"), "{:?}", p.seen);
    releases_match_presses(&p.notes()).unwrap();
}
