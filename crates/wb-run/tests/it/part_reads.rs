//! A composed part's build keys on what its own chain reads in the workbench file (leaf `joJ8zm`, Ben's ruling
//! 2026-12-09): an edit of another part's literal leaves the part running on its build and state, as a package edit
//! does; an edit of anything the part's chain reaches (its literal, a helper `fn`, a type, a shared `let`, a param, a
//! rename) builds it again. Over the designed camera, with a helper, a type and a shared `let` added to its file.

use crate::composed::*;
use bench_check::MemorySources;
use wb_run::{EngineKind, Input, RunOptions, Source, Taken, WorkbenchRun, replay_workbench_source};

/// The camera, the stage reading a helper `fn`, a record type and a `let` it shares with the design.
fn base() -> String {
    let added = "\n// What the parts read beside their literals.\nfn eyeAt(h: f64) -> f64 { return h }\nrecord Spot { z: f64 }\nlet spot: Spot = Spot(z: 1.5)\nlet one: f64 = 1.0\nlet unused: f64 = 3.0\n\n// The lens.";
    CAMERA
        .replacen("\n// The lens.", added, 1)
        .replacen(".eye(0.5)", ".eye(eyeAt(0.5))", 1)
        .replacen(
            ".shape(x: 0.0, y: 0, z: 1.5, size: 0.3)",
            ".shape(x: 0.0, y: 0, z: spot.z, size: 0.3 * one)",
            1,
        )
        .replacen(
            ".surface(radius: 0, t: 0, index: 1)",
            ".surface(radius: 0, t: 0, index: one)",
            1,
        )
}

fn sources() -> &'static MemorySources {
    Box::leak(Box::new(
        MemorySources::new()
            .with_package("lensbench", LENSBENCH)
            .with_package("scene", SCENE),
    ))
}

fn run_of(text: &str, options: RunOptions<'static>) -> WorkbenchRun<'static> {
    let text: &'static str = Box::leak(text.to_string().into_boxed_str());
    let f = fixture(sources(), text, "camera");
    WorkbenchRun::start_source(&Source::new(sources(), "main.bench", text), &f.composed, options)
        .unwrap_or_else(|e| panic!("{e:?}"))
}

/// The design's and the stage's revisions after `edit` of the base text is taken in place.
fn revisions_after(edit: impl Fn(&str) -> String) -> (u32, u32) {
    let base = base();
    let mut run = run_of(&base, RunOptions::default());
    run.run_until(s(1, 1));
    let text = edit(&base);
    assert_ne!(text, base, "the edit changes the text");
    let f = fixture(sources(), &text, "camera");
    assert_eq!(run.rebuild_now(&text, &f.composed).expect("takes it"), Taken::InPlace);
    let rev = |p: &str| run.part(p).expect("a part").revision();
    (rev("design"), rev("stage"))
}

#[test]
fn an_edit_of_one_part_s_literal_builds_that_part_alone() {
    assert_eq!(revisions_after(|t| t.replacen("radius: 60,", "radius: 50,", 1)), (2, 1));
    assert_eq!(revisions_after(|t| t.replacen("eyeAt(0.5)", "eyeAt(0.6)", 1)), (1, 2));
}

#[test]
fn an_edit_of_a_helper_fn_the_part_calls_builds_it() {
    assert_eq!(
        revisions_after(|t| t.replacen("{ return h }", "{ return h + 0.1 }", 1)),
        (1, 2)
    );
}

#[test]
fn an_edit_of_a_type_the_part_names_builds_it() {
    assert_eq!(
        revisions_after(|t| t.replacen("record Spot { z: f64 }", "record Spot { z: f64, w: f64 = 2.0 }", 1)),
        (1, 2)
    );
}

#[test]
fn an_edit_of_a_let_both_parts_read_builds_both() {
    assert_eq!(
        revisions_after(|t| t.replacen("let one: f64 = 1.0", "let one: f64 = 1.25", 1)),
        (2, 2)
    );
}

#[test]
fn an_edit_of_a_param_s_default_builds_every_part() {
    // every part's language reads the top-level params (their names, ranges and numbers)
    assert_eq!(
        revisions_after(|t| t.replacen("param(1500.0,", "param(1600.0,", 1)),
        (2, 2)
    );
}

#[test]
fn a_rename_of_a_helper_builds_the_part_that_calls_it() {
    assert_eq!(revisions_after(|t| t.replace("eyeAt", "eyeOf")), (1, 2));
}

/// A declaration no part reads that is not evaluated as a part builds (a `fn`, a type), added or deleted with the blank
/// lines around it, builds no part.
#[test]
fn adding_or_deleting_a_declaration_no_part_reads_builds_neither() {
    let unread = "\n\nfn unread(x: f64) -> f64 { return x }\n\n// The lens.";
    assert_eq!(revisions_after(|t| t.replacen("\n\n// The lens.", unread, 1)), (1, 1));
    assert_eq!(
        revisions_after(|t| t.replacen("\nrecord Spot", "\n\nrecord Unread { a: f64 }\nrecord Spot", 1)),
        (1, 1)
    );
    assert_eq!(
        revisions_after(|t| t
            .replacen("fn eyeAt(h: f64) -> f64 { return h }\n", "", 1)
            .replace("eyeAt(0.5)", "0.5")),
        (1, 2),
        "a deletion the stage read builds the stage"
    );
}

/// A top-level `let` no part's chain reaches is still evaluated as each part builds (a trap in it refuses the text),
/// so an edit of it builds every part.
#[test]
fn an_edit_of_a_let_no_part_reads_builds_every_part_and_one_that_does_not_check_is_refused() {
    assert_eq!(
        revisions_after(|t| t.replacen("let unused: f64 = 3.0", "let unused: f64 = 4.0", 1)),
        (2, 2)
    );
    // a text that does not check keys every part on the whole file: each is refused, whatever it reaches
    let base = base();
    let run = run_of(&base, RunOptions::default());
    let broken = base.replacen("let unused: f64 = 3.0", "let unused: f64 = nope", 1);
    let f = fixture(sources(), &base, "camera");
    let e = run.prepare_rebuild(&broken, &f.composed).expect_err("refused");
    assert_eq!(e.code, "N022", "{e:?}");
}

/// A part that keeps its build reads what the rebuilt part now sends it; the run records, hashes and replays
/// exactly, on every engine.
#[test]
fn a_kept_part_s_run_records_alike_on_every_engine_and_replays() {
    let base = base();
    let edited = base.replacen("radius: 60,", "radius: 50,", 1);
    let f = fixture(sources(), &edited, "camera");
    let mut records = Vec::new();
    for engine in [EngineKind::Tree, EngineKind::Ir, EngineKind::Lir, EngineKind::C] {
        let mut run = run_of(
            &base,
            RunOptions {
                engine,
                c: Some(crate::common::c_backend()),
                ..RunOptions::default()
            },
        );
        run.input(Input::event(s(1, 1), "stage.tap", json(r#"{"x": 0.2}"#)))
            .expect("logged");
        run.run_until(s(2, 1));
        let stage = run.state_json("stage");
        run.rebuild_now(&edited, &f.composed).expect("takes it");
        for name in run.part_names() {
            let used = run.part(name).expect("a part").engine();
            assert_eq!(used.used, engine, "{name}: {:?}", used.reason);
        }
        // the stage keeps its build and reads the lens the edit built (leaf `TzOSGr`)
        let focal =
            |state: &Option<wb_base::Value>, key: &str| state.as_ref().and_then(|s| s.get(key)?.get("focal")?.as_f64());
        let now = run.state_json("stage");
        assert_ne!(focal(&now, "lens"), focal(&stage, "lens"), "{engine:?}: a new lens");
        assert_eq!(
            focal(&now, "lens"),
            focal(&run.state_json("design"), "camera"),
            "{engine:?}: the design's"
        );
        assert_eq!(
            run.part("stage").expect("a part").revision(),
            1,
            "{engine:?}: and its build"
        );
        run.input(Input::event(s(3, 1), "stage.tap", json(r#"{"x": 0.9}"#)))
            .expect("logged");
        run.run_until(s(4, 1));
        let text: &'static str = Box::leak(base.clone().into_boxed_str());
        let start = fixture(sources(), text, "camera");
        let replay = replay_workbench_source(
            &Source::new(sources(), "main.bench", text),
            &start.composed,
            &run.record(),
            RunOptions {
                engine,
                c: Some(crate::common::c_backend()),
                ..RunOptions::default()
            },
            &|_: &str, t: &str| Ok(fixture(sources(), t, "camera").composed),
        )
        .unwrap_or_else(|e| panic!("{engine:?}: {e:?}"));
        assert!(replay.diverged.is_none(), "{engine:?}: {:?}", replay.diverged);
        for name in replay.run.part_names() {
            let used = replay.run.part(name).expect("a part").engine();
            assert_eq!(used.used, engine, "{name}: {:?}", used.reason);
        }
        records.push(run.record());
    }
    assert!(
        records.windows(2).all(|w| w[0] == w[1]),
        "the same record on every engine"
    );
}
