//! The metronome (`examples/metronome/`), the smallest non-game sound: a tick at the start of each beat, read headlessly by
//! `wb run`'s `expect audio=`. It is the second consumer of the kit's audio output beside the DMG games, and the Program
//! `web/audio.js`'s ring setting is shown on in `scripts/audio-lag/README.md`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn metronome() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/metronome/metronome.bench")
}

fn play(args: &[&str], script: &str) -> (i32, String) {
    let mut child = Command::new(WB)
        .arg("run")
        .arg(metronome())
        .args(args)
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
    let o = child.wait_with_output().expect("wait");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.code().expect("exit code"), text)
}

#[test]
fn it_checks_clean() {
    let o = Command::new(WB)
        .args(["bench", "check", "--deny-warnings"])
        .arg(metronome())
        .output()
        .expect("run wb");
    assert!(
        o.status.success(),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
}

#[test]
fn a_tick_at_each_beat_and_silence_between() {
    // 120 a minute: a beat every half second, the tick the first 30 ms of it
    let (code, text) = play(
        &[],
        "wait for=0.1\n\
         expect audio=pitch value=1000 within=30\n\
         wait for=0.3\n\
         expect audio=silent\n\
         wait for=0.2\n\
         expect audio=sound\n",
    );
    assert_eq!(code, 0, "{text}");
}
