//! The editor core's panes: each is a function of its state to a tree, and a frame carries only what changed (criterion u4k of
//! leaf P3xT81), then the controls they hold do what the keys do.

use wb_abi::schema::event;
use wb_abi::{Frame, Patch, Request};
use wb_base::Severity;
use wb_core::Session;
use wb_core::chrome::panes::{BarState, Panes, RunState, bar_nodes, diagnostics_title, editor_bar};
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
        files: ["a.bench", "b.bench"]
            .map(|p| wb_core::chrome::panes::FileRow {
                path: p.into(),
                role: "Program".into(),
                ..Default::default()
            })
            .to_vec(),
        shown: 0,
        can_undo: false,
        can_redo: false,
        read_only: None,
        in_package: false,
        download_line: String::new(),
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
        files: (0..600_000)
            .map(|i| wb_core::chrome::panes::FileRow {
                path: format!("f{i}"),
                role: "Program".into(),
                ..Default::default()
            })
            .collect(),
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

/// A tree past the bar's range is refused before it is built (leaf Ty07Wu): the refusal counts the rows, so it costs
/// nothing however many there are. The same state built whole took about 4 s in a debug build.
#[test]
fn timed_a_refusal_of_a_tree_past_the_views_range_costs_nothing() {
    let mut p = Panes::default();
    p.show_bar(&bar());
    let huge = huge_bar(600_000);
    let started = std::time::Instant::now();
    let ps = p.show_bar(&huge);
    let took = started.elapsed();
    assert!(ps.is_empty(), "nothing is shown of a tree too big");
    assert!(p.take_refused(), "the refusal is said");
    assert!(
        took < std::time::Duration::from_millis(500),
        "the refusal took {took:?}: the tree was built before it was refused"
    );
}

/// The bar's node count is what its tree really makes, so the pane can refuse on it without building the tree: the
/// shapes here are the ones the picker takes (no files, files, a group per file, both optional lines).
#[test]
fn the_bar_node_count_is_what_the_builder_makes() {
    let mut grouped = bar();
    for (i, f) in grouped.files.iter_mut().enumerate() {
        f.group = Some(format!("pkg{}", i % 2));
    }
    let mut noted = BarState {
        read_only: Some("a package file".into()),
        download_line: "saved".into(),
        ..bar()
    };
    for f in noted.files.iter_mut() {
        f.read_only = Some("a package file".into());
    }
    for s in [bar(), BarState { files: vec![], ..bar() }, grouped, noted] {
        assert_eq!(
            bar_nodes(&s),
            wb_ui::diff::count(&editor_bar(&s)),
            "{} files",
            s.files.len()
        );
    }
}

fn huge_bar(rows: usize) -> BarState {
    BarState {
        files: (0..rows)
            .map(|i| wb_core::chrome::panes::FileRow {
                path: format!("f{i}"),
                role: "Program".into(),
                ..Default::default()
            })
            .collect(),
        ..bar()
    }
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
fn a_note_row_is_marked_as_a_note_and_an_error_row_as_an_error() {
    let mut p = Panes::default();
    let note = Entry::new("run", "WB007", Severity::Note, "crowded", "");
    let err = Entry::new("run", "E001", Severity::Error, "bad", "");
    let ps = p.show_diagnostics(&[note, err]);
    let classes: Vec<&str> = ps
        .iter()
        .filter_map(|x| match x {
            Patch::Attr { name, value, .. } if name == "class" && value.starts_with("wb-diag") => Some(value.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(classes, ["wb-diag note", "wb-diag error"], "{ps:?}");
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
        programs: Vec::new(),
        program: None,
    };
    p.show_run(&state("one"));
    let ps = p.show_run(&state("two"));
    assert_eq!(creates(&ps), 0, "{ps:?}");
}

#[test]
fn the_run_pane_offers_a_program_picker_only_when_the_file_holds_more_than_one() {
    let state = |programs: &[&str], open: &str| RunState {
        functions: vec!["one".into()],
        chosen: Some("one".into()),
        outcome: None,
        programs: programs.iter().map(|p| (*p).to_owned()).collect(),
        program: Some(open.into()),
    };
    let one = wb_core::chrome::panes::run_pane(&state(&["epiano"], "epiano")).markup();
    assert!(!one.contains("Program to open"), "{one}");
    let two = wb_core::chrome::panes::run_pane(&state(&["epiano", "bell"], "bell")).markup();
    assert!(two.contains("Program to open"), "{two}");
    assert!(two.contains(">epiano<") && two.contains(">bell<"), "{two}");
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

#[test]
fn the_picker_groups_package_files_with_their_role_and_why_a_file_is_read_only() {
    use wb_core::chrome::panes::FileRow;
    let row = |path: &str, group: Option<&str>, role: &str, ro: Option<&str>| FileRow {
        path: path.into(),
        group: group.map(Into::into),
        role: role.into(),
        read_only: ro.map(Into::into),
    };
    let mut s = bar();
    s.files = vec![
        row("lens.bench", None, "Program", None),
        row("optics.bench", Some("optics"), "Module", None),
        row("wb-package.json", Some("optics"), "Manifest", Some("Manifest")),
        row("optics.bench", Some("optics (2)"), "Module", None),
    ];
    let m = editor_bar(&s).markup();
    assert!(m.contains("optgroup"), "{m}");
    assert!(m.contains("label=\"optics\""), "{m}");
    assert!(m.contains("label=\"optics (2)\""), "{m}");
    assert!(m.contains("wb-package.json (Manifest, read only: Manifest)"), "{m}");
    assert!(m.contains("lens.bench (Program)"), "{m}");
    // the Program is not in a group
    assert!(m.find("lens.bench").unwrap() < m.find("optgroup").unwrap(), "{m}");
}

#[test]
fn views_past_the_row_cap_are_tabs_of_the_first_tile_not_new_tiles() {
    use wb_core::page::{MAX_VIEW_TILES, default_layout};
    const BASE: u32 = 1 << 30;
    let strip = |n: u32| -> Vec<Vec<u32>> {
        let ids: Vec<u32> = (0..n).map(|i| BASE + i).collect();
        let layout = default_layout(&ids);
        for v in &ids {
            assert!(layout.open_views().contains(v), "view {v} is placed with {n} views");
        }
        layout
            .tiles()
            .iter()
            .filter(|t| t.views.iter().any(|v| *v >= BASE))
            .map(|t| t.views.clone())
            .collect()
    };
    let cap = MAX_VIEW_TILES as u32;
    // up to the cap, one tile each, as before
    let at_cap = strip(cap);
    assert_eq!(at_cap.len(), MAX_VIEW_TILES);
    assert!(at_cap.iter().all(|t| t.len() == 1));
    // one more is a tab of the first tile, which keeps its own view first
    let over = strip(cap + 1);
    assert_eq!(over.len(), MAX_VIEW_TILES);
    assert_eq!(over[0], vec![BASE, BASE + cap]);
    assert!(over[1..].iter().all(|t| t.len() == 1));
}

/// Ben's ruling (2026-12-09, leaf ZCn9yq): a reveal maps the finding's line through the unapplied
/// edit of a draft that differs from the text in force. The Rust page holds no such draft: every
/// edit lands in the text as it is made (`Session::edit`, and `apply_drafts` was retired in
/// session 78), so a reveal after an edit marks the line in the shown text as it stands. This
/// test pins that: the defect cannot arise.
#[test]
fn a_reveal_after_an_edit_marks_the_line_in_the_shown_text() {
    let (mut s, now) = typed();
    // the finding starts on line 2 of the unedited text
    let before = s.diagnostics();
    assert_eq!(before[0].line, Some(2), "the fixture's finding is on line 2");
    // the edit lands as it is made: the text in force is the shown text, with no draft apart
    s.edit(7, 7, &units("\n"), now).unwrap();
    let text = String::from_utf16_lossy(&s.text_units());
    assert!(
        text.starts_with("bench 1\n\n"),
        "the edit is in the text in force: {text:?}"
    );
    // the finding the reveal will mark describes the edited text: line 3 now
    let list = s.diagnostics();
    assert!(!list.is_empty());
    let want = list[0].offset.expect("an offset");
    let line = text[..want as usize].matches('\n').count() + 1;
    assert_eq!(
        list[0].line,
        Some(line as u32),
        "the row names a line of the shown text"
    );
    assert_eq!(line, 3, "the finding moved down with the shown text");
    // the click marks that line's offset in the shown text
    let row = s.pane_node("d0").expect("a row");
    let f = s.event(row, event::CLICK, 0, now + 1.0);
    let step = f.edit.expect("a caret step");
    assert_eq!((step.start, step.del, step.text.len(), step.caret), (want, 0, 0, want));
}
