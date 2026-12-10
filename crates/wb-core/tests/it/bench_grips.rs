//! Panels and Grips in a workbench file's page (leaf IZUU6t, stage 3): a part's view that carries `grip(...)` gestures
//! previews through the composed run and commits one edit of the workbench file; a part's panel (`-> Box`) is measured
//! by the page and drawn as in the single Program's page. The workbench is `tests/fixtures/plots-page/`: stakes on a
//! plane (a survey's), their handles, and a table that reads them back.

use wb_abi::schema::{event, job_kind};
use wb_abi::{Event, MeasureAnswer, MeasureJob, Patch, Request, RunFile, RunJob};
use wb_core::live::Commit;
use wb_core::live_bench::LiveBench;
use wb_core::session_run::SessionRun;

const PAGE: &str = include_str!("../fixtures/plots-page/plots-page.bench");
const PACKAGE_PART: &str = include_str!("../fixtures/plots-page/package-part.bench");
const PLOTS: &str = include_str!("../fixtures/plots-page/packages/plots/plots.bench");

fn files() -> Vec<RunFile> {
    vec![RunFile {
        pkg: 0,
        path: "plots/plots.bench".into(),
        bytes: PLOTS.into(),
    }]
}

fn open() -> LiveBench {
    LiveBench::open("plots-page.bench", PAGE, &files())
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

/// The ids of the nodes that listen for a press, in creation order: the plane's handles.
fn handles(patches: &[Patch]) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_DOWN => Some(*id),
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

fn changed_lines(a: &str, b: &str) -> Vec<(usize, String)> {
    a.lines()
        .zip(b.lines())
        .enumerate()
        .filter(|(_, (x, y))| x != y)
        .map(|(i, (_, y))| (i, y.to_owned()))
        .collect()
}

fn texts(patches: &[Patch]) -> Vec<&str> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The box a panel is drawn in: the node made with the class `wb-panel`, which the page sizes.
fn panel_host(patches: &[Patch]) -> u32 {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::Attr { id, name, value } if name == "class" && value.split(' ').any(|c| c == "wb-panel") => {
                Some(*id)
            }
            _ => None,
        })
        .expect("a panel box")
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

/// A drag of the first handle by 100 px right (one tenth of the plane, 10 m), up to its release, one frame in.
fn drag_first(b: &mut LiveBench, handle: u32) {
    b.event(&pointer(event::POINTER_DOWN, handle, [200.0, 500.0]));
    b.event(&pointer(event::POINTER_MOVE, handle, [300.0, 500.0]));
    b.frame(0.016);
}

#[test]
fn a_drag_of_a_view_handle_previews_through_the_composed_run_and_commits_one_edit_of_the_file() {
    let mut b = open();
    let shown = b.show();
    let hs = handles(&shown);
    assert_eq!(hs.len(), 4, "a handle a mark and the datum: {hs:?}");
    let base = b.in_force().to_owned();
    b.event(&pointer(event::POINTER_DOWN, hs[0], [200.0, 500.0]));
    assert!(b.wants_frames(), "a drag in flight asks for frames");
    b.event(&pointer(event::POINTER_MOVE, hs[0], [300.0, 500.0]));
    assert_eq!(b.in_force(), base, "nothing is in force before the frame");
    let tick = b.frame(0.016);
    assert!(!tick.is_empty(), "the preview redraws the view");
    assert_ne!(b.in_force(), base, "the preview is in force");
    assert!(b.take_commits().pop().is_none(), "a preview commits nothing");
    b.event(&pointer(event::POINTER_UP, hs[0], [300.0, 500.0]));
    let commit = b.take_commits().pop().expect("a release commits");
    let after = apply(&base, &commit);
    let lines = changed_lines(&base, &after);
    assert_eq!(lines.len(), 1, "one literal's line: {lines:?}");
    assert!(lines[0].1.contains(".spot(x: 30"), "ten meters east: {lines:?}");
    assert!(lines[0].1.contains("y: 30"), "{lines:?}");
    assert_eq!(after, b.in_force(), "what the editor will hold is what the run holds");
    assert_eq!(commit.base_hash, wb_abi::text_hash(base.encode_utf16()));
    assert!(b.take_commits().pop().is_none(), "the commit is given once");
    assert!(!b.wants_frames());
}

/// A Grip whose target is a field the step left out (`y` takes its default) is live: the release writes `x` in place and
/// inserts `y: <literal>` after the last argument (`[path.literal]`), one edit.
#[test]
fn a_grip_on_a_field_the_step_left_out_inserts_its_argument_on_release() {
    let plots = PLOTS.replace("  y: f64 in 0...100,\n", "  y: f64 in 0...100 = 50.0,\n");
    let page = PAGE.replace(".spot(x: 20, y: 30)", ".spot(x: 20)");
    let files = vec![RunFile {
        pkg: 0,
        path: "plots/plots.bench".into(),
        bytes: plots.into(),
    }];
    let mut b = LiveBench::open("plots-page.bench", &page, &files)
        .expect("composes")
        .expect("holds a workbench");
    let shown = b.show();
    let disabled = shown
        .iter()
        .filter(|p| matches!(p, Patch::Attr { name, .. } if name == "wb-disabled"))
        .count();
    assert_eq!(
        disabled, 1,
        "only the datum's handle (a once field with no step) is refused"
    );
    let hs = handles(&shown);
    let base = b.in_force().to_owned();
    b.event(&pointer(event::POINTER_DOWN, hs[0], [200.0, 500.0]));
    b.event(&pointer(event::POINTER_MOVE, hs[0], [300.0, 400.0]));
    b.frame(0.016);
    b.event(&pointer(event::POINTER_UP, hs[0], [300.0, 400.0]));
    let commit = b.take_commits().pop().expect("a release commits");
    let after = apply(&base, &commit);
    let lines = changed_lines(&base, &after);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].1.contains(".spot(x: 30"), "{lines:?}");
    assert_eq!(lines[0].1.matches("y: ").count(), 1, "{lines:?}");
    assert_eq!(after, b.in_force(), "what the editor will hold is what the run holds");
}

#[test]
fn a_release_in_place_commits_nothing_and_a_cancel_puts_the_text_back_through_the_log() {
    let mut b = open();
    let hs = handles(&b.show());
    let base = b.in_force().to_owned();
    b.event(&pointer(event::POINTER_DOWN, hs[0], [200.0, 500.0]));
    b.event(&pointer(event::POINTER_UP, hs[0], [200.0, 500.0]));
    assert!(b.take_commits().pop().is_none());
    drag_first(&mut b, hs[0]);
    assert_ne!(b.in_force(), base);
    let c = b.event(&pointer(event::POINTER_CANCEL, hs[0], [300.0, 500.0]));
    assert!(
        !c.is_empty(),
        "the cancelled drag's view is drawn on the text it began on"
    );
    assert!(b.take_commits().pop().is_none());
    assert_eq!(b.in_force(), base, "the text it began on is back");
    assert!(!b.wants_frames());
}

#[test]
fn a_handle_whose_literal_lives_in_a_package_file_is_drawn_disabled_and_takes_no_drag() {
    let mut b = open();
    let shown = b.show();
    let hs = handles(&shown);
    // the first three handles are the marks, whose literals are the workbench file's; the datum's is the package's
    let disabled: Vec<&Patch> = shown
        .iter()
        .filter(|p| matches!(p, Patch::Attr { name, .. } if name == "wb-disabled"))
        .collect();
    assert_eq!(disabled.len(), 1, "{disabled:?}");
    // a default is no literal one call reaches (H011)
    assert!(
        matches!(disabled[0], Patch::Attr { value, .. } if value == "H011"),
        "{disabled:?}"
    );
    let base = b.in_force().to_owned();
    b.event(&pointer(event::POINTER_DOWN, hs[3], [200.0, 500.0]));
    assert!(!b.wants_frames(), "a press on a refused handle holds nothing");
    b.event(&pointer(event::POINTER_MOVE, hs[3], [300.0, 500.0]));
    b.frame(0.016);
    b.event(&pointer(event::POINTER_UP, hs[3], [300.0, 500.0]));
    assert!(b.take_commits().pop().is_none());
    assert_eq!(
        b.in_force(),
        base,
        "the package file was not written, and the file is as it was"
    );
}

/// A part the package holds has its literals in the package file: the mark's handle writes that file (leaf N1gler; it was
/// refused H012 before), and the release commits that file's edit, not the workbench file's.
#[test]
fn a_part_the_package_holds_has_its_literals_in_the_package_file_and_its_handles_write_it() {
    let mut b = LiveBench::open("package-part.bench", PACKAGE_PART, &files())
        .expect("composes")
        .expect("holds a workbench");
    let shown = b.show();
    let hs = handles(&shown);
    assert_eq!(hs.len(), 2, "the mark and the datum: {hs:?}");
    let disabled: Vec<String> = shown
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { name, value, .. } if name == "wb-disabled" => Some(value.clone()),
            _ => None,
        })
        .collect();
    // the datum's default is no call's literal (H011); the mark's literal is the package's, which a drag writes
    assert_eq!(disabled, ["H011"]);
    let base = b.in_force().to_owned();
    drag_first(&mut b, hs[0]);
    assert!(b.wants_frames(), "the mark is held");
    b.event(&pointer(event::POINTER_UP, hs[0], [300.0, 500.0]));
    let c = b.take_commits();
    assert_eq!(c.len(), 1, "{c:?}");
    assert_eq!(c[0].file.as_deref(), Some("plots/plots.bench"));
    let written = apply(PLOTS, &c[0]);
    assert_eq!(b.package_file("plots/plots.bench").as_deref(), Some(written.as_str()));
    let changed = changed_lines(PLOTS, &written);
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(changed[0].1.starts_with("  .spot(x: 60"), "10 m right: {changed:?}");
    assert_eq!(b.in_force(), base, "the workbench file is as it was");
}

#[test]
fn a_release_off_the_page_cancels_and_one_in_it_commits() {
    let seen = wb_abi::Seen {
        viewport: [0.0, 0.0, 2000.0, 2000.0],
    };
    let mut b = open();
    let hs = handles(&b.show());
    let base = b.in_force().to_owned();
    drag_first(&mut b, hs[0]);
    b.event_seen(&pointer(event::POINTER_UP, hs[0], [-50.0, 500.0]), &seen);
    assert!(b.take_commits().pop().is_none(), "off the page is a cancel");
    assert_eq!(b.in_force(), base);
    drag_first(&mut b, hs[0]);
    b.event_seen(&pointer(event::POINTER_UP, hs[0], [300.0, 500.0]), &seen);
    assert!(b.take_commits().pop().is_some());
}

#[test]
fn a_text_that_moved_under_a_drag_drops_the_drag_and_the_release_commits_nothing() {
    let mut b = open();
    let hs = handles(&b.show());
    let base = b.in_force().to_owned();
    drag_first(&mut b, hs[0]);
    assert_ne!(b.in_force(), base, "the preview is in force");
    // the person typed a new literal elsewhere; the run takes it in place
    let typed = PAGE.replace("y: 45", "y: 46");
    assert_ne!(typed, PAGE);
    b.retext(&typed).expect("taken in place");
    assert_eq!(b.in_force(), typed, "the typed text is in force, not the preview");
    assert!(!b.wants_frames(), "the drag is gone");
    b.event(&pointer(event::POINTER_UP, hs[0], [300.0, 500.0]));
    assert!(b.take_commits().pop().is_none());
    assert_eq!(b.in_force(), typed);
}

#[test]
fn a_panel_of_a_part_is_measured_by_the_page_and_drawn_once_the_widths_are_in() {
    let mut b = open();
    let shown = b.show();
    assert!(
        texts(&shown).iter().all(|t| *t != "Marks"),
        "nothing of the panel is drawn before the widths are in"
    );
    let host = panel_host(&shown);
    assert!(
        shown.iter().any(|p| matches!(p, Patch::MarkBox { id } if *id == host)),
        "the box is marked for the page to size"
    );
    assert!(b.take_request().is_none(), "a panel with no size yet asks nothing");
    let sized = Event {
        box_w: 300.0,
        box_h: 220.0,
        ..pointer(event::RESIZE, host, [0.0, 0.0])
    };
    assert!(b.event(&sized).is_empty(), "it waits for widths");
    let mut drawn = Vec::new();
    for round in 0..20 {
        let Some(request) = b.take_request() else { break };
        let patches = b.measured(&answer_of(&request)).expect("a readable answer");
        if !patches.is_empty() {
            drawn = patches;
            break;
        }
        assert!(round < 19, "the panel keeps waiting");
    }
    let shown = texts(&drawn);
    assert!(shown.contains(&"Marks"), "{shown:?}");
    assert!(shown.contains(&"north"), "{shown:?}");
    assert!(shown.contains(&"45.0"), "the table reads the marks back: {shown:?}");
}

#[test]
fn a_panel_reads_the_mark_a_drag_moved() {
    let mut b = open();
    let shown = b.show();
    let hs = handles(&shown);
    let host = panel_host(&shown);
    let sized = Event {
        box_w: 300.0,
        box_h: 220.0,
        ..pointer(event::RESIZE, host, [0.0, 0.0])
    };
    b.event(&sized);
    while let Some(r) = b.take_request() {
        b.measured(&answer_of(&r)).expect("answer");
    }
    b.event(&pointer(event::POINTER_DOWN, hs[0], [200.0, 500.0]));
    b.event(&pointer(event::POINTER_MOVE, hs[0], [300.0, 500.0]));
    // the preview is a frame's: the panel is solved again on the moved mark, asking for the one new string
    let mut said: Vec<String> = texts(&b.frame(0.016)).into_iter().map(str::to_owned).collect();
    while let Some(r) = b.take_request() {
        said.extend(
            texts(&b.measured(&answer_of(&r)).expect("answer"))
                .into_iter()
                .map(str::to_owned),
        );
    }
    assert!(said.iter().any(|t| t == "30.0"), "{said:?}");
}

#[test]
fn the_session_hands_the_editor_core_the_commit_and_asks_for_frames_while_a_grip_is_held() {
    let mut s = SessionRun::new();
    let job = RunJob {
        job: 1,
        name: "plots-page.bench".into(),
        text: PAGE.into(),
        step: 1,
        kind: job_kind::TEXT,
        files: files(),
        ..RunJob::default()
    };
    let a = s.take(&job, None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    let hs = handles(&s.show(0));
    assert_eq!(hs.len(), 4);
    s.bench_event(&pointer(event::POINTER_DOWN, hs[0], [200.0, 500.0]))
        .expect("the workbench answers");
    assert!(s.wants_frames(), "a held Grip asks the page for frames");
    s.bench_event(&pointer(event::POINTER_MOVE, hs[0], [300.0, 500.0]));
    s.frame(16.0);
    s.bench_event(&pointer(event::POINTER_UP, hs[0], [300.0, 500.0]))
        .expect("the workbench answers");
    let commit = s
        .take_action_commits()
        .pop()
        .expect("the release is the editor core's edit");
    assert_eq!(commit.base_hash, wb_abi::text_hash(PAGE.encode_utf16()));
    assert!(s.take_action_commits().pop().is_none());
}

/// Answers the page's measure requests until they stop, and says everything drawn meanwhile.
fn measure_all(b: &mut LiveBench) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..40 {
        let Some(request) = b.take_request() else { break };
        let patches = b.measured(&answer_of(&request)).expect("a readable answer");
        said.extend(texts(&patches).into_iter().map(str::to_owned));
    }
    said
}

#[test]
fn a_drag_after_a_package_edit_previews_on_the_edited_files_not_the_ones_the_run_opened_with() {
    let mut b = open();
    let shown = b.show();
    let hs = handles(&shown);
    let host = panel_host(&shown);
    let sized = Event {
        box_w: 300.0,
        box_h: 220.0,
        ..pointer(event::RESIZE, host, [0.0, 0.0])
    };
    b.event(&sized);
    let first = measure_all(&mut b);
    assert!(first.iter().any(|t| t == "Marks"), "{first:?}");
    // an edit of the package's view, taken in place
    let edited = PLOTS.replace("heading(\"Marks\"", "heading(\"Stakes\"");
    assert_ne!(edited, PLOTS);
    let mut files = files();
    files[0].bytes = edited.into_bytes();
    let mut said: Vec<String> = texts(&b.retext_files(PAGE, &files).expect("taken in place"))
        .into_iter()
        .map(str::to_owned)
        .collect();
    said.extend(measure_all(&mut b));
    // the Grip's preview rebuilds the workbench text: it must build against the files in force
    b.event(&pointer(event::POINTER_DOWN, hs[0], [200.0, 500.0]));
    b.event(&pointer(event::POINTER_MOVE, hs[0], [300.0, 500.0]));
    said.extend(texts(&b.frame(0.016)).into_iter().map(str::to_owned));
    said.extend(measure_all(&mut b));
    assert!(said.iter().any(|t| t == "Stakes"), "{said:?}");
    assert!(
        !said.iter().any(|t| t == "Marks"),
        "the preview drew the old files: {said:?}"
    );
}
