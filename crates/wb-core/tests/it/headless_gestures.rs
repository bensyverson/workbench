//! Gestures on views and `expect` on the headless page (leaf Qbg9Gf): each gesture is built as the page builds it and goes
//! through the core's own routing, so a pad wired to the wrong index fails a script that presses the pad the person sees.
//! The workbenches: a drum pad fixture (`headless_pads.bench`, pads as `hold(<input>, <index>)` elements), the FM synth's
//! keyboard (a Program on an audio clock), and Lens Bench's section view (Grips in a framed view).

use super::headless_page::{example, program};
use wb_core::headless::{Batch, Block, Page, Row, Status, batch_text};

const PADS: &str = include_str!("headless_pads.bench");

fn pads(snare_index: u32) -> Page {
    Page::open(program(&PADS.replace("{{SNARE}}", &snare_index.to_string())))
}

fn failed_with(b: &Block, code: &str) -> bool {
    matches!(&b.status, Status::Error { code: c, .. } if c == code)
}

fn message(b: &Block) -> String {
    match &b.status {
        Status::Error { message, tip, .. } => format!("{message} / {tip}"),
        s => format!("{s:?}"),
    }
}

fn edits(b: &Batch) -> Vec<(String, usize, String, String)> {
    b.blocks
        .iter()
        .flat_map(|bl| bl.rows.iter())
        .filter_map(|r| match r {
            Row::Edit { file, line, old, new } => Some((file.clone(), *line, old.clone(), new.clone())),
            _ => None,
        })
        .collect()
}

const PAD_SCRIPT: &str =
    "hold label=\"Snare\" for=0.2\nexpect text=drums has=\"voice: snare\"\nexpect out=last value=37\n";

// ---- the drum pad fixture: criterion 1 ----

#[test]
fn a_pad_pressed_by_its_label_plays_the_voice_the_script_expects() {
    let mut page = pads(37);
    let b = page.run_script(PAD_SCRIPT);
    assert!(!b.failed(), "{}", batch_text(&b));
    assert_eq!(b.counts(), (3, 0, 0));
}

#[test]
fn a_pad_wired_to_the_wrong_index_fails_the_script_that_presses_it_by_its_label() {
    let mut page = pads(38);
    let b = page.run_script(PAD_SCRIPT);
    assert!(b.failed(), "{}", batch_text(&b));
    assert!(failed_with(&b.blocks[1], "WB026"), "{}", batch_text(&b));
    assert!(
        message(&b.blocks[1]).contains("voice: hat"),
        "{}",
        message(&b.blocks[1])
    );
    // a failed assertion changes nothing, so the next line still ran, and failed on the same wrong voice
    assert!(failed_with(&b.blocks[2], "WB026"), "{}", batch_text(&b));
}

#[test]
fn a_hold_without_for_stays_down_until_release_and_the_release_lets_go() {
    let mut page = pads(37);
    let b = page.run_script(
        "hold label=Kick\nwait for=0.3\nexpect text=drums has=\"held 1\"\nrelease label=Kick\nwait for=0.3\nexpect text=drums has=\"held 0\"\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
    // the pad is marked held while the pointer is down, as the page marks it
    let mut page = pads(37);
    let b = page.run_script(
        "hold label=Kick\nwait for=0.2\nprint pane=pads_view\nrelease\nwait for=0.2\nprint pane=pads_view\n",
    );
    let text = batch_text(&b);
    // the pad carries the pointer-gesture mark (`hits: .marked` layers let it through) and, while held, data-held
    assert!(
        text.contains("<div data-held=\"\" wb-gesture=\"\">Kick</div>"),
        "{text}"
    );
    assert!(
        text.rfind("data-held").unwrap() < text.rfind("<div wb-gesture=\"\">Kick</div>").unwrap(),
        "{text}"
    );
}

#[test]
fn a_press_is_a_hold_let_go_at_one_instant_and_the_run_hears_both() {
    let mut page = pads(37);
    let b = page.run_script("press label=Hat\nwait for=0.3\nexpect text=drums has=\"voice: hat, held 0\"\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn the_computer_key_a_control_takes_goes_through_the_key_table() {
    let mut page = pads(37);
    // the Control's second key is KeyS: pad 37
    let b = page.run_script("key code=KeyS for=0.2\nexpect out=last value=37\nkey code=KeyQ\n");
    assert_eq!(b.blocks[0].status, Status::Ok, "{}", batch_text(&b));
    assert_eq!(b.blocks[1].status, Status::Ok, "{}", batch_text(&b));
    assert!(failed_with(&b.blocks[2], "WB031"), "{}", batch_text(&b));
    assert!(
        message(&b.blocks[2]).contains("KeyS"),
        "the tip names the keys: {}",
        message(&b.blocks[2])
    );
}

// ---- the FM synth: criterion 3 ----

#[test]
fn an_fm_synth_key_held_half_a_second_by_its_label_sounds_and_its_release_ends_it() {
    let mut page = Page::open(example("fm-synth", "fm-synth.bench"));
    // The wait renders the FM synth's audio (about real time in a debug build), so it is only long enough to outlast
    // the release: epiano's is 0.35 s, and a second after the key comes up is nearly three of them. It was 2.
    let b = page.run_script(
        "expect text=epiano has=\"0 of 6 voices sounding\"\nhold label=\"60\" for=0.5\nexpect text=epiano has=\"1 of 6 voices sounding\"\nwait for=1\nexpect text=epiano has=\"0 of 6 voices sounding\"\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
    // the clock moved the half second the key was held
    let t = b.blocks[1].rows.iter().find_map(|r| match r {
        Row::At(t) => Some(*t),
        _ => None,
    });
    assert!((t.unwrap() - 0.5).abs() < 0.02, "{t:?}");
}

#[test]
fn an_fm_synth_key_held_with_no_for_sounds_until_released() {
    let mut page = Page::open(example("fm-synth", "fm-synth.bench"));
    // The waits render the FM synth's audio (about real time in a debug build); they need only outlast the release:
    // epiano's is 0.35 s, so a second after the release is nearly three of them, and the voice is gone and the text
    // has changed by then. The second wait was 3.
    let b = page.run_script(
        "hold label=\"60\"\nwait for=1\nexpect text=epiano has=\"1 of 6 voices sounding\"\nexpect text=epiano changed=no\nrelease\nwait for=1\nexpect text=epiano changed=yes\nexpect text=epiano has=\"0 of 6 voices sounding\"\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
}

// ---- Lens Bench's Grips: criterion 2 ----

#[test]
fn a_grip_dragged_in_frame_units_writes_its_literal_and_the_edit_row_shows_it() {
    let mut page = Page::open(example("lens-bench", "lens-bench.bench"));
    let b = page.run_script(
        "expect path=design.surface[0].radius value=83.6\ndrag grip=design.surface[0].radius by=5,0\nexpect path=design.surface[0].radius above=83.6\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
    let e = edits(&b);
    assert_eq!(e.len(), 1, "{}", batch_text(&b));
    let (file, line, old, new) = &e[0];
    assert_eq!(file, "lens-bench.bench");
    // the line the surface's radius sits on, wherever the file's header puts it
    let src = std::fs::read_to_string(format!(
        "{}/../../examples/lens-bench/lens-bench.bench",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("the example reads");
    let row = src
        .lines()
        .position(|l| l.contains("radius: 83.6,"))
        .expect("the first surface")
        + 1;
    assert_eq!(*line, row, "the first surface is on line {row}");
    assert!(old.contains("radius: 83.6,"), "{old}");
    assert!(new.contains("radius: 88.5,"), "{new}");
    // the drag ends with the pointer up, so the Grip committed: one undoable edit
    assert!(
        batch_text(&b).contains(&format!("edit lens-bench.bench:{row}")),
        "{}",
        batch_text(&b)
    );
}

#[test]
fn a_drag_goes_to_a_point_or_along_a_path_in_frame_units_by_its_grip_el_or_place() {
    let by = |script: &str| {
        let mut page = Page::open(example("lens-bench", "lens-bench.bench"));
        let b = page.run_script(script);
        assert!(!b.failed(), "{}", batch_text(&b));
        edits(&b).into_iter().next().map(|e| e.3)
    };
    let want = by("drag grip=design.surface[0].radius by=5,0\n");
    assert!(want.is_some());
    // the same drag by a path of the same end point, in more steps
    assert_eq!(
        by("drag grip=design.surface[0].radius path=5,0;8.015276,-22.25 steps=3\n"),
        want,
        "the Grip's own point is 3.015276,-22.25"
    );
    // the same drag by the element's key path (an unkeyed node: its place), and by place with the view
    assert_eq!(by("drag el=design.view.crossSection/19/0/0 to=8.015276,-22.25\n"), want);
    assert_eq!(
        by("drag view=design.view.crossSection at=3.015276,-22.25 by=5,0\n"),
        want
    );
}

#[test]
fn names_gives_a_grip_by_the_literal_it_writes_with_its_landed_point() {
    let mut page = Page::open(example("lens-bench", "lens-bench.bench"));
    let t = batch_text(&page.run_script("names\n"));
    assert!(
        t.contains("element drag grip=design.surface[0].radius by=0,0  # at 3.015276,-22.25"),
        "{t}"
    );
}

// ---- addressing and refusals ----

#[test]
fn an_unknown_element_is_refused_with_what_is_under_the_nearest_path_that_exists() {
    let mut page = pads(37);
    let b = page.run_script("press el=pads_view/snar\n");
    assert!(failed_with(&b.blocks[0], "WB022"), "{}", batch_text(&b));
    let m = message(&b.blocks[0]);
    assert!(m.contains("pads_view/snare") && m.contains("pads_view/kick"), "{m}");
    let b = page.run_script("press el=nowhere/x\n");
    assert!(message(&b.blocks[0]).contains("pads_view"), "{}", message(&b.blocks[0]));
    let b = page.run_script("press label=Cymbal\n");
    assert!(message(&b.blocks[0]).contains("\"Kick\""), "{}", message(&b.blocks[0]));
}

#[test]
fn an_ambiguous_label_is_an_error_that_lists_each_match_by_key_path() {
    // the fixture has two pads labeled "Clap"
    let mut page = pads(37);
    let b = page.run_script("hold label=Clap\n");
    assert!(failed_with(&b.blocks[0], "WB022"), "{}", batch_text(&b));
    let m = message(&b.blocks[0]);
    assert!(
        m.contains("el=pads_view/clap") && m.contains("el=pads_view/clap2") && m.contains("labeled \"Clap\""),
        "{m}"
    );
    // a view= names the view the label is looked for in, and an unknown view is refused with the views
    let b = page.run_script("hold label=Kick view=pads_view\nrelease\nhold label=Kick view=nope\n");
    assert_eq!(b.counts(), (2, 1, 0), "{}", batch_text(&b));
    assert!(message(&b.blocks[2]).contains("pads_view"), "{}", message(&b.blocks[2]));
}

#[test]
fn nothing_listening_and_nothing_held_are_refused() {
    let mut page = pads(37);
    // the view's root listens to nothing, so a press on it, or on empty space by place, is heard by no one
    for line in ["press el=pads_view", "press view=pads_view at=1,1"] {
        let b = page.run_script(line);
        assert!(failed_with(&b.blocks[0], "WB030"), "{}", batch_text(&b));
    }
    let b = page.run_script("release");
    assert!(failed_with(&b.blocks[0], "WB022"), "{}", batch_text(&b));
    assert!(
        message(&b.blocks[0]).contains("none is held"),
        "{}",
        message(&b.blocks[0])
    );
    // a release by element lets go only what is held there, and says what is held
    let b = page.run_script("hold label=Kick\nrelease label=Hat\n");
    assert!(failed_with(&b.blocks[1], "WB022"), "{}", batch_text(&b));
    assert!(
        message(&b.blocks[1]).contains("el=pads_view/kick"),
        "{}",
        message(&b.blocks[1])
    );
}

#[test]
fn a_failed_gesture_cascades_the_acts_after_it() {
    let mut page = pads(37);
    let b = page.run_script("press label=Cymbal\nwait for=1\nexpect out=last value=0\n");
    assert!(failed_with(&b.blocks[0], "WB022"), "{}", batch_text(&b));
    assert_eq!(b.counts(), (0, 1, 2));
}

// ---- expect ----

#[test]
fn expect_reads_an_output_a_text_a_pane_and_a_diagnostics_list() {
    let mut page = pads(37);
    let b = page.run_script(
        "expect out=last value=0\nexpect out=last below=1\nexpect out=last above=-1\nexpect text=drums has=\"voice: none\"\nexpect text=drums lacks=snare\nexpect pane=pads_view has=Snare\nexpect diag=error\nexpect diag=all\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
    let b = page.run_script("expect out=last value=0 within=0.5\nexpect out=last value=1 within=0.5\nexpect out=last above=0\nexpect out=last below=0\nexpect text=drums has=nothing\nexpect text=drums lacks=voice\n");
    let ok: Vec<bool> = b.blocks.iter().map(|x| x.status == Status::Ok).collect();
    assert_eq!(ok, [true, false, false, false, false, false], "{}", batch_text(&b));
    assert!(
        b.blocks[1..].iter().all(|x| failed_with(x, "WB026")),
        "{}",
        batch_text(&b)
    );
}

#[test]
fn expect_changed_compares_with_the_previous_expect_or_print_of_the_subject() {
    let mut page = pads(37);
    let b = page.run_script(
        "print\nexpect text=drums changed=no\nhold label=Hat for=0.3\nexpect text=drums changed=yes\nexpect text=drums changed=no\nexpect out=last changed=yes\n",
    );
    let st: Vec<bool> = b.blocks.iter().map(|x| x.status.failed()).collect();
    // `out=last` has no earlier reading: refused, not guessed
    assert_eq!(st, [false, false, false, false, false, true], "{}", batch_text(&b));
    assert!(
        message(&b.blocks[5]).contains("no earlier reading"),
        "{}",
        batch_text(&b)
    );
    let b = page.run_script("expect text=drums changed=yes\n");
    assert!(failed_with(&b.blocks[0], "WB026"), "{}", batch_text(&b));
}

#[test]
fn expect_refuses_what_does_not_resolve() {
    let mut page = pads(37);
    for (line, code) in [
        ("expect out=nope value=1", "WB022"),
        ("expect text=nope has=a", "WB022"),
        ("expect pane=nope has=a", "WB022"),
        ("expect path=nope above=1", "WB022"),
        ("expect diag=loud", "WB022"),
        ("expect out=last above=many", "WB022"),
    ] {
        let b = page.run_script(line);
        assert!(failed_with(&b.blocks[0], code), "{line}: {}", batch_text(&b));
    }
}

#[test]
fn expect_diag_fails_on_a_row_of_the_page_diagnostics() {
    let mut page = Page::open(program("bench 1\nfn one() -> int { return \"text\" }\n"));
    let b = page.run_script("expect diag=error\nexpect diag=error has=\"main.bench 2:\"\nexpect diag=warning\n");
    assert!(failed_with(&b.blocks[0], "WB026"), "{}", batch_text(&b));
    assert_eq!(b.blocks[1].status, Status::Ok);
    assert_eq!(b.blocks[2].status, Status::Ok);
}

#[test]
fn gestures_print_the_same_twice() {
    let run = || {
        let mut p = Page::open(example("lens-bench", "lens-bench.bench"));
        let b = p.run_script("drag grip=design.surface[1].t by=2,0\nhold label=\"Optimize radii\"\nwait for=0.1\nrelease\nprint pane=design.view.readouts\n");
        batch_text(&b)
    };
    let text = run();
    assert!(text.contains("  edit lens-bench.bench:"), "{text}");
    assert_eq!(text, run());
}

// ---- what the verbs unlock for audio.rs and shot.rs (leaf uIN1DL) ----

#[test]
fn an_fm_synth_key_held_by_its_label_makes_sound_the_audio_read_hears() {
    let mut page = Page::open(example("fm-synth", "fm-synth.bench"));
    let b = page.run_script("hold label=\"60\" for=0.5\nexpect audio=peak above=-40\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    // a window with no key held is silent: the same bound fails
    let mut page = Page::open(example("fm-synth", "fm-synth.bench"));
    let b = page.run_script("wait for=0.5\nexpect audio=peak above=-40\n");
    assert!(failed_with(&b.blocks[1], "WB026"), "{}", batch_text(&b));
}

#[test]
fn a_whole_shot_after_a_drag_writes_the_panel_png_and_the_view_svg_holding_the_moved_element() {
    let mut page = Page::open(example("lens-bench", "lens-bench.bench"));
    let b = page.run_script("shot file=a\ndrag grip=design.surface[0].radius by=5,0\nshot file=b\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let files = |block: usize| -> Vec<(String, Vec<u8>)> {
        b.blocks[block]
            .rows
            .iter()
            .filter_map(|r| match r {
                Row::File { path, bytes } => Some((path.clone(), bytes.clone())),
                _ => None,
            })
            .collect()
    };
    let svgs = |fs: &[(String, Vec<u8>)]| -> String {
        fs.iter()
            .filter(|(p, _)| p.ends_with(".svg"))
            .map(|(_, d)| String::from_utf8_lossy(d).into_owned())
            .collect()
    };
    let after = files(2);
    assert!(
        after
            .iter()
            .any(|(p, d)| p.ends_with(".png") && d.starts_with(&[0x89, b'P', b'N', b'G'])),
        "a panel png"
    );
    assert!(svgs(&after).contains("<svg"), "a view svg");
    assert_ne!(svgs(&files(0)), svgs(&after), "the moved element is in the view markup");
}

#[test]
fn a_shot_after_a_grip_drag_shows_the_moved_element() {
    let mut page = Page::open(example("lens-bench", "lens-bench.bench"));
    let b = page.run_script(
        "shot file=a pane=design.view.crossSection\ndrag grip=design.surface[0].radius by=5,0\nshot file=b pane=design.view.crossSection\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
    let svg = |block: usize| {
        b.blocks[block]
            .rows
            .iter()
            .find_map(|r| match r {
                Row::File { path, bytes } if path.ends_with(".svg") => Some(String::from_utf8(bytes.clone()).unwrap()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("an svg in block {block}"))
    };
    let (before, after) = (svg(0), svg(2));
    assert_ne!(before, after, "the view changed");
    // the moved element: a line of the markup that is in one shot and not the other, and it is a Grip's circle or the lens it moves
    let (a, z): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
    assert!(
        z.iter().any(|l| !a.contains(l)),
        "the after shot holds a line the before shot lacks"
    );
    assert!(after.contains("wb-grip"), "the Grips are still there");
}

// ---- Grips the page draws disabled: a field a top-level `let` feeds (leaf L1jdxx) ----

/// A single-Program page with three handles: one on a field whose literal is at the call (a Grip the page draws
/// live), one on a field a top-level `let` feeds, and one on a `Param<f64>` field a top-level `let`'s param feeds.
/// The two the `let` feeds are drawn disabled with H011 (`[path.literal]`: no literal at this call); the headless
/// page must agree with the page: `names` offers no drag on a disabled Grip, and `drag` refuses it with the code
/// the page draws, holding nothing.
const GRIP_LET: &str = r#"bench 1
use view { Node, Extent, View, el, grip }

// A range the file holds in a `let`: a handle on a field it feeds has no literal at its call.
let spare: f64 in 0...100 = 40.0
// A param the file holds in a `let`: its slider writes it by name; a handle on the field cannot.
let speedAt = param(2.0, in: 0...10)

/// Two units across the board: x right, y up from its corner; the frame a handle's `at` lands in.
frame board: 2

record State { n: int }
pub builder GripDesk {
  gap: f64 in 0...100 = 1.5,
  held: f64 in 0...100,
  speed: Param<f64>,
}
pub language GripDesk {
  fn clock(p: GripDesk) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: GripDesk) -> State { return State(n: 0) }
  fn step(st: inout State, p: GripDesk) { st.n += 0 }
}
pub let desk = GripDesk().gap(1.5).held(spare).speed(speedAt)

pub ui GripDesk {
  frame board(st: State, p: GripDesk) -> Extent {
    return Extent(min: vec2(0.0, 0.0), max: vec2(100.0, 100.0))
  }

  /// Handles
  fn handles(st: State, p: GripDesk, v: View) -> Node @ board {
    return el(.svg, .(), [
      el(.circle, .(at: vec2(20.0, 20.0), r: 6.0, on: grip(.length(to: p.gap, axis: vec2(1.0, 0.0)))), []),
      el(.circle, .(at: vec2(40.0, 40.0), r: 6.0, on: grip(.length(to: p.held, axis: vec2(1.0, 0.0)))), []),
      el(.circle, .(at: vec2(60.0, 20.0), r: 6.0, on: grip(.length(to: p.speed.value, axis: vec2(1.0, 0.0)))), []),
    ])
  }
}
"#;

#[test]
fn a_grip_the_page_draws_disabled_is_refused_by_drag_with_the_code_the_page_draws() {
    for addr in ["desk.held", "desk.speed.value"] {
        let mut page = Page::open(program(GRIP_LET));
        let b = page.run_script(&format!("drag grip={addr} by=2,0\n"));
        assert!(
            failed_with(&b.blocks[0], "H011"),
            "drag grip={addr}: {}",
            batch_text(&b)
        );
        assert!(
            edits(&b).is_empty(),
            "drag grip={addr} wrote something: {}",
            batch_text(&b)
        );
    }
}

#[test]
fn a_grip_with_a_literal_at_its_call_still_drags_while_its_neighbours_are_refused() {
    let mut page = Page::open(program(GRIP_LET));
    let b = page.run_script("drag grip=desk.gap by=5,0\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let e = edits(&b);
    assert_eq!(e.len(), 1, "one edit of the literal: {}", batch_text(&b));
    assert!(
        e[0].3.contains(".gap("),
        "the edit is of the gap's literal: {}",
        batch_text(&b)
    );
}

#[test]
fn names_offers_no_drag_on_a_grip_the_page_draws_disabled() {
    let mut page = Page::open(program(GRIP_LET));
    let t = batch_text(&page.run_script("names\n"));
    // the live Grip is offered as it is
    assert!(t.contains("element drag grip=desk.gap by=0,0"), "{t}");
    // the two the page draws disabled are not offered as lines that run
    assert!(!t.contains("element drag grip=desk.held"), "{t}");
    assert!(!t.contains("element drag grip=desk.speed.value"), "{t}");
    // but they are listed, as comments, with the reason the page gives
    assert!(t.contains("# drag grip=desk.held"), "{t}");
    assert!(t.contains("# drag grip=desk.speed.value"), "{t}");
    assert!(t.contains("H011"), "the note names the code the page draws: {t}");
}
