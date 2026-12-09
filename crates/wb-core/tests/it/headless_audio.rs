//! The headless page's sound (leaf uIN1DL): `audio`, the audio row after a clock move, the silence warning and
//! `expect audio=`, on a Program with an audio clock that drones at 440 Hz and one that is silent. No device is involved.

use wb_core::headless::{AudioRow, Batch, Page, Row, Status, batch_text};
use wb_core::texts::Open;

/// A one-voice sine at `AMP` of full scale, always sounding, a block of 256 at 48000.
pub(super) fn synth(amp: &str) -> Open {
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
      st.phase = st.phase + 440.0 / 48000.0 - floor(st.phase + 440.0 / 48000.0)
      let s = {amp} * sin(2.0 * pi * st.phase)
      audio.left[i] = f32(s)
      audio.right[i] = f32(s)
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
    Open {
        book: Vec::new(),
        program: Some(("synth.bench".into(), source)),
        packages: Vec::new(),
    }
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

fn code(b: &Batch, block: usize) -> String {
    match &b.blocks[block].status {
        Status::Error { code, .. } => code.clone(),
        s => format!("{s:?}"),
    }
}

#[test]
fn a_droning_synth_reads_its_level_and_pitch_since_the_last_read() {
    let mut page = Page::open(synth("0.5"));
    let b = page.run_script("wait for=0.5\naudio\nwait for=0.25\naudio\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    // the row after the wait looks; it is the window since the start
    let look = audio_rows(&b, 0);
    assert_eq!(look.len(), 1, "{}", batch_text(&b));
    assert!((look[0].peak_db + 6.02).abs() < 0.1, "{look:?}");
    let a = &audio_rows(&b, 1)[0];
    assert!((a.peak_db + 6.02).abs() < 0.1, "peak {a:?}");
    assert!((a.rms_db + 9.03).abs() < 0.2, "rms {a:?}");
    let p = a.pitch.as_ref().expect("a pitch");
    assert!((p.hz - 440.0).abs() < 1.0, "{p:?}");
    assert_eq!(p.note, "A4");
    assert!(p.cents.abs() < 5.0, "{p:?}");
    // the window since the read before: a quarter second, not the three quarters
    let a2 = &audio_rows(&b, 3)[0];
    assert!(a2.samples < 48_000 / 4 + 512 && a2.samples > 48_000 / 4 - 512, "{a2:?}");
    assert!(notes(&b, 1).is_empty(), "a droning synth is not silent");
}

#[test]
fn a_silent_synth_warns_once_after_a_wait_and_at_each_audio_read() {
    let mut page = Page::open(synth("0.0"));
    let b = page.run_script("wait for=0.5\nwait for=0.5\naudio\n");
    assert!(!b.failed(), "silence is a warning, never a failure: {}", batch_text(&b));
    assert!(
        notes(&b, 0).iter().any(|n| n.contains("only silence")),
        "{}",
        batch_text(&b)
    );
    assert!(notes(&b, 1).is_empty(), "said once: {}", batch_text(&b));
    assert!(
        notes(&b, 2).iter().any(|n| n.contains("only silence")),
        "{}",
        batch_text(&b)
    );
    let a = &audio_rows(&b, 2)[0];
    assert!(a.peak_db <= -100.0 && a.pitch.is_none(), "{a:?}");
}

#[test]
fn expect_audio_sound_fails_on_a_silent_synth_and_silent_fails_on_a_droning_one() {
    let mut silent = Page::open(synth("0.0"));
    let b = silent.run_script("wait for=0.5\nexpect audio=sound\nwait for=0.5\nexpect audio=silent\n");
    assert_eq!(code(&b, 1), "WB026", "{}", batch_text(&b));
    assert!(matches!(b.blocks[3].status, Status::Ok), "{}", batch_text(&b));
    let mut drone = Page::open(synth("0.5"));
    let b = drone.run_script("wait for=0.5\nexpect audio=sound\nwait for=0.5\nexpect audio=silent\n");
    assert!(matches!(b.blocks[1].status, Status::Ok), "{}", batch_text(&b));
    assert_eq!(code(&b, 3), "WB026", "{}", batch_text(&b));
}

#[test]
fn expect_audio_compares_peak_and_pitch() {
    let mut page = Page::open(synth("0.5"));
    let b = page.run_script(
        "wait for=0.5\n\
         expect audio=pitch value=440 within=10\n\
         wait for=0.5\n\
         expect audio=pitch value=466 within=10\n\
         wait for=0.5\n\
         expect audio=peak above=-10\n\
         wait for=0.5\n\
         expect audio=peak below=-10\n\
         wait for=0.5\n\
         expect audio=peak value=-6 within=0.5\n\
         wait for=0.5\n\
         expect audio=peak\n",
    );
    assert!(matches!(b.blocks[1].status, Status::Ok), "{}", batch_text(&b));
    assert_eq!(code(&b, 3), "WB026", "{}", batch_text(&b));
    assert!(matches!(b.blocks[5].status, Status::Ok), "{}", batch_text(&b));
    assert_eq!(code(&b, 7), "WB026", "{}", batch_text(&b));
    assert!(matches!(b.blocks[9].status, Status::Ok), "{}", batch_text(&b));
    // a verb the table already refuses a missing comparator on (`peak` needs one)
    assert_eq!(code(&b, 11), "WB026", "{}", batch_text(&b));
}

#[test]
fn a_program_without_audio_has_nothing_to_hear() {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/headless_counter.bench"),
    )
    .expect("the counter fixture");
    let mut page = Page::open(Open {
        book: Vec::new(),
        program: Some(("main.bench".into(), text)),
        packages: Vec::new(),
    });
    let b = page.run_script("wait for=0.5\naudio\nexpect audio=sound\n");
    assert!(audio_rows(&b, 0).is_empty());
    assert!(
        matches!(&b.blocks[1].status, Status::Note(n) if n.contains("no audio")),
        "{}",
        batch_text(&b)
    );
    assert_eq!(code(&b, 2), "WB026");
}

/// Runs the synth for `seconds` of audio clock (a multiple of 2) and reads its audio row.
fn the_audio_after(seconds: u32) {
    let mut page = Page::open(synth("0.5"));
    let half = seconds / 2;
    let b = page.run_script(&format!("wait for={half}\nwait for={half}\naudio\n"));
    assert!(!b.failed(), "{}", batch_text(&b));
    let a = &audio_rows(&b, 2)[0];
    assert!(a.samples >= 48_000 * (seconds as usize - 1), "{a:?}");
    assert_eq!(a.pitch.as_ref().map(|p| p.note.as_str()), Some("A4"));
}

/// The fast suite's sample of the two-minute run below.
#[test]
fn a_short_run_counts_its_samples_and_keeps_the_pitch() {
    the_audio_after(4);
}

#[test]
#[ignore = "prerelease"]
fn a_long_run_keeps_no_samples() {
    // two minutes of stereo at 48 kHz would be 46 MB of samples; the meter holds a few numbers and one chunk
    the_audio_after(120);
}
