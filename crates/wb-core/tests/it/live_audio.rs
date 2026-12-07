//! Audio out on the run's side (leaf hWZ0LG): a Program with an audio clock is paced by the device's pulls, not by the
//! page's display frames; a key is heard at the next block the run has not made; pause makes no block; the status line
//! counts underruns. What the page does with the blocks (`web/audio.js`) is held in `web/test/audio.test.mjs`.

use wb_abi::schema::{event, key_mods};
use wb_abi::{Event, Request};
use wb_core::chrome::status_run::RunStatus;
use wb_core::live::Live;

/// Four trigger keys over a one-voice sine, a block of 256 at 48000.
const SOURCE: &str = r#"bench 1
use "view" { Node, View, el, text }

record Notes { index: int in 0...127, on: bool, velocity: f64 in 0...1 }
record State { out level: f64, phase: f64, inc: f64, held: bool }
pub builder Synth { n: f64 in 0...1 = 0.5 }
pub language Synth {
  fn clock(p: Synth) -> Clock { return .audio(rate: 48000, block: 256) }
  fn init(p: Synth) -> State { return State(level: 0.0, phase: 0.0, inc: 0.0, held: false) }
  fn step(st: inout State, p: Synth, notes: [Notes max 8], audio: inout Stereo) {
    for n in notes {
      st.held = n.on
      st.inc = 440.0 * pow(2.0, f64(n.index - 69) / 12.0) / 48000.0
    }
    var peak = 0.0
    for i in 0 ..< audio.left.count {
      var s = 0.0
      if st.held {
        st.phase = st.phase + st.inc - floor(st.phase + st.inc)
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
  control notes = .triggers(count: 4, first: 60, keys: [.keyA, .keyS, .keyD, .keyF])
  /// Readout
  /// The level.
  fn readout(st: State, p: Synth, v: View) -> Node { return el(.div, .(), [text("level {st.level:.2}")]) }
}
"#;

fn ev(kind: u32, code: &str) -> Event {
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
        value: code.to_owned(),
        under: vec![],
    }
}

fn open() -> Live {
    let mut live = Live::open("a.bench", SOURCE).expect("opens").expect("has views");
    live.show(0);
    live
}

fn loud(blocks: &[wb_core::live::AudioBlock]) -> bool {
    blocks.iter().any(|b| b.channels[0].iter().any(|x| *x != 0.0))
}

#[test]
fn the_run_says_its_audio_format_and_a_page_with_sound_starts_locked() {
    let mut live = open();
    let f = live.audio_format().expect("an audio output");
    assert_eq!((f.rate, f.block, f.channels), (48000, 256, 2));
    assert!(live.locked(), "sound needs the page's first gesture");
    live.event(&ev(event::GESTURE, ""));
    assert!(!live.locked());
    let _ = key_mods::ANY;
}

#[test]
fn a_pull_makes_the_next_blocks_and_display_frames_make_none() {
    let mut live = open();
    live.event(&ev(event::GESTURE, ""));
    let got = live.pull_audio(4);
    assert_eq!(got.len(), 4);
    assert_eq!(got[0].channels.len(), 2);
    assert_eq!(got[0].channels[0].len(), 256);
    let t = live.t();
    assert!(
        (t - 3.0 * 256.0 / 48000.0).abs() < 1e-9,
        "T stands at the last block made: {t}"
    );
    for k in 0..10 {
        live.frame(16.0 * f64::from(k + 1));
    }
    assert_eq!(live.t(), t, "wall time moves nothing: the device paces the run");
    assert!(live.wants_frames(), "the views still draw at the display's pace");
}

#[test]
fn a_key_is_heard_in_the_next_block_pulled() {
    let mut live = open();
    live.event(&ev(event::GESTURE, ""));
    assert!(!loud(&live.pull_audio(3)));
    live.event(&ev(event::KEY_DOWN, "KeyA"));
    assert_eq!(live.t(), 2.0 * 256.0 / 48000.0, "a key makes no block of its own");
    let next = live.pull_audio(2);
    assert_eq!(next.len(), 2);
    assert!(loud(&next), "the next block hears it");
}

#[test]
fn a_key_is_heard_in_the_next_block_even_when_a_block_is_under_a_millisecond() {
    // 16 samples at 48 kHz is a third of a millisecond: a stamp a millisecond on would land three blocks late
    let mut live = Live::open("a.bench", &SOURCE.replace("block: 256", "block: 16"))
        .expect("opens")
        .expect("has views");
    live.show(0);
    live.event(&ev(event::GESTURE, ""));
    assert!(!loud(&live.pull_audio(3)));
    live.event(&ev(event::KEY_DOWN, "KeyA"));
    let next = live.pull_audio(1);
    assert_eq!(next.len(), 1);
    assert!(loud(&next), "the very next block hears it");
}

#[test]
fn a_paused_run_makes_no_block_and_resume_goes_on_from_where_it_stood() {
    let mut live = open();
    live.pull_audio(2);
    live.pause();
    assert!(live.pull_audio(4).is_empty());
    let t = live.t();
    live.resume();
    let got = live.pull_audio(1);
    assert_eq!(got.len(), 1);
    assert!(live.t() > t);
}

#[test]
fn step_makes_one_block_and_the_next_pull_plays_it_first() {
    let mut live = open();
    live.pause();
    live.step();
    live.resume();
    let got = live.pull_audio(2);
    assert_eq!(got.len(), 2, "the stepped block counts, then one is pulled");
    assert!(got[0].t < got[1].t);
    assert_eq!(got[0].t, wb_run::Seconds::ZERO, "the stepped block plays first");
}

#[test]
fn a_scrub_back_plays_nothing() {
    let mut live = open();
    live.pull_audio(8);
    live.seek(wb_run::Seconds::new(1, 100).unwrap());
    live.pause();
    live.resume();
    let next = live.pull_audio(1);
    assert_eq!(
        next.len(),
        1,
        "the blocks the seek replayed are not played; the pull makes its own"
    );
}

#[test]
fn underruns_are_counted_and_the_status_line_says_so() {
    let mut live = open();
    live.pull_audio(1);
    let RunStatus::Audio { underruns, .. } = live.status() else {
        panic!("an audio run's status is its own: {:?}", live.status());
    };
    assert_eq!(underruns, 0);
    assert!(live.status().text().contains("0 underruns"), "{}", live.status().text());
    live.set_audio_underruns(3);
    assert!(live.status().text().contains("3 underruns"), "{}", live.status().text());
    live.set_audio_underruns(1);
    assert!(live.status().text().contains("1 underrun") && !live.status().text().contains("1 underruns"));
    let _ = Request::NeedWasm;
}
