//! Review probes (rev72d, leaf fHpOpW) for the headless audio: the look at a clock move, and why a window has no pitch.

use wb_core::headless::{AudioRow, Batch, Page, Row, Status, batch_text};
use wb_core::texts::Open;

/// A 440 Hz sine at half scale for the first `loud` samples, then silence; the right channel is the left times `right`.
fn synth(loud: u32, right: &str) -> Page {
    let source = format!(
        r#"bench 1
use view {{ Node, View, el, text }}

record State {{ out level: f64, phase: f64 }}
pub builder Synth {{ n: f64 in 0...1 = 0.5 }}
pub language Synth {{
  fn clock(p: Synth) -> Clock {{ return .audio(rate: 48000, block: 256) }}
  fn init(p: Synth) -> State {{ return State(level: 0.0, phase: 0.0) }}
  fn step(st: inout State, p: Synth, audio: inout Stereo) {{
    for i in 0 ..< audio.left.count {{
      st.level = st.level + 1.0
      st.phase = st.phase + 440.0 / 48000.0 - floor(st.phase + 440.0 / 48000.0)
      var a = 0.0
      if st.level < {loud}.0 {{ a = 0.5 }}
      let s = a * sin(2.0 * pi * st.phase)
      audio.left[i] = f32(s)
      audio.right[i] = f32({right} * s)
    }}
  }}
}}
pub let synth = Synth().n(0.5)

pub ui Synth {{
  /// Readout
  /// The level.
  fn readout(st: State, p: Synth, v: View) -> Node {{ return el(.div, .(), [text("level")]) }}
}}
"#
    );
    Page::open(Open {
        book: Vec::new(),
        program: Some(("synth.bench".into(), source)),
        packages: Vec::new(),
    })
}

fn audio_rows(b: &Batch, block: usize) -> Vec<AudioRow> {
    b.blocks[block]
        .rows
        .iter()
        .filter_map(|r| match r {
            Row::Audio(a) => Some(a.clone()),
            _ => None,
        })
        .collect()
}

fn notes(b: &Batch, block: usize) -> Vec<String> {
    b.blocks[block]
        .rows
        .iter()
        .filter_map(|r| match r {
            Row::Note(n) => Some(n.clone()),
            _ => None,
        })
        .collect()
}

fn message(b: &Batch, block: usize) -> String {
    match &b.blocks[block].status {
        Status::Error { message, .. } => message.clone(),
        s => format!("{s:?}"),
    }
}

#[test]
fn the_row_after_a_long_silence_reads_the_silence_not_the_loud_moment_before_it() {
    // 0.1 s of sound (a block of it spills into the next move), then 10 s of nothing, with no consuming read between
    let mut page = synth(4800, "1.0");
    let b = page.run_script("wait for=0.1\nwait for=1\nwait for=10\naudio\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let look = &audio_rows(&b, 2)[0];
    assert!(look.peak_db <= -90.0, "the look covers the 10 s move only: {look:?}");
    assert!(
        notes(&b, 2).iter().any(|n| n.contains("only silence")),
        "{}",
        batch_text(&b)
    );
    // the consuming read still holds the whole window since the start
    let all = &audio_rows(&b, 3)[0];
    assert!((all.peak_db + 6.02).abs() < 0.1, "{all:?}");
}

#[test]
fn a_pitch_asked_of_a_window_too_short_or_out_of_phase_says_so_not_silent() {
    let mut page = synth(4_800_000, "1.0");
    let b = page.run_script("wait for=0.01\nexpect audio=pitch value=440 within=50\n");
    let m = message(&b, 1);
    assert!(m.contains("too short"), "{m}");
    assert!(!m.contains("silent"), "{m}");
    let mut page = synth(4_800_000, "-1.0");
    let b = page.run_script("wait for=0.5\nexpect audio=pitch value=440 within=50\n");
    let m = message(&b, 1);
    assert!(m.contains("no pitch") && !m.contains("silent"), "{m}");
    // a silent window still says so
    let mut page = synth(0, "1.0");
    let b = page.run_script("wait for=0.5\nexpect audio=pitch value=440 within=50\n");
    assert!(message(&b, 1).contains("silent"), "{}", message(&b, 1));
}
