//! Lens Bench's handles and focus (leaf Pmnx5W): items 1, 2, 3 and 9 of `examples/gallery/lens-bench/COMPLETE.md`, over
//! `examples/lens-bench/`. A drag of a handle on the cross-section previews through the run and, let go, commits one
//! edit of the workbench file at the literal the handle names (the designs' surfaces live in the workbench file's
//! chain; a literal in a package file is written in that file, `session_bench_package_grip.rs`). The focus is a Control
//! the `step` hook answers: the best focus is compared with the JS reference's
//! (`examples/gallery/lens-bench/lensbench/optics/spots.js`, `bestShift`), whose values were printed by node and are
//! pasted here.

use super::lens_bench_fixture::{WORKBENCH, case, close, num, play_with, run_files, with_params};
use wb_abi::schema::event;
use wb_abi::{Event, MeasureAnswer, MeasureJob, Patch, Request};
use wb_core::live::Commit;
use wb_core::live_bench::LiveBench;

fn open() -> LiveBench {
    LiveBench::open("lens-bench.bench", WORKBENCH, &run_files())
        .expect("composes")
        .expect("holds a workbench")
}

fn pointer(kind: u32, node: u32, at: [f32; 2]) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: at[0],
        y: at[1],
        box_w: 1000.0,
        box_h: 1000.0,
        value: String::new(),
        under: vec![],
    }
}

/// The ids of the dots that listen for a press, in creation order: the cross-section's handles (the Controls' buttons
/// listen too, and are not dots).
fn handles(patches: &[Patch]) -> Vec<u32> {
    let dots: Vec<u32> = patches
        .iter()
        .filter_map(|p| match p {
            Patch::Create { id, tag, .. } | Patch::CreateBefore { id, tag, .. } if tag == "circle" => Some(*id),
            _ => None,
        })
        .collect();
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_DOWN && dots.contains(id) => Some(*id),
            _ => None,
        })
        .collect()
}

/// `text` with the commit applied, as the editor core applies it.
fn apply(text: &str, c: &Commit) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out = units[..c.start as usize].to_vec();
    out.extend_from_slice(&c.text);
    out.extend_from_slice(&units[(c.start + c.del) as usize..]);
    String::from_utf16(&out).expect("text")
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Radius,
    Semi,
    Gap,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Radius => "radius",
            Kind::Semi => "semi",
            Kind::Gap => "t",
        }
    }
}

/// The double Gauss's handles in the order the section draws them: per surface a radius (not the stop's, which is
/// flat), its semi-diameter, and the gap behind it (not the last surface's).
fn handle_order() -> Vec<(usize, Kind)> {
    let stop = 5;
    let last = 10;
    let mut out = Vec::new();
    for i in 0..=last {
        if i != stop {
            out.push((i, Kind::Radius));
        }
        out.push((i, Kind::Semi));
        if i != last {
            out.push((i, Kind::Gap));
        }
    }
    out
}

/// The number written after `<word>: ` in a surface's line.
fn field(line: &str, word: &str) -> f64 {
    let at = line
        .find(&format!("{word}: "))
        .unwrap_or_else(|| panic!("no {word} in {line}"))
        + word.len()
        + 2;
    let rest = &line[at..];
    let end = rest.find([',', ')']).expect("the literal's end");
    rest[..end]
        .trim()
        .parse()
        .unwrap_or_else(|_| panic!("{word} in {line}"))
}

/// Drags the handle of `surface`'s `kind` by `(dx, dy)` pixels in a 1000 by 1000 box, lets go, and gives that
/// surface's line before and after; the text has changed on that line alone.
fn drag(surface: usize, kind: Kind, dx: f32, dy: f32) -> (String, String) {
    let mut b = open();
    let hs = handles(&b.show());
    let order = handle_order();
    assert_eq!(
        hs.len(),
        order.len(),
        "one handle for each radius, semi-diameter and gap: {hs:?}"
    );
    let h = hs[order.iter().position(|e| *e == (surface, kind)).expect("a handle")];
    let base = b.in_force().to_owned();
    b.event(&pointer(event::POINTER_DOWN, h, [500.0, 500.0]));
    b.event(&pointer(event::POINTER_MOVE, h, [500.0 + dx, 500.0 + dy]));
    b.frame(0.016);
    assert_ne!(b.in_force(), base, "the preview is in force");
    assert!(b.take_commits().pop().is_none(), "a preview commits nothing");
    b.event(&pointer(event::POINTER_UP, h, [500.0 + dx, 500.0 + dy]));
    let commit = b.take_commits().pop().expect("a release commits");
    let after = apply(&base, &commit);
    assert_eq!(after, b.in_force(), "what the editor will hold is what the run holds");
    assert!(b.take_commits().pop().is_none(), "the commit is given once");
    let (was, now): (Vec<&str>, Vec<&str>) = (base.lines().collect(), after.lines().collect());
    assert_eq!(was.len(), now.len());
    let lines: Vec<usize> = (0..was.len()).filter(|i| was[*i] != now[*i]).collect();
    let first = was
        .iter()
        .position(|l| l.contains(".surface(radius: 83.6"))
        .expect("the first surface");
    assert_eq!(lines, vec![first + surface], "only surface {} changes", surface + 1);
    (was[first + surface].to_owned(), now[first + surface].to_owned())
}

/// A held handle's preview changes the text in force, and the findings' ranges follow it: a finding after the dragged
/// literal keeps pointing at the same words (leaf CMWhb8).
#[test]
fn findings_track_the_previewed_text_during_a_held_drag() {
    let unknown = WORKBENCH.replace("glass: \"623569\"", "glass: \"N-SK99\"");
    let mut b = LiveBench::open("lens-bench.bench", &unknown, &run_files())
        .expect("composes")
        .expect("holds a workbench");
    let words = |b: &LiveBench| -> Vec<String> {
        b.findings()
            .iter()
            .filter(|d| d.code == "unknownGlass")
            .map(|d| {
                b.in_force()
                    .get(d.start as usize..d.end as usize)
                    .unwrap_or("?")
                    .to_owned()
            })
            .collect()
    };
    let before = words(&b);
    assert!(before.iter().any(|w| w.contains("N-SK99")), "{:?}", b.findings());
    let hs = handles(&b.show());
    let order = handle_order();
    let h = hs[order.iter().position(|e| *e == (0, Kind::Radius)).expect("a handle")];
    let base = b.in_force().to_owned();
    b.event(&pointer(event::POINTER_DOWN, h, [500.0, 500.0]));
    b.event(&pointer(event::POINTER_MOVE, h, [600.0, 500.0]));
    b.frame(0.016);
    assert_ne!(b.in_force().len(), base.len(), "the preview moves the later text");
    let now = words(&b);
    assert_eq!(
        now, before,
        "the finding points at the same words in the previewed text"
    );
}

/// One literal changed: the others of the line are as they were.
fn only(kind: Kind, before: &str, after: &str) {
    for k in [Kind::Radius, Kind::Gap, Kind::Semi] {
        if k != kind && before.contains(&format!("{}: ", k.word())) {
            assert_eq!(
                field(before, k.word()),
                field(after, k.word()),
                "{} is as it was: {after}",
                k.word()
            );
        }
    }
}

/// COMPLETE 1: a handle on a surface changes its radius, and the text follows on release.
#[test]
fn a_radius_handle_drags_along_the_axis_and_commits_the_first_surface_radius() {
    let (before, after) = drag(0, Kind::Radius, 100.0, 0.0);
    assert_eq!(field(&before, "radius"), 83.6);
    let r = field(&after, "radius");
    assert!(
        r > 100.0 && r < 110.0,
        "dragged right by a tenth of the frame (about 21 mm): {after}"
    );
    assert_eq!((r * 2.0).round() / 2.0, r, "to half a millimeter: {after}");
    only(Kind::Radius, &before, &after);
}

/// COMPLETE 1: a surface deeper in the chain, a negative radius, dragged the other way.
#[test]
fn a_radius_handle_on_a_negative_surface_writes_that_surfaces_line() {
    let (before, after) = drag(3, Kind::Radius, -100.0, 0.0);
    assert_eq!(field(&before, "radius"), -1150.0);
    assert!(field(&after, "radius") < -1150.0 - 15.0, "{after}");
    only(Kind::Radius, &before, &after);
}

/// COMPLETE 2: a handle between two surfaces sets the gap, an air gap or an element's thickness.
#[test]
fn a_gap_handle_commits_the_thickness_or_air_gap_behind_its_surface() {
    // surface 1 is a glass element (10.75 mm thick), surface 2 an air gap (1.65 mm)
    let (before, after) = drag(0, Kind::Gap, 20.0, 0.0);
    assert_eq!(field(&before, "t"), 10.75);
    let t = field(&after, "t");
    assert!(t > 13.0 && t < 16.0, "20 px is about 4.2 mm: {after}");
    only(Kind::Gap, &before, &after);
    let (before, after) = drag(1, Kind::Gap, 20.0, 0.0);
    assert_eq!(field(&before, "t"), 1.65);
    assert!(field(&after, "t") > 4.0, "{after}");
    only(Kind::Gap, &before, &after);
}

/// COMPLETE 3: a handle on the rim sets a surface's semi-diameter, up for more.
#[test]
fn a_semi_diameter_handle_drags_up_the_rim_and_commits_the_clear_aperture() {
    let (before, after) = drag(2, Kind::Semi, 0.0, -50.0);
    assert_eq!(field(&before, "semi"), 40.5);
    let s = field(&after, "semi");
    // the section's frame is declared `in mm`, so it fits the box with one scale for both axes (width-bound here); a
    // stretched frame made y 2.3 times as many pixels a millimeter and 50 px was about 5 mm
    assert!(s > 50.0 && s < 54.0, "50 px up is about 11.5 mm at one scale: {after}");
    only(Kind::Semi, &before, &after);
    let (_, down) = drag(2, Kind::Semi, 0.0, 50.0);
    assert!(field(&down, "semi") < 37.0, "{down}");
}

/// COMPLETE 3: the stop and the last surface have a semi-diameter handle.
#[test]
fn the_stop_and_the_last_surface_have_a_semi_diameter_handle() {
    let (before, after) = drag(5, Kind::Semi, 0.0, 40.0);
    assert!(before.contains("stop: true"));
    assert!(field(&after, "semi") < 20.5, "{after}");
    let (_, after) = drag(10, Kind::Semi, 0.0, -40.0);
    assert!(field(&after, "semi") > 33.0, "{after}");
}

/// The cross-section's handles: none for a flat stop's radius or the last surface's gap, so each is one the text takes.
#[test]
fn the_section_has_a_handle_per_edit_and_none_the_text_cannot_take() {
    let mut b = open();
    let shown = b.show();
    let hs = handles(&shown);
    assert_eq!(
        hs.len(),
        10 + 11 + 10,
        "a radius for ten curved surfaces, a semi for eleven, a gap behind ten"
    );
    assert!(
        !shown
            .iter()
            .any(|p| matches!(p, Patch::Attr { name, .. } if name == "wb-disabled")),
        "no handle is drawn disabled: every literal is the workbench file's"
    );
    assert!(b.findings().is_empty(), "{:?}", b.findings());
}

// ---- the focus ----------------------------------------------------------------------------------------------------

const DOUBLE_GAUSS: &str = "examples/double-gauss.bench";

fn stepped(text: &str, picks: &[(&str, &str)]) -> wb_base::Value {
    play_with(text, "doubleGauss", picks).stepped
}

/// COMPLETE 9: the image plane moves by the offset a person sets, and the back focus follows it.
#[test]
fn the_image_plane_follows_a_focus_set_by_hand() {
    let text = case(DOUBLE_GAUSS);
    let still = play_with(text, "doubleGauss", &[]);
    let moved = stepped(text, &[("focus", "[{\"value\":0.5}]")]);
    close(num(&moved, &["controls", "focus"]), 0.5, "the focus");
    close(
        num(&moved, &["solved", "readouts", "bfl"]),
        num(&still.init, &["solved", "readouts", "bfl"]) + 0.5,
        "bfl",
    );
    close(
        num(&moved, &["solved", "setup", "zImg"]),
        num(&still.init, &["solved", "setup", "zImg"]) + 0.5,
        "zImg",
    );
}

/// COMPLETE 9: the best focus of the double Gauss at infinity, f/2, is where the JS optics put it, in the d line and
/// in F, d and C.
#[test]
fn the_best_focus_of_the_double_gauss_matches_the_js_optimum() {
    // node (spotReport's shift: 4 rings, the three field points): d 0.2199876196725382, F d C 0.19184117727069205
    let text = case(DOUBLE_GAUSS);
    let d = stepped(text, &[("bestFocus", "[{\"best\":true},{\"best\":false}]")]);
    assert!(
        (num(&d, &["controls", "focus"]) - 0.2199876196725382).abs() < 1e-4,
        "{:?}",
        d.get("controls")
    );
    let fdc = stepped(
        text,
        &[
            ("waves", "[{\"value\":\"fdc\"}]"),
            ("bestFocus", "[{\"best\":true},{\"best\":false}]"),
        ],
    );
    assert!(
        (num(&fdc, &["controls", "focus"]) - 0.19184117727069205).abs() < 1e-4,
        "{:?}",
        fdc.get("controls")
    );
}

/// COMPLETE 9: from a focus set by hand the jump lands on the same place (the optimum is the lens's, not the start's;
/// node: from +0.5 the shift is -0.280012380327461), and at close focus on the close-focus optimum.
#[test]
fn the_best_focus_is_found_from_any_start_and_at_close_focus() {
    let text = case(DOUBLE_GAUSS);
    let from_far = stepped(
        text,
        &[
            ("focus", "[{\"value\":0.5}]"),
            ("bestFocus", "[{\"best\":true},{\"best\":false}]"),
        ],
    );
    assert!((num(&from_far, &["controls", "focus"]) - 0.2199876196725382).abs() < 1e-4);
    // node, the object at 1500 mm: shift -0.07758567459916181
    let near = with_params(text, None, 2.0, 1500.0);
    let at = stepped(&near, &[("bestFocus", "[{\"best\":true},{\"best\":false}]")]);
    assert!(
        (num(&at, &["controls", "focus"]) + 0.07758567459916181).abs() < 1e-4,
        "{:?}",
        at.get("controls")
    );
}

fn texts(patches: &[Patch]) -> Vec<String> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// What the page says to an ask: 5.5 px a character.
fn answer_of(request: &Request) -> Vec<u8> {
    let Request::Measure { bytes, .. } = request else {
        panic!("not a measure request");
    };
    let job = MeasureJob::decode(bytes).expect("a job");
    MeasureAnswer {
        job: job.job,
        widths: job.asks.iter().map(|a| a.text.chars().count() as f32 * 5.5).collect(),
    }
    .encode()
}

/// Answers every measure the panels ask until none is left, and gives what they drew.
fn drain(b: &mut LiveBench) -> Vec<Patch> {
    let mut drawn = Vec::new();
    for _ in 0..40 {
        let Some(request) = b.take_request() else { break };
        drawn.extend(b.measured(&answer_of(&request)).expect("a readable answer"));
    }
    drawn
}

/// Opens the workbench, gives every panel a box and draws them: the page's patches and the workbench.
fn open_with_panels() -> (LiveBench, Vec<Patch>) {
    let mut b = open();
    let mut all = b.show();
    let hosts: Vec<u32> = all
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, value } if name == "class" && value.split(' ').any(|c| c == "wb-panel") => {
                Some(*id)
            }
            _ => None,
        })
        .collect();
    assert!(hosts.len() >= 3, "readouts, focus and catalog are panels: {hosts:?}");
    for host in hosts {
        let sized = Event {
            box_w: 400.0,
            box_h: 300.0,
            ..pointer(event::RESIZE, host, [0.0, 0.0])
        };
        all.extend(b.event(&sized));
        all.extend(drain(&mut b));
    }
    (b, all)
}

/// COMPLETE 9: the Focus panel says where the image plane is, where the best focus is and what the spots are now and
/// there, in the JS optics' numbers (node, `statsAt` of each field's spots at shift 0 and at `bestShift`, in
/// micrometers).
#[test]
fn the_focus_panel_gives_each_fields_spot_now_and_at_the_best_focus() {
    let (_, drawn) = open_with_panels();
    let words = texts(&drawn).join(" ");
    assert!(
        words.contains("axis 56.6 to 100.7, 0.7 field 94.2 to 81.8, corner 211.1 to 183.7"),
        "{words}"
    );
    assert!(words.contains("best focus 0.220 mm"), "{words}");
    assert!(words.contains("image plane 0.000 mm"), "{words}");
}

/// COMPLETE 9: the page's Controls hold a slider for the offset and a Best focus button; a press of the button moves the
/// image plane to the best focus, which the Focus panel shows, and the text, which holds no focus, is not written.
#[test]
fn pressing_best_focus_in_the_pages_controls_moves_the_image_plane_and_writes_no_text() {
    let (mut b, drawn) = open_with_panels();
    let parent_of = |id: u32| {
        drawn.iter().find_map(|p| match p {
            Patch::Create { id: i, parent, .. }
            | Patch::CreateBefore { id: i, parent, .. }
            | Patch::TextNode { id: i, parent, .. }
                if *i == id =>
            {
                Some(*parent)
            }
            _ => None,
        })
    };
    let listens = |id: u32| {
        drawn
            .iter()
            .any(|p| matches!(p, Patch::Listen { id: i, event: e } if *i == id && *e == event::POINTER_DOWN))
    };
    let mut at = drawn
        .iter()
        .filter_map(|p| match p {
            Patch::TextNode { id, text, .. } if text == "Best focus" => Some(*id),
            _ => None,
        })
        // the row's label has the same words; the button follows it
        .next_back()
        .expect("the Best focus button's label");
    while !listens(at) {
        at = parent_of(at).expect("a button above the label");
    }
    let button = at;
    let base = b.in_force().to_owned();
    let mut after = b.event(&pointer(event::POINTER_DOWN, button, [5.0, 5.0]));
    after.extend(b.event(&pointer(event::POINTER_UP, button, [5.0, 5.0])));
    after.extend(b.frame(0.016));
    after.extend(drain(&mut b));
    let words = texts(&after).join(" ");
    assert!(words.contains("0.220 mm"), "the panel reads the new offset: {words}");
    assert!(
        words.contains("axis 100.7 to 100.7"),
        "the spots are the best focus's now: {words}"
    );
    assert!(b.take_commits().pop().is_none(), "the focus is no literal of the text");
    assert_eq!(b.in_force(), base);
}
