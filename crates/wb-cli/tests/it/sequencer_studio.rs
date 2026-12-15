//! The sequencer studio in Bench (examples/sequencer-studio/), played headless by `wb run`: two rooms of shapes, a piano roll
//! and a synth. Each test names the item of `examples/gallery/sequencer-studio/COMPLETE.md` it holds. What a person sees
//! and hears (the picture, the sound through a device) is held by a screenshot, which a test cannot read.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn studio() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sequencer-studio/sequencer-studio.bench")
}

/// `wb run` on the studio with `script` on its stdin: the exit code and every line it printed.
fn play(extra: &[&str], script: &str) -> (i32, String) {
    let mut child = Command::new(WB)
        .arg("run")
        .arg(studio())
        .args(extra)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run wb");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(script.as_bytes())
        .expect("write the script");
    let o: Output = child.wait_with_output().expect("wb finishes");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.code().expect("exit code"), text)
}

/// Runs `script` and demands that every command held.
fn holds(script: &str) -> String {
    let (code, text) = play(&[], script);
    assert_eq!(code, 0, "the script failed:\n{text}");
    text
}

#[test]
fn the_studio_checks_clean_with_its_book() {
    // the check warns about nothing: the wires' overflow, the book, every name and the lowering of
    // its parts (the Workbench composition value is no Program that runs: its parts are)
    let o = Command::new(WB)
        .arg("bench")
        .arg("check")
        .arg("--deny-warnings")
        .arg(studio())
        .output()
        .expect("run wb");
    assert!(
        o.status.success(),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    let (code, text) = play(&["--book", "--diagnostics", "--layouts", "--size", "1400x900"], "");
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("W00"), "a render finding: {text}");
    assert!(
        text.contains("room: framed view, every element inside its box"),
        "{text}"
    );
    assert!(
        text.contains("keys: framed view, every element inside its box"),
        "{text}"
    );
}

// COMPLETE.md: shapes bounce in two separate rooms, and collisions are counted and flash.
#[test]
fn two_rooms_bounce_and_count_their_collisions() {
    let text = holds(
        "wait for=5\n\
         expect state=bells.hits above=3\n\
         expect state=drums.hits above=3\n\
         expect state=bells.count value=2\n\
         expect state=drums.count value=2\n\
         expect text=bells has=\"collisions\"\n",
    );
    assert!(text.contains("2 shapes"), "{text}");
}

// COMPLETE.md: collisions appear as notes on a scrolling piano roll with a keyboard at the left; the roll shows counts and
// the latest note per track.
#[test]
fn collisions_become_notes_on_a_roll_that_counts_them_per_track() {
    let text = holds(
        "wait for=6\n\
         expect state=piano.total above=5\n\
         expect text=piano has=\"Bells:\"\n\
         expect text=piano has=\"Drums:\"\n\
         expect pane=piano.keys has=\"Bells: \"\n\
         expect pane=piano.keys has=\"Drums: \"\n\
         expect pane=piano.keys has=\"C5\"\n\
         print pane=piano.keys\n",
    );
    // a keyboard: its white and black keys are rects at the left, 60 wide and 39 wide
    assert!(text.contains("width=\"60\" x=\"0\""), "white keys: {text}");
    assert!(text.contains("width=\"39\" x=\"0\""), "black keys: {text}");
    // each note is a mark of its shape: a triangle from the Bells, a square from the Drums
    assert!(text.contains("<polygon"), "a triangle mark: {text}");
}

// COMPLETE.md: the rooms differ: Bells (circle, triangle, high notes) and Drums (squares, low notes), each with its own
// track color.
#[test]
fn the_rooms_differ_in_shape_and_note_and_each_track_has_its_color() {
    let text = holds(
        "expect pane=bells.room has=\"E5\"\n\
         expect pane=bells.room has=\"<polygon\"\n\
         expect pane=bells.room has=\"<circle\"\n\
         expect pane=drums.room has=\"E3\"\n\
         expect state=drums.shapes[0] has=\"\\\"kind\\\":\\\"square\\\"\"\n\
         expect state=bells.shapes[1] has=\"\\\"kind\\\":\\\"triangle\\\"\"\n\
         expect pane=drums.room has=\"<rect fill=\"\n\
         wait for=6\n\
         print pane=piano.keys\n",
    );
    assert!(text.contains("#f4d371"), "the Bells' color: {text}");
    assert!(text.contains("#71d3f4"), "the Drums' color: {text}");
}

/// At bounce 1 both rooms still count hits and notes `after` seconds in, and go on counting.
fn keeps_going(after: u32, hits: u32, notes: u32) {
    holds(&format!(
        "wait for={after}\n\
         expect state=bells.hits above={hits}\n\
         expect state=drums.hits above={hits}\n\
         expect state=piano.total above={notes}\n\
         wait for=5\n\
         expect state=bells.hits changed=yes\n\
         expect state=drums.hits changed=yes\n\
         expect state=piano.total changed=yes\n"
    ));
}

/// A room that gives up speed counts no new hit between `after` seconds and `span` later.
fn falls_quiet(after: u32, span: u32) {
    holds(&format!(
        "set param=rebound value=0.6\n\
         wait for={after}\n\
         expect state=bells.hits above=0\n\
         wait for={span}\n\
         expect state=bells.hits changed=no\n"
    ));
}

// COMPLETE.md: the music keeps going: at bounce 1 both rooms still sound after the start.
#[test]
fn the_music_keeps_going_at_bounce_one() {
    keeps_going(12, 6, 12);
}

#[test]
#[ignore = "prerelease"]
fn the_music_keeps_going_at_bounce_one_a_long_while() {
    keeps_going(45, 20, 40);
}

// ... and a room that gives up speed falls quiet, so the slider is heard. It is quiet from about 15 s; a
// room at bounce 1 is not, so the check can fail.
#[test]
fn a_room_that_loses_speed_falls_quiet() {
    falls_quiet(20, 5);
}

#[test]
#[ignore = "prerelease"]
fn a_room_that_loses_speed_is_still_quiet_a_minute_on() {
    falls_quiet(60, 10);
}

// COMPLETE.md: add a shape by dragging in a room after choosing its kind and note.
#[test]
fn a_drag_launches_a_shape_of_the_chosen_kind_and_note() {
    holds(
        "wait for=1\n\
         press at=-25,42 view=bells.room\n\
         press at=-36,89 view=bells.room\n\
         wait for=0.05\n\
         press at=-36,89 view=bells.room\n\
         drag at=50,50 view=bells.room by=12,-20\n\
         wait for=0.1\n\
         expect state=bells.count value=3\n\
         expect state=bells.shapes[2] has=\"\\\"kind\\\":\\\"square\\\"\"\n\
         expect state=bells.shapes[2] has=\"\\\"pitch\\\":70\"\n\
         expect state=drums.count value=2\n",
    );
}

// COMPLETE.md: remove a shape by clicking it; Reset shapes brings back the declared set; Kick (Space) stirs both rooms.
#[test]
fn a_click_removes_a_shape_reset_brings_the_declared_ones_back_and_space_kicks() {
    holds(
        "set param=drumsGravity value=0\n\
         press at=20,20 view=bells.room\n\
         wait for=0.1\n\
         expect state=bells.count value=1\n\
         drag at=50,50 view=bells.room by=12,-20\n\
         wait for=0.1\n\
         expect state=bells.count value=2\n\
         press at=125,50 view=bells.room\n\
         wait for=0.1\n\
         expect state=bells.count value=2\n\
         expect state=bells.shapes[0] has=\"\\\"key\\\":\\\"high\\\"\"\n\
         expect state=bells.shapes[1] has=\"\\\"key\\\":\\\"higher\\\"\"\n\
         expect state=drums.shapes[0] has=\"\\\"vy\\\":0,\"\n\
         key code=Space\n\
         wait for=0.02\n\
         expect state=drums.shapes[0] has=\"\\\"vy\\\":-\"\n\
",
    );
}

// COMPLETE.md: choosing the next shape's kind and note: the room's side panel picks them, and its reset button resets.
#[test]
fn the_rooms_side_panel_picks_the_next_shape_and_its_note_and_resets() {
    holds(
        "press at=-25,42 view=bells.room\n\
         press at=-14,89 view=bells.room\n\
         wait for=0.1\n\
         expect state=bells.nextKind has=\"square\"\n\
         expect state=bells.nextPitch value=73\n\
         expect state=drums.nextKind has=\"circle\"\n\
         expect pane=bells.room has=\"next note C#5\"\n\
         drag at=50,50 view=bells.room by=12,-20\n\
         wait for=0.1\n\
         expect state=bells.shapes[2] has=\"\\\"kind\\\":\\\"square\\\"\"\n\
         expect state=bells.shapes[2] has=\"\\\"pitch\\\":73\"\n\
         expect state=bells.count value=3\n\
         press at=125,50 view=bells.room\n\
         wait for=0.1\n\
         expect state=bells.count value=2\n",
    );
}

// COMPLETE.md: move a peg by its handle, written into the file.
#[test]
fn dragging_a_pegs_handle_writes_its_place_into_the_file() {
    let text = holds(
        "drag grip=bells.peg[left].x by=5,0\n\
         expect path=bells.peg[left].x value=37\n\
         expect pane=bells.room has=\"cx=\\\"37\\\"\"\n",
    );
    assert!(text.contains(".peg(left, x: 37.0, y: 68.0"), "the edit: {text}");
}

// COMPLETE.md: change gravity and bounce while it plays.
#[test]
fn gravity_and_bounce_change_while_it_plays() {
    let text = holds(
        "wait for=1\n\
         set param=bellsGravity value=200\n\
         set param=rebound value=0.8\n\
         wait for=2\n\
         expect state=bells.hits above=0\n",
    );
    assert!(text.contains("param(200.0, in: 0.0...250.0)"), "{text}");
}

// COMPLETE.md: on the roll: snap to a scale, freeze, wipe, mute a track, change the seconds shown.
#[test]
fn the_roll_snaps_to_a_scale_freezes_wipes_mutes_and_changes_its_window() {
    let text = holds(
        "control name=piano.scale value=.chromatic\n\
         wait for=0.1\n\
         expect text=piano has=\"scale chromatic\"\n\
         control name=piano.scale value=.pentatonic\n\
         wait for=8\n\
         expect state=piano.total above=3\n\
         control name=piano.freeze value=true\n\
         wait for=0.1\n\
         expect text=piano has=\"frozen\"\n\
         wait for=3\n\
         expect state=piano.total changed=no\n\
         control name=piano.freeze value=false\n\
         wait for=3\n\
         expect state=piano.total changed=yes\n\
         press el=piano.keys/5/0/0\n\
         wait for=0.1\n\
         expect text=piano has=\"Bells (muted)\"\n\
         control name=piano.wipe press=wipe\n\
         wait for=0.1\n\
         expect text=piano has=\"Drums: \"\n\
         set param=seconds value=12\n\
         wait for=0.1\n",
    );
    assert!(
        text.contains("let seconds = param(12.0, in: 2.0...20.0)"),
        "the window is the slider's: {text}"
    );
}

/// The declared notes E4 and E5 are not in C minor, so they sound a half step lower: `after` seconds in,
/// the snapped pitches are in the marks and the declared ones never are.
fn scale_snaps(after: u32) {
    holds(&format!(
        "control name=piano.scale value=.minor\n\
         wait for={after}\n\
         expect state=piano.marks has=\"\\\"pitch\\\":51,\"\n\
         expect state=piano.marks has=\"\\\"pitch\\\":75,\"\n\
         expect state=piano.marks lacks=\"\\\"pitch\\\":52,\"\n\
         expect state=piano.marks lacks=\"\\\"pitch\\\":76,\"\n"
    ));
}

// The scale snaps: the declared notes E4 and E5 are not in C minor, so they sound a half step lower.
#[test]
fn a_scale_snaps_notes_down_to_its_steps() {
    scale_snaps(10);
}

#[test]
#[ignore = "prerelease"]
fn a_scale_snaps_notes_down_to_its_steps_a_long_while() {
    scale_snaps(25);
}

// COMPLETE.md: sound. The roll's accepted notes play through the synth: the core makes samples, and a muted roll makes none.
#[test]
fn the_notes_are_heard_and_a_muted_roll_is_silent() {
    holds(
        "wait for=6\n\
         expect audio=peak above=-40\n\
         press el=piano.keys/5/0/0\n\
         press el=piano.keys/6/0/0\n\
         wait for=2\n\
         audio\n\
         wait for=3\n\
         expect audio=silent\n\
         press el=piano.keys/5/0/0\n\
         press el=piano.keys/6/0/0\n\
         wait for=4\n\
         expect audio=sound\n",
    );
}
