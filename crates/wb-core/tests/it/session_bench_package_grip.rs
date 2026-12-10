//! A Grip, and a bound input, whose target's literal lives in a package file (leaf N1gler,
//! project/2026-12-07-package-file-writes-design.md): over the camera workbench with its lens held by the package, a handle
//! on the cross-section that drags the first surface's radius is drawn enabled, previews the run on a new version of the
//! package files, and its release commits one edit naming that file, which the editor core takes as one undo step; a
//! release off the page takes the package file back. A number input bound to the second surface's thickness writes it the
//! same way. The camera workbench is no founding example.

use super::session_bench_package_write::{LENS_PATH, applied, camera, editor_on, files, job, lensbench};
use wb_abi::schema::event;
use wb_abi::{Event, Patch, Seen};
use wb_core::live_bench::LiveBench;
use wb_core::session_run::{SessionRun, Taken};

/// The lens package of the camera fixture with a handle on its cross-section that drags `surface[0].radius` along the
/// axis, and a view that binds a number input to `surface[1].t`.
pub(super) fn lens() -> String {
    let lens = lensbench();
    let uses = "use view { Node, View, Extent, el, text }";
    let label = "    kids.push(el(.text, .(at: vec2(-11.0, -22.0)";
    let slide = "  /// Slide\n  /// Moves";
    assert!(
        lens.contains(uses) && lens.contains(label) && lens.contains(slide),
        "the lens package moved"
    );
    let handle = "    kids.push(el(.circle, .(at: vec2(st.slide, 0.0), r: 2.0, on: grip(.length(to: p.surface[0].radius, axis: vec2(1.0, 0.0), step: 1.0))), []))\n";
    let fields = "  /// Fields\n  /// The second surface's thickness.\n  fn fields(st: State, p: LensBench, v: View) -> Node {\n    \
                  return el(.div, .(), [el(.input, .(kind: .number, min: 0.0, max: 50.0, on: bind(p.surface[1].t)), [])])\n  }\n\n";
    lens.replace(uses, "use view { Node, View, Extent, el, text, grip, bind }")
        .replacen(label, &format!("{handle}{label}"), 1)
        .replacen(slide, &format!("{fields}{slide}"), 1)
}

/// The camera workbench showing the lens package's `fields` view beside its Controls.
pub(super) fn workbench() -> String {
    let text = camera();
    let controls = "(1, .controls),";
    assert!(text.contains(controls), "the camera's page moved");
    text.replace(controls, "(1, .controls),\n      (1, lens.view.fields),")
}

pub(super) fn open() -> LiveBench {
    LiveBench::open("camera.bench", &workbench(), &files(&lens()))
        .expect("composes")
        .expect("holds a workbench")
}

pub(super) fn pointer(kind: u32, node: u32, at: [f32; 2]) -> Event {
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

fn change(node: u32, value: &str) -> Event {
    Event {
        kind: event::CHANGE_VALUE,
        value: value.into(),
        pointer: 0,
        ..pointer(event::CHANGE_VALUE, node, [0.0, 0.0])
    }
}

/// The handle: the one circle that listens for a press.
pub(super) fn handle(patches: &[Patch]) -> u32 {
    let circles: Vec<u32> = patches
        .iter()
        .filter_map(|p| match p {
            Patch::Create { id, tag, .. } | Patch::CreateBefore { id, tag, .. } if tag == "circle" => Some(*id),
            _ => None,
        })
        .collect();
    let listening: Vec<u32> = patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_DOWN && circles.contains(id) => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(listening.len(), 1, "one handle: {patches:?}");
    listening[0]
}

/// The input that shows `value`.
fn input_showing(patches: &[Patch], value: &str) -> u32 {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::Prop { id, name, value: v } if name == "value" && v == value => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no input shows {value}: {patches:?}"))
}

fn disabled(patches: &[Patch]) -> Vec<String> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { name, value, .. } if name == "wb-disabled" => Some(value.clone()),
            _ => None,
        })
        .collect()
}

/// The first surface's line of the lens package's file.
fn first_surface(lens: &str) -> &str {
    lens.lines()
        .find(|l| l.starts_with("  .surface(") && l.contains("t: 6"))
        .expect("the first surface")
}

/// Presses the handle, moves it 100 px along the axis and lets a frame pass.
fn drag(b: &mut LiveBench, h: u32) {
    b.event(&pointer(event::POINTER_DOWN, h, [500.0, 500.0]));
    b.event(&pointer(event::POINTER_MOVE, h, [600.0, 500.0]));
    b.frame(0.016);
}

#[test]
fn a_handle_on_a_package_literal_is_drawn_enabled_and_its_drag_previews_the_package_file() {
    let mut b = open();
    let shown = b.show();
    assert!(disabled(&shown).is_empty(), "{:?}", disabled(&shown));
    let h = handle(&shown);
    let text = b.in_force().to_owned();
    drag(&mut b, h);
    assert!(b.wants_frames(), "the drag holds");
    assert_eq!(b.in_force(), text, "the workbench file is not what moved");
    let now = b.package_file(LENS_PATH).expect("the package file in force").to_owned();
    assert_ne!(
        first_surface(&now),
        first_surface(&lens()),
        "the preview wrote the radius"
    );
    assert!(b.take_commits().is_empty(), "a preview commits nothing");
}

#[test]
fn the_release_commits_one_edit_naming_the_package_file() {
    let mut b = open();
    let h = handle(&b.show());
    let text = b.in_force().to_owned();
    drag(&mut b, h);
    b.event(&pointer(event::POINTER_UP, h, [600.0, 500.0]));
    let c = b.take_commits();
    assert_eq!(c.len(), 1, "one file, one edit: {c:?}");
    assert_eq!(c[0].file.as_deref(), Some(LENS_PATH));
    assert_eq!(c[0].base_hash, wb_abi::text_hash(lens().encode_utf16()));
    let written = applied(&lens(), &c[0]);
    assert_eq!(
        b.package_file(LENS_PATH).as_deref(),
        Some(written.as_str()),
        "what the editor will hold is what the run holds"
    );
    let was = lens();
    let changed: Vec<(&str, &str)> = was.lines().zip(written.lines()).filter(|(a, b)| a != b).collect();
    assert_eq!(changed.len(), 1, "the first surface's line alone: {changed:?}");
    assert!(changed[0].0.contains("radius: 60,"), "{changed:?}");
    assert_eq!(b.in_force(), text);
    assert!(!b.wants_frames());
    assert!(b.take_commits().is_empty(), "taken once");
}

#[test]
fn a_release_off_the_page_takes_the_package_file_back() {
    let seen = Seen {
        viewport: [0.0, 0.0, 2000.0, 2000.0],
    };
    let mut b = open();
    let h = handle(&b.show());
    drag(&mut b, h);
    assert_ne!(
        b.package_file(LENS_PATH).as_deref(),
        Some(lens().as_str()),
        "the preview is in force"
    );
    b.event_seen(&pointer(event::POINTER_UP, h, [-50.0, 500.0]), &seen);
    assert!(b.take_commits().is_empty(), "off the page is a cancel");
    assert_eq!(b.package_file(LENS_PATH).as_deref(), Some(lens().as_str()));
    // the handle takes a second drag, from the files it began on
    drag(&mut b, h);
    b.event(&pointer(event::POINTER_UP, h, [600.0, 500.0]));
    let c = b.take_commits();
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].base_hash, wb_abi::text_hash(lens().encode_utf16()));
}

#[test]
fn a_number_input_bound_to_a_package_literal_writes_the_package_file() {
    let mut b = open();
    let shown = b.show();
    let input = input_showing(&shown, "4");
    b.event(&change(input, "5"));
    let c = b.take_commits();
    assert_eq!(c.len(), 1, "{c:?}");
    assert_eq!(c[0].file.as_deref(), Some(LENS_PATH));
    let written = applied(&lens(), &c[0]);
    assert!(written.contains(".surface(radius: -60, t: 5"), "{written}");
    assert_eq!(b.package_file(LENS_PATH).as_deref(), Some(written.as_str()));
}

/// End to end through the editor core: the Grip's commit is one undo step of the package file, and the jobs the editor
/// sends after it and after its undo are taken in place.
#[test]
fn the_editor_core_takes_the_grips_commit_as_one_step_and_its_undo_puts_the_file_back() {
    let (text, lens) = (workbench(), lens());
    let mut s = SessionRun::new();
    let a = s.take(&job(1, &text, &lens), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    let shown: Vec<Patch> = (0..6).flat_map(|pane| s.show(pane)).collect();
    let h = handle(&shown);
    s.bench_event(&pointer(event::POINTER_DOWN, h, [500.0, 500.0]));
    s.bench_event(&pointer(event::POINTER_MOVE, h, [600.0, 500.0]));
    s.frame(16.0);
    s.bench_event(&pointer(event::POINTER_UP, h, [600.0, 500.0]));
    let commits = s.take_action_commits();
    assert_eq!(commits.len(), 1, "{commits:?}");
    let mut editor = editor_on(&text, &lens);
    editor.commit(&commits, 0, 1.0).expect("a frame");
    let sent = editor.texts().run_files();
    let lens_now = sent
        .iter()
        .find(|f| f.path == LENS_PATH)
        .expect("sent")
        .text()
        .expect("text")
        .to_owned();
    assert_ne!(first_surface(&lens_now), first_surface(&lens));
    let a = s.take(&job(2, &text, &lens_now), None);
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
    editor.undo(2.0).expect("one undo");
    let sent = editor.texts().run_files();
    assert_eq!(
        sent.iter().find(|f| f.path == LENS_PATH).expect("sent").text(),
        Some(lens.as_str())
    );
    let back = s.take(&job(3, &text, &lens), None);
    assert_eq!(back.taken, Taken::InPlace, "{:?}", back.report.diags);
    assert_eq!(
        s.bench().expect("bench").package_file(LENS_PATH).as_deref(),
        Some(lens.as_str())
    );
}

/// What the status line says the shown state comes after (clock none: a count of what a person did, apart from T).
fn after(b: &LiveBench) -> String {
    format!("{:?}", b.status())
}

#[test]
fn a_grips_drag_of_many_previews_is_one_input_and_a_cancelled_drag_none() {
    let seen = Seen {
        viewport: [0.0, 0.0, 2000.0, 2000.0],
    };
    let mut b = open();
    let h = handle(&b.show());
    assert!(after(&b).contains("count: 0"), "{}", after(&b));
    b.event(&pointer(event::POINTER_DOWN, h, [500.0, 500.0]));
    for x in [520.0, 540.0, 560.0, 600.0] {
        b.event(&pointer(event::POINTER_MOVE, h, [x, 500.0]));
        b.frame(0.016);
    }
    assert!(after(&b).contains("count: 0"), "a preview is no input: {}", after(&b));
    b.event(&pointer(event::POINTER_UP, h, [600.0, 500.0]));
    assert!(
        after(&b).contains("count: 1"),
        "the release is the one input: {}",
        after(&b)
    );
    // a drag taken back (a release off the page) is none
    b.event(&pointer(event::POINTER_DOWN, h, [500.0, 500.0]));
    for x in [520.0, 560.0] {
        b.event(&pointer(event::POINTER_MOVE, h, [x, 500.0]));
        b.frame(0.016);
    }
    b.event_seen(&pointer(event::POINTER_UP, h, [-50.0, 500.0]), &seen);
    assert!(
        after(&b).contains("count: 1"),
        "a cancelled drag is none: {}",
        after(&b)
    );
}
