//! A workbench file in the run worker's session (leaf 4jWnye): the composed run opens beside the single Program's, each
//! cell of its page tree is a pane named for what it shows, a part's pane shows its `text` hook (`[wb.page-text]`), the
//! `.controls` pane the sliders, and a settled edit is taken in place by the composed run.

use wb_abi::schema::{event, job_kind};
use wb_abi::{Event, PageCell, Patch, RunFile, RunJob};
use wb_core::session_run::{SessionRun, Taken};

const CAMERA: &str = include_str!("../../../bench-check/tests/fixtures/workbench/camera/camera.bench");
const SURVEY: &str = include_str!("../../../bench-check/tests/fixtures/workbench/survey/survey.bench");
const LENSBENCH: &str =
    include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/lensbench/lensbench.bench");
const SCENE: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/scene/scene.bench");
const SITE: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/site/site.bench");
const ROVER: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/rover/rover.bench");
const TALLY: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/tally/tally.bench");

fn file(path: &str, text: &str) -> RunFile {
    RunFile {
        pkg: 0,
        path: path.into(),
        bytes: text.into(),
    }
}

fn camera_job(n: u32, text: &str) -> RunJob {
    RunJob {
        job: n,
        name: "camera.bench".into(),
        text: text.into(),
        step: n,
        kind: job_kind::TEXT,
        files: vec![
            file("lensbench/lensbench.bench", LENSBENCH),
            file("scene/scene.bench", SCENE),
        ],
        ..RunJob::default()
    }
}

fn survey_job() -> RunJob {
    RunJob {
        job: 1,
        name: "survey.bench".into(),
        text: SURVEY.into(),
        step: 1,
        kind: job_kind::TEXT,
        files: vec![
            file("site/site.bench", SITE),
            file("rover/rover.bench", ROVER),
            file("tally/tally.bench", TALLY),
        ],
        ..RunJob::default()
    }
}

fn texts(patches: &[Patch]) -> String {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The node of the slider named `name` in the `.controls` pane (its `data-slider` attribute).
fn slider(patches: &[Patch], name: &str) -> u32 {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::Attr { id, name: n, value } if n == "data-slider" && value == name => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no slider `{name}`"))
}

fn input(node: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind: event::INPUT,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.into(),
        under: Vec::new(),
    }
}

#[test]
fn the_designed_camera_opens_as_a_workbench_with_a_pane_per_cell_and_its_page_tree() {
    let mut s = SessionRun::new();
    let a = s.take(&camera_job(1, CAMERA), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    assert_eq!(a.taken, Taken::Opened);
    assert!(s.live().is_none(), "the lens alone is not opened as the single Program");
    assert_eq!(
        a.report.views,
        Some(vec!["design".to_owned(), "stage".into(), ".controls".into()])
    );
    assert_eq!(
        a.report.page,
        Some(PageCell::Row(vec![
            (10_000, PageCell::Pane("design".into())),
            (
                4_000,
                PageCell::Column(vec![
                    (3_000, PageCell::Pane("stage".into())),
                    (1_000, PageCell::Pane(".controls".into())),
                ])
            ),
        ]))
    );
}

#[test]
fn each_parts_pane_shows_its_text_and_the_controls_pane_its_sliders() {
    let mut s = SessionRun::new();
    s.take(&camera_job(1, CAMERA), None);
    let shown = s.show(0);
    let t = texts(&shown);
    assert!(t.contains("design: focal"), "{t}");
    assert!(t.contains("stage: 3 shapes"), "{t}");
    for name in ["sensor", "fnumber", "objdist"] {
        slider(&shown, name);
    }
    // each pane is drawn in its own host, in the report's order
    for (slot, _) in ["design", "stage", ".controls"].iter().enumerate() {
        let host = wb_core::page::view_host(slot);
        assert!(
            shown
                .iter()
                .any(|p| matches!(p, Patch::Create { parent, .. } if *parent == host))
        );
    }
}

#[test]
fn moving_a_slider_plays_it_into_the_composed_run_and_redraws_the_parts_text() {
    let mut s = SessionRun::new();
    s.take(&camera_job(1, CAMERA), None);
    let shown = s.show(0);
    let before = texts(&shown);
    let objdist = slider(&shown, "objdist");
    let after = texts(&s.bench_event(&input(objdist, "2000")).expect("the workbench answers"));
    assert!(after.contains("focus 2000 mm"), "the lens refocuses: {after}");
    assert!(after.contains("2000"), "the slider's value is shown: {after}");
    assert_ne!(before, after);
}

#[test]
fn a_settled_edit_of_the_workbench_file_is_taken_in_place_and_a_bad_one_keeps_the_run() {
    let mut s = SessionRun::new();
    s.take(&camera_job(1, CAMERA), None);
    let shown = s.show(0);
    s.bench_event(&input(slider(&shown, "objdist"), "2000"));
    let edited = CAMERA.replace("size: 0.5)", "size: 0.6)");
    let a = s.take(&camera_job(2, &edited), None);
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
    assert_eq!(a.report.step, 2);
    assert_eq!(s.bench().expect("the same workbench").in_force(), edited);
    // What the slider moved before the edit is not checked here: wb-run's rebuild in place drops a value wire's last
    // value (crates/wb-run/tests/it/composed_rebuild.rs, the probe named for this leaf, ignored until fixed).
    let broken = CAMERA.replace(".part(stage)", ".part(nothing)");
    let a = s.take(&camera_job(3, &broken), None);
    assert_eq!(a.taken, Taken::Kept);
    assert_eq!(a.report.step, 2);
}

#[test]
fn a_workbench_with_clock_none_says_after_n_inputs_and_one_on_a_display_clock_says_t() {
    let mut s = SessionRun::new();
    s.take(&camera_job(1, CAMERA), None);
    let shown = s.show(0);
    s.pane_patches();
    assert!(s.status_markup().contains("after 0 inputs"), "{}", s.status_markup());
    assert!(
        !s.pane_markup().contains("range"),
        "no scrubber for a run with no timeline"
    );
    // the run opened on its instant at 0 ([wb.instant-zero]), so a param moved by a slider, an edit of the text, is a
    // rebuild a millisecond on, as every edit after an instant is (T moves a millisecond per input). The status line's
    // count is apart from T: a slider's move is a drag's preview until its release commits it, and the commit is the one
    // input the count says
    let objdist = slider(&shown, "objdist");
    s.bench_event(&input(objdist, "2000")).expect("the workbench answers");
    s.pane_patches();
    assert!(
        s.status_markup().contains("after 0 inputs"),
        "a preview is no input: {}",
        s.status_markup()
    );
    s.bench_event(&change(objdist, "2000")).expect("the workbench answers");
    s.pane_patches();
    assert!(s.status_markup().contains("after 1 input"), "{}", s.status_markup());
    let mut survey = SessionRun::new();
    survey.take(&survey_job(), None);
    for k in 0..=32 {
        survey.frame(f64::from(k) * 16.0);
    }
    survey.pane_patches();
    assert!(survey.status_markup().contains("T 0."), "{}", survey.status_markup());
}

#[test]
fn the_survey_opens_with_its_row_and_its_display_clock_asks_for_frames() {
    let mut s = SessionRun::new();
    let a = s.take(&survey_job(), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    assert_eq!(
        a.report.views,
        Some(vec!["ground".to_owned(), ".controls".into(), "log".into()])
    );
    let t = texts(&s.show(0));
    assert!(t.contains("ground: 5 of 5 samples left"), "{t}");
    assert!(t.contains("Survey: 0 found"), "{t}");
    assert!(s.wants_frames());
    for k in 0..=32 {
        s.frame(f64::from(k) * 16.0);
    }
    assert!(s.bench().expect("a workbench").t() > 0.4, "display frames move the run");
}

#[test]
fn a_part_that_traps_in_a_frame_is_said_in_the_pane() {
    let mut job = survey_job();
    let site = SITE.replacen(
        "    var pushed = 0\n",
        "    var pushed = 0\n    let boom = 1 / pushed\n    if boom > 5 { pushed = 9 }\n",
        1,
    );
    assert_ne!(site, SITE, "the edit found its place");
    job.files[0] = file("site/site.bench", &site);
    let mut s = SessionRun::new();
    let a = s.take(&job, None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    s.show(0);
    let mut said = String::new();
    for k in 0..=32 {
        said.push_str(&texts(&s.frame(f64::from(k) * 16.0).patches));
    }
    assert!(said.contains("N015"), "the trap is said, not dropped: {said}");
}

#[test]
fn a_second_slider_move_at_the_same_instant_lands() {
    let mut s = SessionRun::new();
    s.take(&camera_job(1, CAMERA), None);
    let shown = s.show(0);
    let objdist = slider(&shown, "objdist");
    s.bench_event(&input(objdist, "2000")).expect("the workbench answers");
    let second = texts(&s.bench_event(&input(objdist, "3000")).expect("the workbench answers"));
    assert!(second.contains("focus 3000 mm"), "{second}");
}

#[test]
fn a_session_on_a_compiler_plays_a_workbenchs_parts_through_it_and_shows_the_same() {
    let (compiler, asked) = super::refusing::refusing();
    let mut on = SessionRun::new().with_compiler(compiler);
    let a = on.take(&camera_job(1, CAMERA), None);
    assert_eq!(a.taken, Taken::Opened, "{:?}", a.report.diags);
    assert!(asked.get() > 0, "the parts' hooks went to the compiled engine");
    let mut tree = SessionRun::new();
    tree.take(&camera_job(1, CAMERA), None);
    let (shown, tree_shown) = (on.show(0), tree.show(0));
    assert_eq!(texts(&shown), texts(&tree_shown));
    // a slider's preview rebuilds on the same engine, and still shows what the tree walker shows
    let before = asked.get();
    let moved = on
        .bench_event(&input(slider(&shown, "objdist"), "2000"))
        .expect("the workbench answers");
    let tree_moved = tree
        .bench_event(&input(slider(&tree_shown, "objdist"), "2000"))
        .expect("the workbench answers");
    assert!(texts(&moved).contains("focus 2000 mm"), "{}", texts(&moved));
    assert_eq!(texts(&moved), texts(&tree_moved));
    // the param's literal is no part of the program's shape (bench_ir::print_shape), so the compiled engine's cache
    // answers the rebuild: the instantiator is not asked again
    assert_eq!(
        asked.get(),
        before,
        "the rebuilt part's module came from the shape cache"
    );
}

fn change(node: u32, value: &str) -> Event {
    let mut ev = input(node, value);
    ev.kind = event::CHANGE_VALUE;
    ev
}

#[test]
fn a_drag_of_a_control_counts_as_the_one_input_its_commit_is() {
    let mut s = SessionRun::new();
    s.take(&camera_job(1, CAMERA), None);
    let shown = s.show(0);
    let objdist = slider(&shown, "objdist");
    // a drag: a preview per move, and the release at the value the last preview already showed
    s.bench_event(&input(objdist, "1800"));
    s.bench_event(&input(objdist, "2000"));
    s.bench_event(&change(objdist, "2000"));
    s.pane_patches();
    assert!(s.status_markup().contains("after 1 input"), "{}", s.status_markup());
    // a release at a value no preview showed is the drag's one input too
    let mut t = SessionRun::new();
    t.take(&camera_job(1, CAMERA), None);
    let shown = t.show(0);
    let objdist = slider(&shown, "objdist");
    t.bench_event(&input(objdist, "1800"));
    t.bench_event(&change(objdist, "2400"));
    t.pane_patches();
    assert!(t.status_markup().contains("after 1 input"), "{}", t.status_markup());
}

#[test]
fn two_separate_commits_read_as_two_inputs() {
    let mut s = SessionRun::new();
    s.take(&camera_job(1, CAMERA), None);
    let shown = s.show(0);
    let objdist = slider(&shown, "objdist");
    s.bench_event(&change(objdist, "2000"));
    s.bench_event(&change(objdist, "3000"));
    s.pane_patches();
    assert!(s.status_markup().contains("after 2 inputs"), "{}", s.status_markup());
    // each drag with its previews: still one input each
    let mut t = SessionRun::new();
    t.take(&camera_job(1, CAMERA), None);
    let shown = t.show(0);
    let objdist = slider(&shown, "objdist");
    t.bench_event(&input(objdist, "1800"));
    t.bench_event(&change(objdist, "2000"));
    t.bench_event(&input(objdist, "3100"));
    t.bench_event(&change(objdist, "3000"));
    t.pane_patches();
    assert!(t.status_markup().contains("after 2 inputs"), "{}", t.status_markup());
}

#[test]
fn an_applied_text_edit_counts_one() {
    let mut s = SessionRun::new();
    s.take(&camera_job(1, CAMERA), None);
    let edited = CAMERA.replace("size: 0.5)", "size: 0.6)");
    let a = s.take(&camera_job(2, &edited), None);
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
    s.pane_patches();
    assert!(s.status_markup().contains("after 1 input"), "{}", s.status_markup());
    // a take of the text the run already holds — a gesture's commit landing — is no new input
    let a = s.take(&camera_job(3, &edited), None);
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
    s.pane_patches();
    assert!(s.status_markup().contains("after 1 input"), "{}", s.status_markup());
    // a drag's commit is one input on top of the edit
    let shown = s.show(0);
    let objdist = slider(&shown, "objdist");
    s.bench_event(&input(objdist, "2000"));
    s.bench_event(&change(objdist, "2000"));
    s.pane_patches();
    assert!(s.status_markup().contains("after 2 inputs"), "{}", s.status_markup());
}
