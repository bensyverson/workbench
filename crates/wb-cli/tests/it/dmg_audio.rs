//! The DMG games' sound (`examples/dmg/`): square and noise beeps from the games' rules, heard through the kit's
//! `.audio` output and read headlessly by `wb run`'s `expect audio=`. A game that is silent until something happens
//! and beeps at the right pitch when it does is the contract; the pitches are the games' own (`hit`, `miss`, `ate`,
//! `died` rules), asserted within a few cents.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn repo(rel: &str) -> String {
    let p: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel);
    p.to_string_lossy().into_owned()
}

/// `wb run <file>` with `script` on a stdin that is a pipe: the exit code and every line it printed.
fn play(file: &str, script: &str) -> (i32, String) {
    let mut child = Command::new(WB)
        .arg("run")
        .arg(file)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn wb");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(script.as_bytes())
        .expect("write script");
    let o: Output = child.wait_with_output().expect("wait");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.code().expect("exit code"), text)
}

fn holds(file: &str, script: &str) -> String {
    let (code, text) = play(file, script);
    assert_eq!(code, 0, "the script failed:\n{text}");
    text
}

fn mole() -> String {
    repo("examples/dmg/mole.bench")
}

fn snake() -> String {
    repo("examples/dmg/snake.bench")
}

#[test]
fn mole_is_silent_until_something_happens() {
    holds(&mole(), "wait for=0.5\nexpect audio=silent\n");
}

#[test]
fn a_whack_on_an_empty_hole_is_a_noise_buzz() {
    // the cursor starts on the middle hole and no mole is up yet at 0.1 s
    let text = holds(
        &mole(),
        "wait for=0.1\nexpect audio=silent\n\
         control name=pad press=a\n\
         wait for=0.2\n\
         expect audio=sound\n\
         expect text=game has=\"misses=1\\n\"\n",
    );
    assert!(text.contains("audio"), "{text}");
}

#[test]
fn a_hit_is_a_square_beep_at_the_hit_pitch() {
    // seed 7: the first mole rises at 0.75 s and the bot whacks it in the frames after 0.78 s (a wait lands on a whole block)
    holds(
        &mole(),
        "control name=auto value=true\n\
         wait for=0.8\n\
         expect audio=silent\n\
         wait for=0.05\n\
         expect audio=pitch value=1175 within=20\n\
         expect text=game has=\"score=1\\n\"\n",
    );
}

#[test]
fn snake_eating_a_berry_is_a_square_beep() {
    // the berry is four steps (40 frames, 0.65 s) ahead of the head
    holds(
        &snake(),
        "wait for=0.6\nexpect audio=silent\n\
         wait for=0.15\n\
         expect audio=pitch value=880 within=30\n\
         expect text=game has=\"len=4\\n\"\n",
    );
}

#[test]
fn snake_dying_on_the_wall_is_noise() {
    // left of the head is its own body, so steer up and run into the wall ring: no pitch, a sound
    let text = holds(
        &snake(),
        "control name=pad press=up\n\
         wait for=0.1\n\
         audio\n\
         wait for=2\n\
         expect text=game has=\"over=1\\n\"\n\
         expect audio=sound\n",
    );
    assert!(text.contains("over=1"), "{text}");
}

#[test]
fn one_part_holds_the_screen_and_the_sound_since_a_frame_is_a_block() {
    // the probe behind `project/2026-12-15-dmg-audio-design.md`: an audio clock of 800 samples at 48000 is a step every 1/60 s,
    // so the game's frame count after a second is 60 and no second part is needed
    holds(&mole(), "wait for=1\nexpect text=game has=\"frame 60\\n\"\n");
}
