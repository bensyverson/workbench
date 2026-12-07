//! The editor core's panes: each is a function of its state to a tree, and a frame carries only what changed (criterion u4k of
//! leaf P3xT81), then the controls they hold do what the keys do.

use wb_abi::schema::event;
use wb_abi::{Frame, Patch, Request};
use wb_base::Severity;
use wb_core::Session;
use wb_core::chrome::panes::{BarState, Panes, RunState, diagnostics_title};
use wb_core::diagnostics::Entry;
use wb_core::result::Outcome;

fn creates(ps: &[Patch]) -> usize {
    ps.iter()
        .filter(|p| {
            matches!(
                p,
                Patch::Create { .. } | Patch::CreateBefore { .. } | Patch::TextNode { .. }
            )
        })
        .count()
}

fn bar() -> BarState {
    BarState {
        files: vec!["a.bench".into(), "b.bench".into()],
        shown: 0,
        can_undo: false,
        can_redo: false,
        read_only: None,
    }
}

fn entry(code: &str, message: &str) -> Entry {
    Entry::new("checker", code, Severity::Error, message, "").at("a.bench", Some(3))
}

#[test]
fn the_bar_patches_only_the_button_whose_state_changed() {
    let mut p = Panes::default();
    assert!(creates(&p.show_bar(&bar())) > 0, "the first frame makes the bar");
    assert!(p.show_bar(&bar()).is_empty(), "the same state patches nothing");
    let ps = p.show_bar(&BarState {
        can_undo: true,
        ..bar()
    });
    assert_eq!(creates(&ps), 0, "{ps:?}");
    assert_eq!(ps.len(), 1, "one attribute: {ps:?}");
    let ps = p.show_bar(&BarState {
        can_undo: true,
        shown: 1,
        ..bar()
    });
    assert_eq!(creates(&ps), 0, "showing another file remakes nothing: {ps:?}");
}

#[test]
fn a_pane_tree_past_the_views_range_is_refused_and_tried_again() {
    let mut p = Panes::default();
    p.show_bar(&bar());
    // two nodes a file (the option and its text): more than the pane's range of ids holds
    let huge = BarState {
        files: (0..600_000).map(|i| format!("f{i}")).collect(),
        ..bar()
    };
    assert!(p.show_bar(&huge).is_empty(), "nothing is shown of a tree too big");
    assert!(p.take_refused(), "the refusal is said");
    assert!(!p.take_refused(), "and read once");
    // the page still holds the bar it had, so the same state shown again is tried afresh, and a small one lands
    assert!(p.show_bar(&huge).is_empty());
    assert!(p.take_refused(), "tried again, refused again");
    let ps = p.show_bar(&BarState {
        can_undo: true,
        ..bar()
    });
    assert!(!ps.is_empty(), "a state that fits is shown after a refusal");
    assert!(!p.take_refused());
}

#[test]
fn the_list_patches_the_row_that_changed_and_a_new_row_alone() {
    let mut p = Panes::default();
    let three = vec![entry("E001", "one"), entry("E002", "two"), entry("E003", "three")];
    assert!(creates(&p.show_diagnostics(&three)) > 0);
    assert!(p.show_diagnostics(&three).is_empty());
    let mut edited = three.clone();
    edited[1] = entry("E002", "two, reworded");
    let ps = p.show_diagnostics(&edited);
    assert!(
        matches!(ps.as_slice(), [Patch::Text { text, .. }] if text == "two, reworded"),
        "one text: {ps:?}"
    );
    let mut more = edited.clone();
    more.push(entry("E004", "four"));
    let ps = p.show_diagnostics(&more);
    // the row, its three spans and their three texts; the rows before it are not touched
    assert_eq!(creates(&ps), 7, "{ps:?}");
}

#[test]
fn an_empty_list_says_so_and_the_tab_carries_the_count() {
    let mut p = Panes::default();
    let ps = p.show_diagnostics(&[]);
    assert!(
        ps.iter()
            .any(|x| matches!(x, Patch::TextNode { text, .. } if text == "No findings."))
    );
    assert_eq!(diagnostics_title(0), "Diagnostics");
    assert_eq!(diagnostics_title(3), "Diagnostics (3)");
}

#[test]
fn the_status_halves_patch_one_text() {
    let mut p = Panes::default();
    p.show_status("checking...");
    assert!(p.show_status("checking...").is_empty());
    let ps = p.show_status("ok");
    assert_eq!(ps.len(), 1, "{ps:?}");
}

#[test]
fn choosing_a_function_leaves_the_result_alone() {
    let mut p = Panes::default();
    let state = |chosen: &str| RunState {
        functions: vec!["one".into(), "two".into()],
        chosen: Some(chosen.into()),
        outcome: Some(Outcome::Stopped("trap".into())),
    };
    p.show_run(&state("one"));
    let ps = p.show_run(&state("two"));
    assert_eq!(creates(&ps), 0, "{ps:?}");
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn typed() -> (Session, f64) {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units("bench 1\nlet x = @\n"), 0.0);
    (s, 1.0)
}

#[test]
fn the_undo_and_redo_buttons_do_what_the_keys_do() {
    let (mut s, now) = typed();
    s.edit(0, 0, &units("z"), now).unwrap();
    let undo = s.pane_node("undo").expect("a button");
    let f: Frame = s.event(undo, event::CLICK, 0, now + 1.0);
    let step = f.edit.expect("the step the editor applies");
    assert_eq!((step.start, step.del, step.text.len()), (0, 1, 0));
    assert_eq!(f.undo_depth, 0);
    let redo = s.pane_node("redo").unwrap();
    let f = s.event(redo, event::CLICK, 0, now + 2.0);
    assert_eq!(f.edit.expect("the step").text, units("z"));
    assert_eq!(f.redo_depth, 0);
}

#[test]
fn the_file_picker_lists_the_texts_and_a_choice_shows_it() {
    let (mut s, now) = typed();
    assert_eq!(s.texts().shown(), 0);
    let pick = s.pane_node("file").expect("a picker");
    s.event(pick, event::CHANGE, 0, now);
    assert_eq!(s.texts().shown(), 0, "choosing the shown file changes nothing");
}

#[test]
fn a_click_on_a_finding_puts_the_caret_there_and_the_tab_counts() {
    let (mut s, now) = typed();
    let list = s.diagnostics();
    assert!(!list.is_empty());
    let want = list[0].offset.expect("an offset");
    assert_eq!(list[0].column, Some(9));
    let row = s.pane_node("d0").expect("a row");
    let f = s.event(row, event::CLICK, 0, now);
    let step = f.edit.expect("a caret step");
    assert_eq!((step.del, step.text.len(), step.caret, step.start), (0, 0, want, want));
    let title = &s
        .dock()
        .panes()
        .iter()
        .find(|p| p.title.starts_with("Diagnostics"))
        .unwrap()
        .title;
    assert_eq!(title, &format!("Diagnostics ({})", list.len()));
}

#[test]
fn download_asks_for_the_wasm() {
    let (mut s, now) = typed();
    let b = s.pane_node("download").unwrap();
    let f = s.event(b, event::CLICK, 0, now);
    assert!(f.requests.contains(&Request::NeedWasm));
}

#[test]
fn a_late_finding_from_the_run_worker_reaches_the_list_and_the_pane() {
    let (mut s, now) = typed();
    let before = s.diagnostics().len();
    let slots = wb_abi::RunSlots {
        run: vec![wb_abi::RunDiag {
            start: 0,
            end: 7,
            severity: wb_abi::schema::severity::ERROR,
            code: "WB002".into(),
            message: "A surface is not drawn".into(),
            tip: String::new(),
        }],
        ..wb_abi::RunSlots::default()
    };
    let f = s.apply_run_slots(&slots, now);
    let list = s.diagnostics();
    assert_eq!(list.len(), before + 1);
    let late = list.last().unwrap();
    assert_eq!((late.code.as_str(), late.line), ("WB002", Some(1)));
    assert!(
        f.patches
            .iter()
            .any(|p| matches!(p, Patch::TextNode { text, .. } if text == "WB002")),
        "the pane shows it"
    );
}
