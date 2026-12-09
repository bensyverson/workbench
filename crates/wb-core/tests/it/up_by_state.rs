//! Nnfj9g: whether an up lands is decided by the kept log's state, not by marks a branch left (ruling of session 79).
//! An up (a record that presses nothing) is swallowed, logging nothing and branching nothing, whenever the kept log at
//! the point it applies holds none of the places it lets go of; otherwise it lands, and branches if made from an
//! earlier point. Each case runs for a triggers Control's keys, its MIDI notes, and a buttons Control's gamepad.

use std::collections::BTreeSet;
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

/// Four notes on keys A, S, D, F and on MIDI channel 1 from note 60, and two pad buttons on gamepad buttons 0 and 1.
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

/// The device an act is made with.
#[derive(Clone, Copy, Debug)]
enum Via {
    /// A triggers Control's key: A for place 0, S for place 1.
    Key,
    /// A MIDI note: 60 for place 0, 61 for place 1.
    Midi,
    /// A buttons Control's gamepad: button 0 for place 0 (`a`), 1 for place 1 (`b`).
    Pad,
}

const VIAS: [Via; 3] = [Via::Key, Via::Midi, Via::Pad];

struct Deck {
    live: Live,
    via: Via,
    ms: u32,
    pad: [bool; 2],
}

impl Deck {
    fn open(via: Via) -> Deck {
        let mut live = Live::open("deck.bench", DECK).expect("opens").expect("views");
        live.show(0);
        live.event(&ev(event::GESTURE, ""));
        Deck {
            live,
            via,
            ms: 10,
            pad: [false, false],
        }
    }

    /// Place `place` goes down or up on the device.
    fn act(&mut self, place: usize, down: bool) {
        self.ms += 1;
        let e = match self.via {
            Via::Key => ev(
                if down { event::KEY_DOWN } else { event::KEY_UP },
                ["KeyA", "KeyS"][place],
            ),
            Via::Midi => ev(
                event::MIDI,
                &format!(
                    r#"{{"t": {}, "bytes": [{}, {}, 100]}}"#,
                    self.ms,
                    if down { 144 } else { 128 },
                    60 + place
                ),
            ),
            Via::Pad => {
                self.pad[place] = down;
                ev(
                    event::GAMEPAD,
                    &format!(
                        r#"{{"t": {}, "buttons": [{}, {}], "axes": []}}"#,
                        self.ms, self.pad[0], self.pad[1]
                    ),
                )
            }
        };
        self.live.event(&e);
    }

    /// The pad reading the page sends unprompted (its first, or a resend): the pad as it is.
    fn pad_reading(&mut self) {
        self.ms += 1;
        let e = ev(
            event::GAMEPAD,
            &format!(
                r#"{{"t": {}, "buttons": [{}, {}], "axes": []}}"#,
                self.ms, self.pad[0], self.pad[1]
            ),
        );
        self.live.event(&e);
    }

    fn play(&mut self, frames: usize) {
        for _ in 0..frames {
            self.live.frame(0.05);
        }
    }

    fn seek(&mut self, t: f64) {
        self.live.seek(at(t));
    }

    /// The log's records of the deck's places, as (place, down), whichever Control logged them: a pads record is one
    /// entry for each button whose state it changes from the record before.
    fn edges(&self) -> Vec<(usize, bool)> {
        let mut out = Vec::new();
        let mut pads = [false, false];
        for i in self.live.log_from(0) {
            match i.name.as_str() {
                "notes" => {
                    let Some(index) = i.json_value().get("index").and_then(wb_base::Value::as_f64) else {
                        continue;
                    };
                    let on = matches!(i.json_value().get("on"), Some(wb_base::Value::Bool(true)));
                    // the place, counted from the first note
                    out.push((index as usize - 60, on));
                }
                "pads" => {
                    for (n, b) in ["a", "b"].iter().enumerate() {
                        let now = matches!(i.json_value().get(b), Some(wb_base::Value::Bool(true)));
                        if now != pads[n] {
                            out.push((n, now));
                        }
                        pads[n] = now;
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// How many records of the deck's Controls the log holds.
    fn records(&self) -> usize {
        self.live
            .log_from(0)
            .iter()
            .filter(|i| i.name == "notes" || i.name == "pads")
            .count()
    }

    /// Every record of a pads Control that changes no button is a release of nothing; every notes release lets go of a
    /// place the log holds.
    fn releases_match_presses(&self) -> Result<(), String> {
        let log = self.live.log_from(0);
        let mut on: BTreeSet<usize> = Default::default();
        let mut pads = [false, false];
        for i in &log {
            match i.name.as_str() {
                "notes" => {
                    let k = i
                        .json_value()
                        .get("index")
                        .and_then(wb_base::Value::as_f64)
                        .unwrap_or(-1.0) as usize;
                    if matches!(i.json_value().get("on"), Some(wb_base::Value::Bool(true))) {
                        on.insert(k);
                    } else if !on.remove(&k) {
                        return Err(format!("a release of note {k} with no press: {:?}", self.edges()));
                    }
                }
                "pads" => {
                    let now = ["a", "b"].map(|b| matches!(i.json_value().get(b), Some(wb_base::Value::Bool(true))));
                    let lets_go = (0..2).any(|n| pads[n] && !now[n]);
                    let presses = (0..2).any(|n| now[n]);
                    if !presses && !lets_go {
                        return Err(format!("a pads release of nothing: {:?}", i.json_value()));
                    }
                    pads = now;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// An up of a place nothing ever pressed, at the live head with no history: nothing to let go of, so nothing logged.
#[test]
fn an_unheld_up_at_the_live_head_with_no_history_logs_nothing() {
    for via in VIAS {
        let mut d = Deck::open(via);
        d.play(10);
        match via {
            // a gamepad's first reading with nothing down is the up of every button
            Via::Pad => d.pad_reading(),
            _ => d.act(0, false),
        }
        assert!(!d.live.holds_later(), "{via:?}");
        assert_eq!(d.records(), 0, "{via:?}: an up of nothing was logged: {:?}", d.edges());
    }
}

/// F1 for every trigger device: a place held across a branch is released by the branch; a later seek, to a point
/// after that release, leaves the kept log holding nothing there, so the place's up logs nothing and keeps the
/// history.
#[test]
fn the_up_of_a_place_a_branch_released_logs_nothing_after_another_seek() {
    for via in [Via::Key, Via::Midi] {
        let mut d = Deck::open(via);
        d.play(20);
        d.act(0, true);
        d.play(10);
        d.seek(1.25);
        assert!(d.live.holds_later(), "{via:?}");
        // place 1 branches: the kept log's place 0 is released for the page
        d.act(1, true);
        assert!(!d.live.holds_later(), "{via:?}");
        d.play(4);
        d.act(1, false);
        d.play(10);
        let top = d.live.timeline().expect("a timeline").top;
        d.seek(top - 0.25);
        assert!(d.live.holds_later(), "{via:?}");
        let before = d.records();
        d.act(0, false);
        assert!(d.live.holds_later(), "{via:?}: an up of nothing branched");
        assert_eq!(
            d.records(),
            before,
            "{via:?}: an up of nothing was logged: {:?}",
            d.edges()
        );
        d.releases_match_presses().unwrap_or_else(|e| panic!("{via:?}: {e}"));
    }
}

/// F1 for a pad: a buttons record spells every button, so the press of `b` that branches presses `a` again (the
/// branch releases `a`, the chord's other button, and the input holds it down as the pad does). After another seek the
/// kept log holds `a`, so its up is a real input there: it lands, branches, and is `a`'s one release after that press.
#[test]
fn the_pad_up_of_a_button_a_branching_press_held_again_lands_after_another_seek() {
    let mut d = Deck::open(Via::Pad);
    d.play(20);
    d.act(0, true);
    d.play(10);
    d.seek(1.25);
    d.act(1, true);
    assert!(!d.live.holds_later());
    d.play(4);
    d.act(1, false);
    d.play(10);
    let top = d.live.timeline().expect("a timeline").top;
    d.seek(top - 0.25);
    assert!(d.live.holds_later());
    d.act(0, false);
    assert!(!d.live.holds_later(), "the up of a held button kept the history");
    assert_eq!(d.edges().last(), Some(&(0, false)), "{:?}", d.edges());
    d.releases_match_presses().unwrap();
}

/// F2 for every device: after a branch, a seek back to where the kept log holds a place makes the place's up a real
/// input there: it lands and branches, whatever an earlier branch discarded.
#[test]
fn the_up_of_a_place_the_kept_log_holds_after_a_seek_lands_and_branches() {
    for via in VIAS {
        let mut d = Deck::open(via);
        d.play(10);
        d.act(0, true); // ~0.5
        d.play(6);
        d.act(0, false); // ~0.8
        d.play(8);
        d.act(0, true); // ~1.2, still down from here
        d.play(8);
        d.seek(1.0);
        // place 1 branches: place 0 is held only by the discarded part
        d.act(1, true);
        d.act(1, false);
        d.play(4);
        d.seek(0.6);
        assert!(d.live.holds_later(), "{via:?}");
        d.act(0, false);
        assert!(
            !d.live.holds_later(),
            "{via:?}: the up of a held place kept the history"
        );
        assert_eq!(d.edges().last(), Some(&(0, false)), "{via:?}: {:?}", d.edges());
        d.releases_match_presses().unwrap_or_else(|e| panic!("{via:?}: {e}"));
    }
}

/// A place pressed and let go of, a seek to before the press, and the place pressed again there: the press branches,
/// and its up lands as the one release of the one press the log keeps.
#[test]
fn a_place_pressed_again_after_a_seek_to_before_its_press_is_released_once() {
    for via in VIAS {
        let mut d = Deck::open(via);
        d.play(10);
        d.act(0, true);
        d.play(6);
        d.act(0, false);
        d.play(10);
        d.seek(0.25);
        d.act(0, true);
        assert!(!d.live.holds_later(), "{via:?}");
        d.play(4);
        d.act(0, false);
        assert_eq!(d.edges(), vec![(0, true), (0, false)], "{via:?}");
        d.releases_match_presses().unwrap_or_else(|e| panic!("{via:?}: {e}"));
    }
}

/// A place still down across two seeks, each to after its press: the kept log holds it at the scrubbed point, so its
/// up lands there and branches, and a fresh press and up after it are real.
#[test]
fn a_place_held_across_two_seeks_lets_go_where_the_kept_log_holds_it() {
    for via in VIAS {
        let mut d = Deck::open(via);
        d.play(10);
        d.act(0, true);
        d.play(20);
        // the kept log holds place 0 at 1.0, and the page still holds it down
        d.seek(1.0);
        d.seek(0.75);
        assert!(d.live.holds_later(), "{via:?}");
        d.act(0, false);
        assert!(
            !d.live.holds_later(),
            "{via:?}: the up of a held place kept the history"
        );
        d.play(4);
        d.act(0, true);
        d.play(4);
        d.act(0, false);
        assert_eq!(d.edges(), vec![(0, true), (0, false), (0, true), (0, false)], "{via:?}");
        d.releases_match_presses().unwrap_or_else(|e| panic!("{via:?}: {e}"));
    }
}

/// A pads record that lets go of a held button and of one already up lands, letting go of the held one: a record
/// spells every button, so the up button's `false` changes nothing.
#[test]
fn a_pads_up_that_lets_go_of_a_held_button_and_an_unheld_one_lands() {
    let mut d = Deck::open(Via::Pad);
    d.play(10);
    d.act(0, true);
    d.play(10);
    d.seek(0.25);
    // the press of a is in the later history: the kept log holds neither button, so a's up is swallowed
    d.act(0, false);
    assert!(d.live.holds_later());
    // b goes down and up: the press branches, and the up ({a: false, b: false}) lands
    d.act(1, true);
    assert!(!d.live.holds_later());
    d.act(1, false);
    assert_eq!(d.edges(), vec![(1, true), (1, false)]);
    d.releases_match_presses().unwrap();
}

/// A buttons Control's button held by a key and the pad together is one hold, not two (leaf 1D6wCS, the ruling of session
/// 80): the pad's press tells the run nothing the key's press did not, the pad's up cuts nothing while the key holds it, and
/// only the key's up is the release. Key J is the `pads` Control's first button.
#[test]
fn a_button_held_by_a_key_and_the_pad_is_released_by_the_key_its_last_holder() {
    let mut d = Deck::open(Via::Key);
    d.play(4);
    d.live.event(&ev(event::KEY_DOWN, "KeyJ")); // key J holds `a`
    d.play(4);
    // the pad presses button 0 (`a`) too, then lets go of it while the key still holds
    d.pad[0] = true;
    d.pad_reading();
    d.play(4);
    d.pad[0] = false;
    d.pad_reading();
    d.play(4);
    assert_eq!(
        d.edges(),
        vec![(0, true)],
        "the run heard the key's press and nothing else"
    );
    d.live.event(&ev(event::KEY_UP, "KeyJ"));
    d.play(4);
    assert_eq!(d.edges(), vec![(0, true), (0, false)], "the key's up is the release");
    d.releases_match_presses().unwrap();
}
