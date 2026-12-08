//! The Actions section of the run worker's session (leaf XbeuRt): a button per action, a file saved (zipped when the extension
//! is refused), edits handed to the editor core as one commit, refused when the text moved, and Cancel.

use crate::live_actions::lens_with_actions;
use wb_abi::schema::{event, job_kind, save_outcome};
use wb_abi::{Event, Request, RunJob};
use wb_core::session_run::SessionRun;

fn job(n: u32, text: &str) -> RunJob {
    RunJob {
        job: n,
        name: "lens.bench".into(),
        text: text.into(),
        step: n,
        base_step: n.saturating_sub(1),
        kind: job_kind::TEXT,
        ..RunJob::default()
    }
}

fn press(node: u32) -> Event {
    Event {
        node,
        target: node,
        kind: event::ACTIVATE,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: String::new(),
        under: Vec::new(),
    }
}

fn opened() -> SessionRun {
    let mut s = SessionRun::new();
    s.take(&job(1, &lens_with_actions()), None);
    s.pane_patches();
    s
}

fn push(s: &mut SessionRun, i: usize) {
    let node = s
        .action_node(i, false)
        .unwrap_or_else(|| panic!("no button {i}: {}", s.package_markup()));
    assert!(s.pane_event(&press(node)).is_some());
}

fn work_out(s: &mut SessionRun) {
    let mut n = 0;
    while s.has_more() {
        s.continue_work();
        s.pane_patches();
        n += 1;
        assert!(n < 30, "an action ends");
    }
}

fn downloads(s: &mut SessionRun) -> Vec<(String, u32, u32)> {
    s.take_routing()
        .into_iter()
        .filter_map(|r| match r {
            Request::Download { name, mime, tag, .. } => Some((name, mime, tag)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_button_per_action_labeled_and_an_action_with_no_run_says_so() {
    let s = opened();
    let m = s.package_markup();
    assert!(
        m.contains("Actions") && m.contains("Export CSV") && m.contains("Tidy radii"),
        "{m}"
    );
    assert!(SessionRun::new().package_markup().is_empty(), "no actions: no section");
}

#[test]
fn an_actions_file_is_saved_and_zipped_when_the_extension_is_refused() {
    let mut s = opened();
    push(&mut s, 0);
    work_out(&mut s);
    let d = downloads(&mut s);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].0, "lens.csv");
    assert!(s.saved(d[0].2, save_outcome::REFUSED, "rejected_extension"));
    let z = downloads(&mut s);
    assert_eq!(z.len(), 1);
    assert_eq!(z[0].0, "lens.csv.zip");
    assert!(s.saved(z[0].2, save_outcome::SAVED, ""));
    s.pane_patches();
    assert!(
        s.package_markup().contains("saved lens.csv.zip"),
        "{}",
        s.package_markup()
    );
    assert!(!s.saved(999, save_outcome::SAVED, ""), "a tag nobody asked");
}

#[test]
fn edits_that_leave_a_text_that_does_not_build_send_no_commit_and_the_line_says_why() {
    let actions = "
  /// Too big
  action big(st: State, p: Lens) -> Gives {
    return .edits(changes: [edit(p.surface[0].radius, 300.0)])
  }
";
    let text = crate::live_actions_gaps::with_check(&crate::live_actions_gaps::lens_with("", actions));
    let mut s = SessionRun::new();
    s.take(&job(1, &text), None);
    s.pane_patches();
    push(&mut s, 0);
    work_out(&mut s);
    s.pane_patches();
    assert!(s.take_action_commits().pop().is_none(), "nothing was sent");
    let m = s.package_markup();
    assert!(m.contains("nothing written") && m.contains("does not build"), "{m}");
}

#[test]
fn the_type_an_action_names_reaches_the_download() {
    let actions = |kind: &str| {
        format!(
            "
  /// Page
  action page(st: State, p: Lens) -> Gives {{
    return .text(name: \"lens.out\", type: \"{kind}\", text: \"x\")
  }}
"
        )
    };
    let mime_of = |kind: &str| {
        let mut s = SessionRun::new();
        s.take(&job(1, &crate::live_actions_gaps::lens_with("", &actions(kind))), None);
        s.pane_patches();
        push(&mut s, 0);
        work_out(&mut s);
        let d = downloads(&mut s);
        assert_eq!(d.len(), 1, "{d:?}");
        d[0].1
    };
    assert_eq!(mime_of("text/html"), wb_abi::schema::mime::HTML);
    assert_eq!(mime_of("text/csv; charset=utf-8"), wb_abi::schema::mime::TEXT);
    assert_eq!(mime_of("application/json"), wb_abi::schema::mime::TEXT);
    assert_eq!(mime_of("image/svg+xml"), wb_abi::schema::mime::TEXT);
    assert_eq!(mime_of("application/zip"), wb_abi::schema::mime::ZIP);
    assert_eq!(mime_of("image/png"), wb_abi::schema::mime::BINARY);
}

#[test]
fn a_sliced_actions_edits_are_one_commit_and_cancel_writes_nothing() {
    let mut s = opened();
    push(&mut s, 1);
    assert!(s.has_more());
    s.continue_work();
    s.pane_patches();
    assert!(s.package_markup().contains("50%"), "progress: {}", s.package_markup());
    assert!(s.action_node(1, true).is_some(), "Cancel while it runs");
    work_out(&mut s);
    let c = s.take_action_commits().pop().expect("one commit");
    assert!(
        c.text.iter().any(|u| *u == u16::from(b'0')),
        "the new radius is in the edit"
    );
    assert!(s.take_action_commits().pop().is_none());
    // cancelled: nothing written
    push(&mut s, 1);
    s.continue_work();
    s.pane_patches();
    let cancel = s.action_node(1, true).expect("Cancel");
    s.pane_event(&press(cancel));
    work_out(&mut s);
    assert!(s.take_action_commits().pop().is_none());
    assert!(s.package_markup().contains("cancelled"), "{}", s.package_markup());
}

#[test]
fn edits_are_refused_when_the_text_moved_while_the_action_ran_and_every_refusal_is_listed() {
    let mut s = opened();
    push(&mut s, 1);
    s.continue_work();
    // the person types: the next settled text is another step
    let moved = lens_with_actions().replacen("bench 1", "bench 1\n", 1);
    s.take(&job(2, &moved), None);
    work_out(&mut s);
    assert!(s.take_action_commits().pop().is_none(), "nothing written");
    s.pane_patches();
    assert!(s.package_markup().contains("H012"), "{}", s.package_markup());
    // two edits to one place: the line says so
    push(&mut s, 2);
    work_out(&mut s);
    s.pane_patches();
    assert!(s.take_action_commits().pop().is_none());
    assert!(s.package_markup().contains("H013"), "{}", s.package_markup());
}

#[test]
fn an_actions_edits_the_editor_refuses_are_listed_as_h012_and_the_line_does_not_claim_success() {
    let mut s = opened();
    push(&mut s, 1);
    work_out(&mut s);
    let line = s.package_markup();
    assert!(!line.contains("edited"), "{line}");
    assert!(line.contains("H012"), "the line points at the editor's verdict: {line}");
    let c = s.take_action_commits().pop().expect("the run worker sends it");
    // the editor's text moved (typing not yet settled) after the run's text was taken
    let mut editor = wb_core::Session::new();
    editor.init();
    let units: Vec<u16> = lens_with_actions().encode_utf16().collect();
    editor.load("lens.bench", &units, 0.0);
    editor.edit(0, 0, &[u16::from(b'\n')], 1.0).unwrap();
    let f = editor
        .commit(std::slice::from_ref(&c), 0, 2.0)
        .expect("a frame that lists the refusal");
    assert!(f.edit.is_none(), "nothing is written");
    assert_eq!(editor.text_units().len(), units.len() + 1);
    let listed = editor
        .diagnostics()
        .into_iter()
        .filter(|e| e.code == wb_core::TIMELINE_DROPPED)
        .count();
    assert_eq!(listed, 1, "the user sees the refusal");
}
