//! A composed run takes an edit in place (leaf `3lr1aW`): a workbench text that keeps its parts and
//! wires rebuilds each part at one stamp, the log carries the text, and a replay rebuilds; a text
//! that changes the composition is answered "new run" with nothing moved. Over the designed camera
//! and the survey.

use crate::composed::*;
use bench_check::MemorySources;
use wb_base::Value;
use wb_run::{
    Composed, Input, InputKind, RunError, RunOptions, Source, Taken, WorkbenchRecord, WorkbenchRun,
    replay_workbench_source,
};

pub fn camera_sources() -> MemorySources {
    MemorySources::new()
        .with_package("lensbench", LENSBENCH)
        .with_package("scene", SCENE)
}

pub fn survey_sources() -> MemorySources {
    MemorySources::new()
        .with_package("site", SITE)
        .with_package("rover", ROVER)
        .with_package("tally", TALLY)
}

/// The camera's text with the first surface's radius (60 in the file) set to `radius`.
pub fn camera_text_with(radius: i64) -> String {
    CAMERA.replace(".surface(radius: 60,", &format!(".surface(radius: {radius},"))
}

/// The survey's text with the first sample's worth (5 in the file) set to `worth`.
pub fn survey_text_with(worth: i64) -> String {
    SURVEY.replace(
        ".sample(x: 30, y: 40, worth: 5)",
        &format!(".sample(x: 30, y: 40, worth: {worth})"),
    )
}

/// A workbench text checked and composed: what a host does before it asks a run to rebuild.
pub struct Edit {
    pub text: String,
    pub composed: Composed,
}

pub fn camera_edit(radius: i64) -> Edit {
    let text = camera_text_with(radius);
    let f = fixture(&camera_sources(), &text, "camera");
    Edit {
        text,
        composed: f.composed,
    }
}

pub fn survey_edit(worth: i64) -> Edit {
    let text = survey_text_with(worth);
    let f = fixture(&survey_sources(), &text, "survey");
    Edit {
        text,
        composed: f.composed,
    }
}

/// A run of the camera that can rebuild from text (its sources outlive the test).
pub fn camera_run(options: RunOptions<'static>) -> WorkbenchRun<'static> {
    let m: &'static MemorySources = Box::leak(Box::new(camera_sources()));
    let text: &'static str = Box::leak(CAMERA.to_string().into_boxed_str());
    let f = camera();
    WorkbenchRun::start_source(&Source::new(m, "main.bench", text), &f.composed, options)
        .unwrap_or_else(|e| panic!("{e:?}"))
}

pub fn survey_run(options: RunOptions<'static>) -> WorkbenchRun<'static> {
    let m: &'static MemorySources = Box::leak(Box::new(survey_sources()));
    let text: &'static str = Box::leak(SURVEY.to_string().into_boxed_str());
    let f = survey();
    WorkbenchRun::start_source(&Source::new(m, "main.bench", text), &f.composed, options)
        .unwrap_or_else(|e| panic!("{e:?}"))
}

fn focal(run: &WorkbenchRun) -> f64 {
    let design = run.state_json("design").expect("a state");
    design
        .get("camera")
        .and_then(|c| c.get("focal"))
        .and_then(Value::as_f64)
        .unwrap_or_else(|| panic!("no focal in {}", wb_base::canonical(&design)))
}

/// What a host's compose step does for a text of the camera.
pub fn compose_camera(text: &str) -> Result<Composed, RunError> {
    Ok(fixture(&camera_sources(), text, "camera").composed)
}

pub fn replays_camera(run: &WorkbenchRun<'static>, what: &str) {
    replays_camera_record(&run.record(), what);
}

/// A record of the camera replayed from its text: no divergence.
pub fn replays_camera_record(record: &WorkbenchRecord, what: &str) {
    let r = replay_camera_record(record);
    assert!(r.diverged.is_none(), "{what}: {:?}", r.diverged);
}

pub fn replay_camera_record(record: &WorkbenchRecord) -> wb_run::WorkbenchReplay<'static> {
    let m: &'static MemorySources = Box::leak(Box::new(camera_sources()));
    let text: &'static str = Box::leak(CAMERA.to_string().into_boxed_str());
    let f = camera();
    replay_workbench_source(
        &Source::new(m, "main.bench", text),
        &f.composed,
        record,
        RunOptions::default(),
        &|_: &str, text: &str| compose_camera(text),
    )
    .unwrap_or_else(|e| panic!("{e:?}"))
}

#[test]
fn an_edit_that_keeps_the_parts_and_wires_is_taken_in_place_and_replays() {
    let mut run = camera_run(RunOptions::default());
    run.input(Input::event(s(1, 1), "stage.tap", json(r#"{"x": 0.2}"#)))
        .expect("logged");
    run.run_until(s(2, 1));
    let before = focal(&run);
    assert!((before - 120.0).abs() < 1e-9, "{before}");
    let edit = camera_edit(50);
    let taken = run.rebuild_now(&edit.text, &edit.composed).expect("takes it");
    assert_eq!(taken, Taken::InPlace);
    // The log carries the text, stamped a millisecond past the last instant run.
    let rebuild = run.log().last().expect("a log entry");
    assert_eq!(rebuild.kind, InputKind::Rebuild);
    assert_eq!(rebuild.rebuild_source().as_deref(), Some(edit.text.as_str()));
    assert_eq!(run.edited(), Some(edit.text.as_str()));
    // a part builds again only when what its own chain reads changed (leaf `joJ8zm`): the radius is the design's
    assert_eq!(
        run.part("design").expect("a part").revision(),
        2,
        "the design was rebuilt once"
    );
    assert_eq!(
        run.part("stage").expect("a part").revision(),
        1,
        "the stage reads nothing the edit changed, and keeps its build"
    );
    // The parts are demand Programs and the design keeps the state its inputs made (a picked file
    // among them), but the edited build steps it at the edit's stamp: the lens shown is the edited one.
    assert!((focal(&run) - before).abs() > 1.0, "the lens changed: {}", focal(&run));
    run.input(Input::event(s(3, 1), "stage.tap", json(r#"{"x": 0.9}"#)))
        .expect("logged");
    run.run_until(s(4, 1));
    replays_camera(&run, "after an edit");
    // A record with a rebuild reads back.
    let record = run.record();
    let back = WorkbenchRecord::from_json(&record.to_json()).expect("reads back");
    assert_eq!(back, record);
}

#[test]
fn a_changed_composition_is_not_taken_in_place_and_nothing_moves() {
    let mut run = camera_run(RunOptions::default());
    run.run_until(s(1, 1));
    let hashes = run.hashes().to_vec();
    let log = run.log().len();
    // The clock source is part of the composition.
    let text = CAMERA.replace(".clock(.none)", ".clock(.display)");
    let composed = fixture(&camera_sources(), &text, "camera").composed;
    match run.rebuild_now(&text, &composed).expect("answers") {
        Taken::NewRun(why) => assert!(why.contains("clock"), "{why}"),
        Taken::InPlace => panic!("a changed clock cannot be taken in place"),
    }
    assert_eq!(run.log().len(), log, "nothing was logged");
    assert_eq!(run.hashes(), hashes.as_slice());
    assert_eq!(run.edited(), None);
    assert_eq!(run.part("design").expect("a part").revision(), 1);
    // The same file without a wire is another composition too.
    let text = CAMERA.replace(
        "  .wire(from: stage.out.focusRequest, to: design.in.focusAt, delay: true)\n",
        "",
    );
    let text = text.replace("  .rename(stage.out.focusRequest.distance, design.in.focusAt.to)\n", "");
    let composed = fixture(&camera_sources(), &text, "camera").composed;
    assert!(matches!(
        run.rebuild_now(&text, &composed).expect("answers"),
        Taken::NewRun(_)
    ));
}

#[test]
fn an_edit_a_part_cannot_build_changes_nothing_in_any_part() {
    let mut run = camera_run(RunOptions::default());
    run.run_until(s(1, 1));
    let log = run.log().len();
    let edit = camera_edit(50);
    // The text that does not check, with a record that says it composed: the parts refuse it.
    let broken = format!("{}\nlet = oops", edit.text);
    let e = run.rebuild_now(&broken, &edit.composed).expect_err("refused");
    assert_eq!(e.code, "N022", "{e:?}");
    assert_eq!(run.log().len(), log);
    assert_eq!(run.edited(), None);
    for p in ["design", "stage"] {
        assert_eq!(run.part(p).expect("a part").revision(), 1, "{p}");
        assert!(run.part(p).expect("a part").notes().is_empty(), "{p}");
    }
    // And the run goes on as it was: an edit that is good is still taken.
    assert_eq!(
        run.rebuild_now(&edit.text, &edit.composed).expect("takes it"),
        Taken::InPlace
    );
}

#[test]
fn preparing_a_rebuild_answers_as_rebuild_now_would_and_moves_nothing() {
    let mut run = camera_run(RunOptions::default());
    run.run_until(s(1, 1));
    let log = run.log().len();
    let edit = camera_edit(50);
    let broken = format!("{}\nlet = oops", edit.text);
    let e = run.prepare_rebuild(&broken, &edit.composed).expect_err("refused");
    assert_eq!(e.code, "N022", "{e:?}");
    let other = CAMERA.replace(".clock(.none)", ".clock(.display)");
    let composed = fixture(&camera_sources(), &other, "camera").composed;
    assert!(matches!(
        run.prepare_rebuild(&other, &composed).expect("answers"),
        Taken::NewRun(_)
    ));
    assert_eq!(
        run.prepare_rebuild(&edit.text, &edit.composed).expect("ok"),
        Taken::InPlace
    );
    assert_eq!(run.log().len(), log, "nothing was logged");
    assert_eq!(run.edited(), None);
    assert_eq!(run.part("design").expect("a part").revision(), 1);
    // the text it prepared is then taken, as a rebuild_now with no preparation
    assert_eq!(
        run.rebuild_now(&edit.text, &edit.composed).expect("takes"),
        Taken::InPlace
    );
    assert_eq!(run.part("design").expect("a part").revision(), 2);
}

#[test]
fn a_run_without_a_source_cannot_rebuild() {
    let f = camera();
    let mut run = WorkbenchRun::start(&f.ck, &f.composed, RunOptions::default()).expect("starts");
    let edit = camera_edit(50);
    let e = run.rebuild_now(&edit.text, &edit.composed).expect_err("refused");
    assert_eq!(e.code, "N024");
}

#[test]
fn the_log_takes_a_rebuild_only_through_rebuild_at() {
    let mut run = camera_run(RunOptions::default());
    let e = run
        .input(Input::rebuild(s(1, 1), &camera_text_with(50)))
        .expect_err("refused");
    assert_eq!(e.code, "N011");
    let edit = camera_edit(50);
    run.run_until(s(1, 1));
    let e = run
        .rebuild_at(s(0, 1), &edit.text, &edit.composed)
        .expect_err("refused");
    assert_eq!(e.code, "N021", "a stamp at or before the last instant");
    assert_eq!(
        run.rebuild_at(s(3, 2), &edit.text, &edit.composed).expect("takes"),
        Taken::InPlace
    );
    run.run_until(s(2, 1));
    assert_eq!(run.part("design").expect("a part").revision(), 2);
}

#[test]
fn the_survey_takes_an_edit_between_ticks_and_the_edit_replays() {
    let mut run = survey_run(RunOptions::default());
    for i in survey_inputs().into_iter().filter(|i| i.t <= s(1, 1)) {
        run.input(i).expect("logged");
    }
    run.run_until(s(1, 2));
    let edit = survey_edit(9);
    assert_eq!(
        run.rebuild_now(&edit.text, &edit.composed).expect("takes it"),
        Taken::InPlace
    );
    run.run_until(s(2, 1));
    assert_eq!(run.part("ground").expect("a part").revision(), 2);
    let m: &'static MemorySources = Box::leak(Box::new(survey_sources()));
    let f = survey();
    let r = replay_workbench_source(
        &Source::new(m, "main.bench", SURVEY),
        &f.composed,
        &run.record(),
        RunOptions::default(),
        &|_: &str, text: &str| Ok(fixture(&survey_sources(), text, "survey").composed),
    )
    .expect("replays");
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
}

/// The scene's text, which says the focus its lens input carries.
fn stage_focus(run: &mut WorkbenchRun) -> String {
    run.text("stage").expect("a text")
}

/// Found by leaf 4jWnye (the workbench in the page): after a rebuild in place on display pacing, the lens keeps the
/// moved slider but the scene's lens input reverted to what it was at the start (leaf zkfuhr).
#[test]
fn a_slider_moved_at_zero_survives_a_rebuild_in_place_in_every_part() {
    let mut run = camera_run(RunOptions {
        pacing: wb_run::Pacing::Display,
        ..RunOptions::default()
    });
    run.input(Input::param(s(0, 1), "objdist", json("2000")))
        .expect("logged");
    run.run_until(s(0, 1));
    let design = run.text("design").expect("a text");
    let stage = stage_focus(&mut run);
    let edit = camera_edit(50);
    assert_eq!(
        run.rebuild_now(&edit.text, &edit.composed).expect("takes it"),
        Taken::InPlace
    );
    assert!(
        run.text("design").expect("a text").contains("focus 2000 mm"),
        "{design}"
    );
    let after = stage_focus(&mut run);
    assert!(
        stage.contains("focus 2.00 m") && after.contains("focus 2.00 m"),
        "{stage} / {after}: the scene's lens input is the lens's output after the rebuild"
    );
}

#[test]
fn input_now_stamps_past_the_last_instant_so_a_second_move_at_the_same_t_lands() {
    let mut run = camera_run(RunOptions::default());
    let t = run.t();
    let first = run.input_now("objdist", json("2000")).expect("logged");
    assert!(first >= t);
    run.run_until(first);
    let second = run
        .input_now("objdist", json("3000"))
        .expect("a second move is not refused");
    assert!(second > first, "{} vs {}", second.text(), first.text());
    run.run_until(second);
    assert!(run.text("design").expect("a text").contains("focus 3000 mm"));
    assert!(
        run.input_now("nope", json("1")).is_err(),
        "an unknown slider is still refused"
    );
}

/// A provider that counts the package texts it hands out.
struct Counting {
    inner: MemorySources,
    packages: std::cell::Cell<u32>,
}

impl bench_check::SourceProvider for Counting {
    fn file(&self, path: &str) -> Option<String> {
        self.inner.file(path)
    }
    fn package(&self, name: &str) -> Option<String> {
        self.packages.set(self.packages.get() + 1);
        self.inner.package(name)
    }
}

#[test]
fn a_rebuild_checks_the_text_once_for_all_its_parts() {
    let m: &'static Counting = Box::leak(Box::new(Counting {
        inner: camera_sources(),
        packages: std::cell::Cell::new(0),
    }));
    let text: &'static str = Box::leak(CAMERA.to_string().into_boxed_str());
    let f = camera();
    let mut run = WorkbenchRun::start_source(&Source::new(m, "main.bench", text), &f.composed, RunOptions::default())
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(run.part_names().len(), 2, "two parts, each built from the whole text");
    let edit = camera_edit(70);
    // what one check of the edit reads
    m.packages.set(0);
    assert!(bench_check::check("main.bench", &edit.text, m).ok());
    let one = m.packages.get();
    assert!(one > 0);
    m.packages.set(0);
    run.prepare_rebuild(&edit.text, &edit.composed)
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(m.packages.get(), one, "the parts share one check of the text");
    // the rebuild it prepared lands in every part as a run that checked the text per part
    run.rebuild_now(&edit.text, &edit.composed)
        .unwrap_or_else(|e| panic!("{e:?}"));
    let mut other = camera_run(RunOptions::default());
    other
        .rebuild_now(&edit.text, &edit.composed)
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(focal(&run), focal(&other));
    assert_eq!(run.state_json("stage"), other.state_json("stage"));
}
