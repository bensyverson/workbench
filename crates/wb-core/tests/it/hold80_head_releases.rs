//! 1kLYl3: a run that reaches the head of its later history (a seek to the end, or play running into it) while the kept
//! log holds places the page no longer holds appends their releases at the head, as a branch's releases are made, so
//! the program never keeps a hold no key makes (ruling of session 80). The history up to the head is unchanged, and a
//! place the page still holds is never released. Each case runs for a triggers Control's keys, its MIDI notes, and a
//! buttons Control's gamepad.

use wb_abi::Event;
use wb_abi::schema::event;
use wb_core::live::Live;
use wb_run::{Input, Seconds};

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

#[derive(Clone, Copy, Debug)]
enum Via {
    Key,
    Midi,
    Pad,
}

const VIAS: [Via; 3] = [Via::Key, Via::Midi, Via::Pad];

/// How the run gets back to the head.
#[derive(Clone, Copy, Debug)]
enum Arrive {
    SeekToEnd,
    Play,
}

const ARRIVALS: [Arrive; 2] = [Arrive::SeekToEnd, Arrive::Play];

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

    fn play(&mut self, frames: usize) {
        for _ in 0..frames {
            self.live.frame(0.05);
        }
    }

    fn top(&self) -> f64 {
        self.live.timeline().expect("a timeline").top
    }

    fn arrive(&mut self, how: Arrive) {
        match how {
            Arrive::SeekToEnd => {
                let top = self.top();
                self.live.seek(at(top));
            }
            // well past the later history's end
            Arrive::Play => self.play(40),
        }
        assert!(!self.live.holds_later(), "{how:?} did not reach the head");
    }

    /// The deck's records, as (place, down): a pads record is one entry for each button it changes.
    fn edges(&self) -> Vec<(usize, bool)> {
        edges_of(&self.live.log_from(0))
    }

    /// The deck's records in the log.
    fn records(&self) -> Vec<Input> {
        self.live
            .log_from(0)
            .into_iter()
            .filter(|i| i.name == "notes" || i.name == "pads")
            .collect()
    }
}

fn edges_of(log: &[Input]) -> Vec<(usize, bool)> {
    let mut out = Vec::new();
    let mut pads = [false, false];
    for i in log {
        match i.name.as_str() {
            "notes" => {
                let Some(index) = i.json_value().get("index").and_then(wb_base::Value::as_f64) else {
                    continue;
                };
                let on = matches!(i.json_value().get("on"), Some(wb_base::Value::Bool(true)));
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

/// Place 0 held, played on, a seek back before its press and its up there (swallowed: the kept log holds nothing),
/// then the run back at the head: the history's press is kept, and its release is appended after it, at the head.
#[test]
fn a_hold_let_go_of_while_scrubbed_is_released_at_the_head() {
    for via in VIAS {
        for how in ARRIVALS {
            let mut d = Deck::open(via);
            d.play(10);
            d.act(0, true);
            d.play(20);
            let history = d.live.log_from(0);
            let head = d.live.t_exact();
            d.live.seek(at(0.25));
            d.act(0, false);
            assert!(d.live.holds_later(), "{via:?} {how:?}: the swallowed up branched");
            d.arrive(how);
            assert_eq!(d.edges(), vec![(0, true), (0, false)], "{via:?} {how:?}");
            let log = d.live.log_from(0);
            assert_eq!(
                &log[..history.len()],
                &history[..],
                "{via:?} {how:?}: the history changed"
            );
            let release = d.records().last().cloned().expect("a release");
            assert!(
                release.t > head,
                "{via:?} {how:?}: the release at {:?} is not at the head",
                release.t
            );
        }
    }
}

/// The page still holds place 0 when the run reaches the head: nothing is appended, and its own up lands later as
/// the one release.
#[test]
fn a_place_the_page_still_holds_at_the_head_is_not_released() {
    for via in VIAS {
        for how in ARRIVALS {
            let mut d = Deck::open(via);
            d.play(10);
            d.act(0, true);
            d.play(20);
            d.live.seek(at(0.25));
            d.arrive(how);
            assert_eq!(d.edges(), vec![(0, true)], "{via:?} {how:?}: a held place was released");
            d.act(0, false);
            assert_eq!(d.edges(), vec![(0, true), (0, false)], "{via:?} {how:?}");
        }
    }
}

/// Two places held; one let go of while scrubbed, the other still down at the head: only the first is released, and
/// the one still down stays held. Not for a pad: its reading spells every button, so the up of one while the other is
/// down presses that one, lands and branches, and the run is never back at a head it left.
#[test]
fn only_the_places_the_page_let_go_of_are_released_at_the_head() {
    for via in [Via::Key, Via::Midi] {
        for how in ARRIVALS {
            let mut d = Deck::open(via);
            d.play(10);
            d.act(0, true);
            d.act(1, true);
            d.play(20);
            d.live.seek(at(0.25));
            d.act(1, false);
            assert!(d.live.holds_later(), "{via:?} {how:?}: the swallowed up branched");
            d.arrive(how);
            assert_eq!(
                d.edges(),
                vec![(0, true), (1, true), (1, false)],
                "{via:?} {how:?}: {:?}",
                d.records()
            );
            d.act(0, false);
            assert_eq!(
                d.edges(),
                vec![(0, true), (1, true), (1, false), (0, false)],
                "{via:?} {how:?}"
            );
        }
    }
}

/// A seek that lands exactly at the head, already there: nothing changes, whether the page still holds the place or
/// its release was already appended.
#[test]
fn a_seek_to_the_head_from_the_head_appends_nothing() {
    for via in VIAS {
        // the page still holds it
        let mut d = Deck::open(via);
        d.play(10);
        d.act(0, true);
        d.play(20);
        let top = d.top();
        d.live.seek(at(top));
        assert_eq!(
            d.edges(),
            vec![(0, true)],
            "{via:?}: a seek to the head from the head released"
        );
        // released at the head already
        d.live.seek(at(0.25));
        d.act(0, false);
        d.arrive(Arrive::SeekToEnd);
        let records = d.records();
        let top = d.top();
        d.live.seek(at(top));
        assert_eq!(d.records(), records, "{via:?}: a second arrival released again");
        assert_eq!(d.edges(), vec![(0, true), (0, false)], "{via:?}");
    }
}

/// A forward seek that stops short of the head appends nothing: the later history still holds the press's release
/// point, and the run is not at the head.
#[test]
fn a_seek_short_of_the_head_appends_nothing() {
    for via in VIAS {
        let mut d = Deck::open(via);
        d.play(10);
        d.act(0, true);
        d.play(20);
        let top = d.top();
        d.live.seek(at(0.25));
        d.act(0, false);
        d.live.seek(at(top - 0.25));
        assert!(d.live.holds_later());
        assert_eq!(d.edges(), vec![(0, true)], "{via:?}: released before the head");
    }
}

/// A place held by a key and a MIDI note at once; the key let go of while scrubbed (the page still holds the place by
/// the note, so nothing is sent): back at the head the place is still held, and nothing is released.
#[test]
fn a_place_another_holder_still_holds_at_the_head_is_not_released() {
    for how in ARRIVALS {
        let mut d = Deck::open(Via::Key);
        d.play(10);
        d.act(0, true);
        d.ms += 1;
        d.live.event(&ev(
            event::MIDI,
            &format!(r#"{{"t": {}, "bytes": [144, 60, 100]}}"#, d.ms),
        ));
        d.play(20);
        d.live.seek(at(0.25));
        d.act(0, false);
        d.arrive(how);
        assert_eq!(
            d.edges(),
            vec![(0, true)],
            "{how:?}: a place the note holds was released"
        );
    }
}

/// Paused, a step at a time into the head: the step that ends the later history appends the release.
#[test]
fn a_step_into_the_head_releases_what_the_page_let_go_of() {
    for via in VIAS {
        let mut d = Deck::open(via);
        d.play(10);
        d.act(0, true);
        d.play(20);
        d.live.pause();
        d.live.seek(at(0.25));
        d.act(0, false);
        let mut steps = 0;
        while d.live.holds_later() {
            d.live.step();
            steps += 1;
            assert!(steps < 1000, "{via:?}: the steps never reached the head");
        }
        assert_eq!(d.edges(), vec![(0, true), (0, false)], "{via:?}");
    }
}
