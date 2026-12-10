//! qwen81's probes (leaf DjvI1J): a seek to where the run already is logs nothing and changes nothing.
//!
//! Found by hold80 (session 80): right after an input at the head, a seek to the current T appends the nominal
//! frames between the last logged frame and T, so every rewind to that T grows the log. A rewind is free: a seek to
//! where the run stands must leave the log, the state and the record alone, and what the log holds must still replay
//! to the state the run is in.

use wb_abi::Event;
use wb_abi::schema::event;
use wb_core::live::Live;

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

/// `hold80_head_releases.rs`'s deck, a tick of 0.125 s: an ordinary key press at the head moves T past the last
/// display frame without logging the frames in between.
const DECK: &str = r#"bench 1
use view { Node, View, el, text }

record Notes { index: int in 0...127, on: bool, velocity: f64 in 0...1 }
record State { held: int }
pub builder Synth { n: f64 in 0...1 = 0.5 }
pub language Synth {
  fn clock(p: Synth) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Synth) -> State { return State(held: 0) }
  fn step(st: inout State, p: Synth, notes: [Notes max 8]) {
    for n in notes {
      if n.on { st.held += 1 } else { st.held -= 1 }
    }
  }
}
pub let synth = Synth().n(0.5)

pub ui Synth {
  control notes = .triggers(count: 4, first: 60, keys: [.keyA, .keyS, .keyD, .keyF])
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

    /// Ten display frames at 1/60 s.
    fn play(&mut self, frames: usize) {
        for _ in 0..frames {
            self.live.frame(1.0 / 60.0);
        }
    }

    fn key(&mut self, name: &str, down: bool) {
        self.ms += 1;
        let e = ev(if down { event::KEY_DOWN } else { event::KEY_UP }, name);
        self.live.event(&e);
    }
}

/// A seek to where the run already is, right after a key press moved T past the last display frame, logs nothing:
/// the log's length, the state's record and T are as they were (DjvI1J).
#[test]
fn a_seek_to_where_the_run_already_is_logs_nothing() {
    let mut d = Deck::open();
    d.play(10);
    d.key("KeyA", true);
    let t = d.live.t_exact();
    let len = d.live.log_len();
    let hashes = d.live.hashes().to_vec();
    d.live.seek(t);
    assert_eq!(
        d.live.log_len(),
        len,
        "a seek to where the run stands grew the log: {:?}",
        d.live.log_from(len)
    );
    assert_eq!(d.live.t_exact(), t, "a seek to where the run stands moved T");
    assert_eq!(d.live.hashes(), hashes.as_slice(), "the record changed");
}

/// The same, twice over: a person who presses the scrubber to where the run is twice grows nothing either time.
#[test]
fn a_second_seek_to_where_the_run_already_is_logs_nothing() {
    let mut d = Deck::open();
    d.play(10);
    d.key("KeyA", true);
    let t = d.live.t_exact();
    let len = d.live.log_len();
    for _ in 0..3 {
        d.live.seek(t);
        assert_eq!(d.live.log_len(), len, "the log grew on a seek to where the run stands");
    }
}

/// A step as (T, the state's hash): what a replay must reach, whatever it logged on the way.
fn record(live: &Live) -> Vec<(f64, Option<Vec<u8>>)> {
    live.hashes()
        .iter()
        .map(|h| (h.t.as_f64(), h.hash.map(|x| x.to_vec())))
        .collect()
}

/// The log stays what a replay reads: after a seek to where the run stands, a fresh run that replays the log and is
/// then carried to the run's T ends in the same state at every instant (DjvI1J's check on the fix).
#[test]
fn a_replay_of_the_log_after_a_seek_at_the_head_reaches_the_same_state() {
    let mut a = Deck::open();
    a.play(10);
    a.key("KeyA", true);
    let t = a.live.t_exact();
    a.live.seek(t);
    let wants = record(&a.live);
    let inputs = a.live.log_from(0);
    let mut b = Deck::open();
    b.live.replay(&inputs).expect("the log replays");
    // a seek may not go past the run's T (there is no later history to play through), so frames carry it the rest
    for _ in 0..10 {
        if b.live.t() >= t.as_f64() {
            break;
        }
        b.live.frame(1.0 / 60.0);
    }
    assert_eq!(
        record(&b.live),
        wants,
        "a replay of the log reached another state, or another T"
    );
}

/// The page's run hashes its state at checkpoints, not at every step (leaf RoO1sH): a step keeps its instant and
/// the hash is there at a checkpoint, and the run's record has the end's too.
#[test]
fn the_pages_run_keeps_a_hash_at_checkpoints_not_every_step() {
    let mut d = Deck::open();
    d.play(400);
    let kept = d.live.hashes().iter().filter(|h| h.hash.is_some()).count();
    assert!(d.live.hashes().len() > 8, "the run stepped");
    assert!(
        kept >= 1 && kept < d.live.hashes().len(),
        "{kept} of {}",
        d.live.hashes().len()
    );
    let record = d.live.record();
    assert_eq!(record.hash_every, wb_run::HashEvery::Checkpoints);
    assert!(
        record.hashes.last().is_some_and(|h| h.hash.is_some()),
        "the end is hashed"
    );
}
