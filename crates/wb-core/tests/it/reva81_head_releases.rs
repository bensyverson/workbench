//! revA81 probes of 64654b5e (1kLYl3): the release logged when the run reaches the head of its later history. An audio
//! run gets there by a pull or a forward seek, and its release is stamped at the next block, which no step makes: it
//! must be logged once, whichever arrivals follow, and heard as silence. A log holding a release at the head replays to
//! the same log and moment on a recovery's replay.

use wb_abi::Event;
use wb_abi::schema::event;
use wb_core::live::Live;
use wb_run::{Input, Seconds};

const AUDIO: &str = r#"bench 1
use view { Node, View, el, text }

record Notes { index: int in 0...127, on: bool, velocity: f64 in 0...1 }
record State { out level: f64, phase: f64, held: int }
pub builder Synth { n: f64 in 0...1 = 0.5 }
pub language Synth {
  fn clock(p: Synth) -> Clock { return .audio(rate: 48000, block: 256) }
  fn init(p: Synth) -> State { return State(level: 0.0, phase: 0.0, held: 0) }
  fn step(st: inout State, p: Synth, notes: [Notes max 8], audio: inout Stereo) {
    for n in notes {
      if n.on { st.held += 1 } else { st.held -= 1 }
    }
    var peak = 0.0
    for i in 0 ..< audio.left.count {
      var s = 0.0
      if st.held > 0 {
        st.phase = st.phase + 0.01 - floor(st.phase + 0.01)
        s = 0.5 * sin(2.0 * pi * st.phase)
      }
      audio.left[i] = f32(s)
      audio.right[i] = f32(s)
      peak = max(peak, abs(s))
    }
    st.level = peak
  }
}
pub let synth = Synth().n(0.5)

pub ui Synth {
  control notes = .triggers(count: 4, first: 60, keys: [.keyA, .keyS, .keyD, .keyF], midi: .(channel: 1))
  /// Readout
  /// The level.
  fn readout(st: State, p: Synth, v: View) -> Node { return el(.div, .(), [text("held {st.held}")]) }
}
"#;

const TICK: &str = r#"bench 1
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
  control notes = .triggers(count: 4, first: 60, keys: [.keyA, .keyS, .keyD, .keyF], midi: .(channel: 1))
  /// Board
  /// A readout.
  fn board(st: State, p: Synth, v: View) -> Node { return el(.div, .(), [text("held {st.held}")]) }
}
"#;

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

fn open(src: &str) -> Live {
    let mut live = Live::open("deck.bench", src).expect("opens").expect("views");
    live.show(0);
    live.event(&ev(event::GESTURE, ""));
    live
}

fn notes(live: &Live) -> Vec<(bool, Seconds)> {
    live.log_from(0)
        .into_iter()
        .filter(|i| i.name == "notes")
        .map(|i| {
            (
                matches!(i.json_value().get("on"), Some(wb_base::Value::Bool(true))),
                i.t,
            )
        })
        .collect()
}

fn key(live: &mut Live, down: bool) {
    live.event(&ev(if down { event::KEY_DOWN } else { event::KEY_UP }, "KeyA"));
}

fn last_level_zero(blocks: &[wb_core::live::AudioBlock]) -> bool {
    blocks.last().is_some_and(|b| b.channels[0].iter().all(|x| *x == 0.0))
}

/// Held while scrubbed back, let go of there, then pulled back to the head: one release, at the head, and the sound
/// stops; more pulls log nothing more.
#[test]
fn an_audio_pull_into_the_head_releases_once() {
    let mut live = open(AUDIO);
    live.pull_audio(8);
    key(&mut live, true);
    live.pull_audio(40);
    let head = live.t_exact();
    live.seek(Seconds::new(1, 100).expect("t"));
    key(&mut live, false);
    assert!(live.holds_later(), "the swallowed up branched");
    let mut pulls = 0;
    while live.holds_later() {
        live.pull_audio(4);
        pulls += 1;
        assert!(pulls < 100, "the pulls never reached the head");
    }
    let got = live.pull_audio(8);
    live.pull_audio(8);
    let n = notes(&live);
    assert_eq!(n.iter().map(|x| x.0).collect::<Vec<_>>(), vec![true, false], "{n:?}");
    assert!(
        n[1].1 >= head,
        "the release at {:?} is before the head {head:?}",
        n[1].1
    );
    assert!(
        last_level_zero(&got),
        "the note still sounds after its release at the head"
    );
}

/// A forward seek on an audio run into the head logs the release, and the pull that follows logs no second one.
#[test]
fn an_audio_seek_into_the_head_releases_once() {
    let mut live = open(AUDIO);
    live.pull_audio(8);
    key(&mut live, true);
    live.pull_audio(40);
    let top = live.timeline().expect("a timeline").top;
    live.seek(Seconds::new(1, 100).expect("t"));
    key(&mut live, false);
    live.seek(Seconds::from_f64(top).expect("t"));
    assert!(!live.holds_later(), "the seek did not reach the head");
    live.pull_audio(8);
    live.pull_audio(8);
    let n = notes(&live);
    assert_eq!(n.iter().map(|x| x.0).collect::<Vec<_>>(), vec![true, false], "{n:?}");
}

/// The log with a release made at the head, replayed on a fresh run as a recovery replays it: the same log, the same
/// T, the same view.
#[test]
fn a_release_at_the_head_replays_the_same() {
    let mut live = open(TICK);
    for _ in 0..10 {
        live.frame(0.05);
    }
    key(&mut live, true);
    for _ in 0..20 {
        live.frame(0.05);
    }
    live.seek(Seconds::new(1, 4).expect("t"));
    key(&mut live, false);
    for _ in 0..40 {
        live.frame(0.05);
    }
    assert!(!live.holds_later());
    let log: Vec<Input> = live.log_from(0);
    let n = notes(&live);
    assert_eq!(n.iter().map(|x| x.0).collect::<Vec<_>>(), vec![true, false], "{n:?}");
    let mut again = Live::open("deck.bench", TICK).expect("opens").expect("views");
    again.show(0);
    again.replay(&log).expect("the log replays");
    assert_eq!(again.log_from(0), log, "the replay's log differs");
    let ours = live.redraw();
    let theirs = again.redraw();
    let text = |p: &[wb_abi::Patch]| -> Vec<String> {
        p.iter()
            .filter_map(|x| match x {
                wb_abi::Patch::TextNode { text, .. } | wb_abi::Patch::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .filter(|t| t.starts_with("held"))
            .collect()
    };
    let last = n.last().expect("a release").1;
    assert!(again.t_exact() >= last, "the replay stopped before the release");
    // both at rest past the release: the program holds no note
    assert!(text(&ours).iter().all(|t| t == "held 0"), "{:?}", text(&ours));
    assert!(text(&theirs).iter().all(|t| t == "held 0"), "{:?}", text(&theirs));
}
