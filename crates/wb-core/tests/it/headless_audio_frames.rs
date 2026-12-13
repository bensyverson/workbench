//! A `.frame` part beside an audio part (leaf UTnkhy, WORKBENCH.md [wb.audio]): the device paces the run's T,
//! and every other part steps on that T by its own clock — a `.frame` part at the display's frames (the nominal
//! 1/60 s grid, no display frame logged for a pull), a `.tick` part at its ticks. Before the fix a `.frame` part
//! never stepped in a composed run with an audio part: its run waited for display-frame inputs the audio-paced
//! page never sends.

use wb_core::headless::{Page, batch_text};
use wb_core::texts::{Doc, Open, PackageDoc};

/// A `.frame` part: one state field, `now`, the instant's T, stepped once per frame.
const CLOCKER: &str = r#"bench 1
use view { Node, View, el, text }

record State { now: f64 }
export builder Clocker {}
pub language Clocker {
  fn clock(p: Clocker) -> Clock { return .frame }
  fn init(p: Clocker) -> State { return State(now: 0.0) }
  fn step(st: inout State, p: Clocker, t: Time) {
    st.now = t.now
  }
  fn text(st: State, p: Clocker) -> String { return "now {st.now}" }
}
"#;

/// A silent audio part: 48000 at a block of 256, so T moves in blocks of 256/48000 s.
const DRONE: &str = r#"bench 1
record State { blocks: int }
export builder Drone {}
pub language Drone {
  fn clock(p: Drone) -> Clock { return .audio(rate: 48000, block: 256) }
  fn init(p: Drone) -> State { return State(blocks: 0) }
  fn step(st: inout State, p: Drone, audio: inout Stereo) {
    st.blocks = st.blocks + 1
    for i in 0 ..< audio.left.count {
      audio.left[i] = 0.0
      audio.right[i] = 0.0
    }
  }
}
"#;

/// The workbench of the leaf's repro: one `.frame` part and one audio part, no wires. `clock` swaps the
/// roll's clock (`.tick(seconds: 1 / 60)` for the tick form); `audio` puts the audio part in or not.
fn workbench(clock: &str, audio: bool) -> Open {
    let voice = if audio {
        "use drone { Drone }\nlet voice = Drone()\n"
    } else {
        ""
    };
    let part = if audio { ".part(voice)\n  " } else { "" };
    let text = format!(
        "bench 1\nuse workbench {{ Workbench }}\nuse clocker {{ Clocker }}\n{voice}\nlet piano = Clocker()\n\npub let w = Workbench()\n  .part(piano)\n  {part}.show(.row(items: [(1, piano)]))\n"
    );
    let mut packages = vec![PackageDoc {
        label: "clocker".into(),
        files: vec![Doc {
            path: "clocker.bench".into(),
            bytes: CLOCKER.replace(".frame", clock).as_bytes().to_vec(),
        }],
    }];
    if audio {
        packages.push(PackageDoc {
            label: "drone".into(),
            files: vec![Doc {
                path: "drone.bench".into(),
                bytes: DRONE.as_bytes().to_vec(),
            }],
        });
    }
    Open {
        program: Some(("w.bench".into(), text)),
        packages,
        book: Vec::new(),
    }
}

#[test]
fn a_frame_part_steps_beside_an_audio_part() {
    // the leaf's repro: wait for=2, then the roll's T is past 0. T moves by blocks of 256/48000 s, and the
    // roll steps at the 1/60 s grid points as T passes, so its last step is at least 1.9 s in.
    let mut page = Page::open(workbench(".frame", true));
    let b = page.run_script("wait for=2\nexpect state=piano.now above=1.9\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn a_frame_part_steps_alone_too() {
    // the same workbench with no audio part: the display frames drive the run, as before the fix
    let mut page = Page::open(workbench(".frame", false));
    let b = page.run_script("wait for=2\nexpect state=piano.now above=1.9\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn a_tick_part_steps_beside_an_audio_part() {
    // a .tick part beside audio stepped before the fix (its grid needs no frame input) and must still
    let mut page = Page::open(workbench(".tick(seconds: 1 / 60)", true));
    let b = page.run_script("wait for=2\nexpect state=piano.now above=1.9\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}
