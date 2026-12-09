//! ver80: a fresh verifier's probes of 893eadf6, which decides whether an up lands from the holds of the kept log
//! (`live/holds.rs` `LogHolds`, `live/controls.rs` `lets_go_of_nothing`) instead of the marks a branch left.

use wb_abi::Event;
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

/// up_by_state.rs's deck: four notes on keys and MIDI channel 1 from note 60, two pad buttons on gamepad 0 and 1.
const DECK: &str = r#"bench 1
use view { Node, View, el, text }

record Notes { index: int in 0...127, on: bool, velocity: f64 in 0...1 }
record Pads { a: bool, b: bool }
record State { held: int, a: bool, b: bool }
pub builder Synth { n: f64 in 0...1 = 0.5 }
pub language Synth {
  fn clock(p: Synth) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Synth) -> State { return State(held: 0, a: false, b: false) }
  fn step(st: inout State, p: Synth, notes: [Notes max 8], pads: [Pads max 4]) {
    for n in notes {
      if n.on { st.held += 1 } else { st.held -= 1 }
    }
    for l in pads {
      st.a = l.a
      st.b = l.b
    }
  }
}
pub let synth = Synth().n(0.5)

pub ui Synth {
  control notes = .triggers(count: 4, first: 60, keys: [.keyA, .keyS, .keyD, .keyF], midi: .(channel: 1))
  control pads = .buttons(keys: [[.keyJ], [.keyK]], gamepad: [0, 1])
  /// Board
  /// A readout.
  fn board(st: State, p: Synth, v: View) -> Node {
    return el(.div, .(), [text("held {st.held}")])
  }
}
"#;

struct Deck {
    live: Live,
    ms: u32,
}

impl Deck {
    fn open() -> Deck {
        let mut live = Live::open("deck.bench", DECK).expect("opens").expect("views");
        live.show(0);
        live.event(&ev(event::GESTURE, ""));
        Deck { live, ms: 10 }
    }

    fn midi(&mut self, note: u8, down: bool) {
        self.ms += 1;
        let status = if down { 144 } else { 128 };
        let value = format!(r#"{{"t": {}, "bytes": [{status}, {note}, 100]}}"#, self.ms);
        self.live.event(&ev(event::MIDI, &value));
    }

    fn key(&mut self, code: &str, down: bool) {
        self.live
            .event(&ev(if down { event::KEY_DOWN } else { event::KEY_UP }, code));
    }

    fn pad(&mut self, a: bool, b: bool) {
        self.ms += 1;
        let value = format!(r#"{{"t": {}, "buttons": [{a}, {b}], "axes": []}}"#, self.ms);
        self.live.event(&ev(event::GAMEPAD, &value));
    }

    fn play(&mut self, frames: usize) {
        for _ in 0..frames {
            self.live.frame(0.05);
        }
    }

    /// The notes records, as (note, on).
    fn notes(&self) -> Vec<(i64, bool)> {
        self.live
            .log_from(0)
            .iter()
            .filter(|i| i.name == "notes")
            .map(|i| {
                let n = i
                    .json_value()
                    .get("index")
                    .and_then(wb_base::Value::as_f64)
                    .unwrap_or(-1.0) as i64;
                (n, matches!(i.json_value().get("on"), Some(wb_base::Value::Bool(true))))
            })
            .collect()
    }

    /// The pads records, as (a, b).
    fn pads(&self) -> Vec<(bool, bool)> {
        self.live
            .log_from(0)
            .iter()
            .filter(|i| i.name == "pads")
            .map(|i| {
                let b = |k: &str| matches!(i.json_value().get(k), Some(wb_base::Value::Bool(true)));
                (b("a"), b("b"))
            })
            .collect()
    }

    /// The program's count of held notes after the log: every on adds one, every off takes one.
    fn held_count(&self) -> i64 {
        self.notes().iter().map(|&(_, on)| if on { 1 } else { -1 }).sum()
    }
}

/// A MIDI note on sent twice (a retrigger, or a second keyboard merged in), then two offs, at the live head with no
/// seek ever made: the player takes the second on as a second holder of a held place (no record), so the log holds one
/// press and one release, and the program's count returns to zero (no off is wrongly swallowed).
#[test]
fn a_doubled_midi_note_on_and_its_two_offs_log_one_press_and_one_release() {
    let mut d = Deck::open();
    d.play(4);
    d.midi(60, true);
    d.midi(60, true);
    d.play(2);
    d.midi(60, false);
    d.midi(60, false);
    assert_eq!(d.notes(), vec![(60, true), (60, false)]);
}

/// The same doubling by a key and a MIDI note on one place: one press and one release, whichever lets go first.
#[test]
fn a_key_and_a_midi_note_on_one_place_log_one_press_and_one_release() {
    let mut d = Deck::open();
    d.play(4);
    d.key("KeyA", true);
    d.midi(60, true);
    d.play(2);
    d.key("KeyA", false);
    d.midi(60, false);
    assert_eq!(d.notes(), vec![(60, true), (60, false)]);
}

/// A pad reading that presses `b` while letting go of `a`, from before `a`'s press: it presses a place, so it is no up
/// and lands (branching); the log ends with `b` down and `a` up.
#[test]
fn a_pad_reading_that_presses_one_button_and_lets_go_of_another_lands() {
    let mut d = Deck::open();
    d.play(10);
    d.pad(true, false);
    d.play(10);
    d.live.seek(at(0.25));
    assert!(d.live.holds_later());
    d.pad(false, true);
    assert!(!d.live.holds_later(), "the press of b did not branch");
    assert_eq!(d.pads(), vec![(false, true)], "{:?}", d.pads());
}

/// A key held down across a seek back to before its press; play then moves the press out of the later history into
/// the kept log, so the key's up lets go of a place the kept log holds: it lands and branches.
#[test]
fn an_up_after_play_moves_its_press_into_the_kept_log_lands() {
    let mut d = Deck::open();
    d.play(10);
    d.key("KeyA", true); // ~0.5
    d.play(20);
    d.live.seek(at(0.25));
    assert!(d.live.holds_later());
    d.play(10); // past the press, still inside the later history
    assert!(d.live.holds_later());
    d.key("KeyA", false);
    assert!(!d.live.holds_later(), "the up of a held place kept the history");
    assert_eq!(d.notes(), vec![(60, true), (60, false)]);
}

/// The same with a forward seek instead of play: the seek's replay moves the press into the kept log.
#[test]
fn an_up_after_a_forward_seek_moves_its_press_into_the_kept_log_lands() {
    let mut d = Deck::open();
    d.play(10);
    d.key("KeyA", true);
    d.play(20);
    d.live.seek(at(0.25));
    // read the holds here, so the forward seek must grow what was read
    d.key("KeyS", false);
    d.live.seek(at(1.0));
    assert!(d.live.holds_later());
    d.key("KeyA", false);
    assert!(!d.live.holds_later(), "the up of a held place kept the history");
    assert_eq!(d.notes(), vec![(60, true), (60, false)]);
}

/// A seek to the very start: the kept log holds nothing, so a held key's up logs nothing and keeps the history. Back at
/// the head, the history's press is followed by the release the person made while scrubbed (1kLYl3).
#[test]
fn an_up_right_after_a_seek_to_the_start_is_swallowed() {
    let mut d = Deck::open();
    d.play(10);
    d.key("KeyA", true);
    d.play(20);
    d.live.seek(at(0.0));
    assert!(d.live.holds_later());
    d.key("KeyA", false);
    assert!(d.live.holds_later(), "an up of nothing branched");
    assert_eq!(d.notes(), vec![], "the kept log at 0 holds no record");
    // the history still holds the press: play it back to its end, where the key's release is appended
    d.live.seek(at(d.live.timeline().expect("a timeline").top));
    assert_eq!(d.notes(), vec![(60, true), (60, false)]);
}

/// A held key, a seek back (reading the holds there with another key's up), then a seek to the very end: the kept
/// log holds the press again, so the up lands as its one release, with nothing to branch.
#[test]
fn an_up_right_after_a_seek_back_to_the_end_lands() {
    let mut d = Deck::open();
    d.play(10);
    d.key("KeyA", true);
    d.play(20);
    let top = d.live.timeline().expect("a timeline").top;
    d.live.seek(at(0.25));
    d.key("KeyS", false); // swallowed, after reading the holds at 0.25
    d.live.seek(at(top));
    assert!(!d.live.holds_later());
    d.key("KeyA", false);
    assert_eq!(d.notes(), vec![(60, true), (60, false)]);
}

/// A held key, a seek back to before its press, and its up there (swallowed: the kept log holds nothing), then a seek
/// back to the end: the history's press is in the kept log again, and no key is down, so the run appends its release
/// at the head (1kLYl3, ruling of session 80; `hold80_head_releases.rs` covers the rest).
#[test]
fn a_hold_let_go_of_while_scrubbed_is_let_go_of_back_at_the_head() {
    let mut d = Deck::open();
    d.play(10);
    d.key("KeyA", true);
    d.play(20);
    let top = d.live.timeline().expect("a timeline").top;
    d.live.seek(at(0.25));
    d.key("KeyA", false);
    d.live.seek(at(top));
    assert!(!d.live.holds_later());
    d.play(10);
    assert_eq!(
        d.held_count(),
        0,
        "no key is down, yet the log holds note 60: {:?}",
        d.notes()
    );
}

/// A recovery's replay logs inputs past the run's own play: a fresh run that replays a press holds it, so the up (a
/// MIDI note off, which needs no key state the fresh page lacks) lands.
#[test]
fn an_up_after_a_replay_that_logs_its_press_lands() {
    let mut a = Deck::open();
    a.play(10);
    a.midi(60, true);
    a.play(4);
    let inputs = a.live.log_from(0);
    let mut b = Deck::open();
    b.live.replay(&inputs).expect("replays");
    b.midi(60, false);
    assert_eq!(b.notes(), vec![(60, true), (60, false)]);
}
