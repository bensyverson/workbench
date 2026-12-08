//! A display frame draws again only the views whose inputs moved (leaf loRuJ5): a view is keyed on the text in force, its
//! box's size and the parts of the state it and its frame read (`Checked::view_reads`), the key a workbench pane's
//! layers use too. The FM synth's page fell behind on an M1 drawing every view at each frame.

use wb_abi::Event;
use wb_abi::schema::event;
use wb_core::live::Live;

/// A one-voice sine on an audio clock; `level` reads the level each block moves, `pitch` the increment a key sets,
/// `title` the Program alone and `whole` passes the whole state on.
const SOURCE: &str = r#"bench 1
use "view" { Node, View, el, text }

record Notes { index: int in 0...127, on: bool, velocity: f64 in 0...1 }
record Voice { phase: f64, inc: f64 }
record State { out level: f64, voice: Voice, held: bool }
pub builder Synth { gain: f64 in 0...1 = 0.5 }
fn said(st: State) -> String { return "{st.held}" }
pub language Synth {
  fn clock(p: Synth) -> Clock { return .audio(rate: 48000, block: 256) }
  fn init(p: Synth) -> State { return State(level: 0.0, voice: Voice(phase: 0.0, inc: 0.0), held: false) }
  fn step(st: inout State, p: Synth, notes: [Notes max 8], audio: inout Stereo) {
    for n in notes {
      st.held = n.on
      st.voice.inc = 440.0 * pow(2.0, f64(n.index - 69) / 12.0) / 48000.0
    }
    var peak = 0.0
    for i in 0 ..< audio.left.count {
      var s = 0.0
      if st.held {
        st.voice.phase = st.voice.phase + st.voice.inc - floor(st.voice.phase + st.voice.inc)
        s = 0.5 * sin(2.0 * pi * st.voice.phase)
      }
      audio.left[i] = f32(s)
      audio.right[i] = f32(s)
      peak = max(peak, abs(s))
    }
    st.level = peak
  }
}
pub let synth = Synth()

pub ui Synth {
  control notes = .triggers(count: 4, first: 60, keys: [.keyA, .keyS, .keyD, .keyF])
  fn level(st: State, p: Synth, v: View) -> Node { return el(.div, .(), [text("level {st.level:.3}")]) }
  fn pitch(st: State, p: Synth, v: View) -> Node { return el(.div, .(), [text("inc {st.voice.inc:.5}")]) }
  fn title(st: State, p: Synth, v: View) -> Node { return el(.div, .(), [text("gain {p.gain}")]) }
  fn whole(st: State, p: Synth, v: View) -> Node { return el(.div, .(), [text(said(st))]) }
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

/// How many times the view `name` was drawn so far.
fn draws(live: &Live, name: &str) -> u64 {
    let i = live.views().iter().position(|v| v.name == name).expect("the view");
    live.draws()[i]
}

/// The draws of each view a step makes, as (level, pitch, title, whole).
fn moved(live: &mut Live, step: impl FnOnce(&mut Live)) -> (u64, u64, u64, u64) {
    let names = ["level", "pitch", "title", "whole"];
    let before: Vec<u64> = names.iter().map(|n| draws(live, n)).collect();
    step(live);
    let d = |i: usize| draws(live, names[i]) - before[i];
    (d(0), d(1), d(2), d(3))
}

fn open() -> Live {
    let mut live = Live::open("a.bench", SOURCE).expect("opens").expect("has views");
    live.show(0);
    live.event(&ev(event::GESTURE, ""));
    live
}

#[test]
fn every_view_is_drawn_when_shown() {
    let live = open();
    for name in ["level", "pitch", "title", "whole"] {
        assert_eq!(draws(&live, name), 1, "{name}");
    }
}

#[test]
fn a_frame_draws_only_the_views_whose_state_moved() {
    let mut live = open();
    live.event(&ev(event::KEY_DOWN, "KeyA"));
    live.pull_audio(4);
    // the key set the pitch and the level moved: both are drawn; the title reads no state; `whole` reads all of it
    assert_eq!(moved(&mut live, |l| drop(l.frame(1.0 / 60.0))), (1, 1, 0, 1));
    live.pull_audio(4);
    // the note holds: the level and the phase move, the increment does not
    assert_eq!(moved(&mut live, |l| drop(l.frame(1.0 / 60.0))), (1, 0, 0, 1));
}

#[test]
fn a_frame_where_the_run_did_not_move_draws_nothing() {
    let mut live = open();
    live.pull_audio(2);
    live.frame(1.0 / 60.0);
    assert_eq!(moved(&mut live, |l| drop(l.frame(1.0 / 60.0))), (0, 0, 0, 0));
}

#[test]
fn a_redraw_on_the_same_inputs_draws_nothing_and_its_patches_are_none() {
    let mut live = open();
    let mut patches = Vec::new();
    assert_eq!(moved(&mut live, |l| patches = l.redraw()), (0, 0, 0, 0));
    assert!(patches.is_empty());
}

#[test]
fn an_edit_of_the_text_draws_every_view_again() {
    let mut live = open();
    let text = live.in_force().replace("Synth()", "Synth().gain(0.25)");
    let mut patches = Vec::new();
    assert_eq!(
        moved(&mut live, |l| patches = l.retext(&text).expect("taken in place")),
        (1, 1, 1, 1)
    );
    assert!(
        patches
            .iter()
            .any(|p| matches!(p, wb_abi::Patch::Text { text, .. } if text == "gain 0.25")),
        "the title shows the new name: {patches:?}"
    );
}

#[test]
fn showing_the_views_again_draws_each_afresh() {
    let mut live = open();
    assert_eq!(moved(&mut live, |l| drop(l.show(0))), (1, 1, 1, 1));
}
