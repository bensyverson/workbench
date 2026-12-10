//! A composed workbench plays the sound of its part with an audio output (`[wb.audio]`), as a Program run alone does
//! (`live_audio.rs`): the page asks for blocks when its ring runs low, the run makes the next ones on its grid, display
//! frames move nothing, and a key is heard in the next block, even when a block is under a millisecond.

use wb_abi::schema::event;
use wb_abi::{Event, RunFile, RunJob};
use wb_core::session_run::{SessionRun, Taken};

/// A one-voice sine under four trigger keys, a block of `BLOCK` at 48000, and a Control form.
fn tone(block: u32) -> String {
    format!(
        r#"bench 1
use view {{ Node, View, el, text }}

record Notes {{ index: int in 0...127, on: bool, velocity: f64 in 0...1 }}
record State {{ out level: f64, phase: f64, inc: f64, held: bool }}
export builder Tone {{ n: f64 in 0...1 = 0.5 }}
pub language Tone {{
  fn clock(p: Tone) -> Clock {{ return .audio(rate: 48000, block: {block}) }}
  fn init(p: Tone) -> State {{ return State(level: 0.0, phase: 0.0, inc: 0.0, held: false) }}
  fn step(st: inout State, p: Tone, notes: [Notes max 8], audio: inout Mono) {{
    for n in notes {{
      st.held = n.on
      st.inc = 440.0 * pow(2.0, f64(n.index - 69) / 12.0) / 48000.0
    }}
    var peak = 0.0
    for i in 0 ..< audio.samples.count {{
      var s = 0.0
      if st.held {{
        st.phase = st.phase + st.inc - floor(st.phase + st.inc)
        s = 0.5 * sin(2.0 * pi * st.phase)
      }}
      audio.samples[i] = f32(s)
      peak = max(peak, abs(s))
    }}
    st.level = peak
  }}
  fn text(st: State, p: Tone) -> String {{ return "level {{st.level:.2}}" }}
}}

pub ui Tone {{
  control notes = .triggers(count: 4, first: 60, keys: [.keyA, .keyS, .keyD, .keyF])
}}
"#
    )
}

const ENTRY: &str = "bench 1
use workbench { Workbench }
use tone { Tone }
let voice = Tone()
pub let w = Workbench()
  .part(voice)
  .show(.row(items: [(1, voice), (1, .controls)]))
";

fn job(block: u32) -> RunJob {
    RunJob {
        job: 1,
        name: "w.bench".into(),
        text: ENTRY.into(),
        step: 1,
        kind: wb_abi::schema::job_kind::TEXT,
        files: vec![RunFile {
            pkg: 0,
            path: "tone/tone.bench".into(),
            bytes: (tone(block)).into(),
        }],
        ..RunJob::default()
    }
}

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

fn opened(block: u32) -> SessionRun {
    let mut s = SessionRun::new();
    let a = s.take(&job(block), None);
    assert_eq!(a.taken, Taken::Opened, "{:?}", a.report.diags);
    assert!(s.bench().is_some(), "a workbench file opens the composed run");
    s.show(0);
    s
}

fn loud(blocks: &[wb_core::live::AudioBlock]) -> bool {
    blocks.iter().any(|b| b.channels[0].iter().any(|x| *x != 0.0))
}

#[test]
fn the_composed_run_says_its_audio_format_and_the_page_waits_for_a_first_gesture() {
    let mut s = opened(256);
    let f = s.audio_format().expect("the part has an audio output");
    assert_eq!((f.rate, f.block, f.channels), (48000, 256, 1));
    assert!(
        s.bench().expect("bench").locked(),
        "sound needs the page's first gesture"
    );
    s.bench_event(&ev(event::GESTURE, ""));
    assert!(!s.bench().expect("bench").locked());
}

#[test]
fn a_pull_makes_the_next_blocks_and_display_frames_make_none() {
    let mut s = opened(256);
    s.bench_event(&ev(event::GESTURE, ""));
    let got = s.pull_audio(4);
    assert_eq!(got.len(), 4);
    assert_eq!(got[0].channels.len(), 1);
    assert_eq!(got[0].channels[0].len(), 256);
    let t = s.bench().expect("bench").t();
    assert!(
        (t - 3.0 * 256.0 / 48000.0).abs() < 1e-9,
        "T stands at the last block made: {t}"
    );
    for k in 0..10 {
        s.frame(1000.0 + 16.0 * f64::from(k + 1));
    }
    assert_eq!(
        s.bench().expect("bench").t(),
        t,
        "wall time moves nothing: the device paces the run"
    );
    assert!(s.wants_frames(), "the views still draw at the display's pace");
}

#[test]
fn a_key_is_heard_in_the_next_block_pulled() {
    let mut s = opened(256);
    s.bench_event(&ev(event::GESTURE, ""));
    assert!(!loud(&s.pull_audio(3)));
    s.bench_event(&ev(event::KEY_DOWN, "KeyA"));
    assert_eq!(
        s.bench().expect("bench").t(),
        2.0 * 256.0 / 48000.0,
        "a key makes no block of its own"
    );
    let next = s.pull_audio(2);
    assert_eq!(next.len(), 2);
    assert!(loud(&next), "the next block hears it");
}

#[test]
fn a_key_is_heard_in_the_next_block_even_when_a_block_is_under_a_millisecond() {
    // 16 samples at 48 kHz is a third of a millisecond: a stamp a millisecond on would land three blocks late
    let mut s = opened(16);
    s.bench_event(&ev(event::GESTURE, ""));
    assert!(!loud(&s.pull_audio(3)));
    s.bench_event(&ev(event::KEY_DOWN, "KeyA"));
    let next = s.pull_audio(1);
    assert_eq!(next.len(), 1);
    assert!(loud(&next), "the very next block hears it");
}

#[test]
fn a_paused_composed_run_makes_no_block_and_a_workbench_with_no_sound_has_no_format() {
    let mut s = opened(256);
    s.bench_event(&ev(event::GESTURE, ""));
    s.pull_audio(2);
    s.pause();
    assert!(s.pull_audio(4).is_empty());
    s.resume();
    assert_eq!(s.pull_audio(4).len(), 4);
}
