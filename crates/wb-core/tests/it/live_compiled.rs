//! A single Program's live run on the run worker's compiled-code engine (leaf vQIVVL): `Live::open_on` with a compiler
//! plays the hooks on `EngineKind::Wasm`, as a workbench's parts do, and what the page sees (the views, the audio
//! blocks, a param slider's and a Grip's previews and commits, the hashes) is the tree walker's. Natively the compiler's
//! backend refuses (`super::refusing`), so the run asks it and falls back with the reason; bench-wasm-check's
//! `live-program` scenario plays the same script (`tests/live_script`) on the real engine.

use super::live_script::{LENS, fm, fm_transcript, grip_transcript};
use super::refusing::refusing;
use wb_abi::schema::job_kind;
use wb_abi::{RunFile, RunJob};
use wb_core::live::Live;
use wb_core::session_run::{SessionRun, Taken};
use wb_run::{CompilerRef, EngineKind};

#[test]
fn a_programs_live_run_on_a_compiler_asks_it_falls_back_with_the_reason_and_plays_and_sounds_the_same() {
    let (compiler, asked) = refusing();
    let mut on = Live::open_on("fm.bench", &fm(), Default::default(), Some(CompilerRef(compiler)))
        .expect("opens")
        .expect("views");
    assert!(asked.get() > 0, "the hooks went to the compiled engine");
    let used = on.engine().clone();
    assert_eq!(used.requested, EngineKind::Wasm);
    assert_ne!(used.used, EngineKind::Wasm, "the refusing backend runs nothing");
    assert!(used.reason.is_some(), "the fallback says why");
    let mut tree = Live::open("fm.bench", &fm()).expect("opens").expect("views");
    assert_eq!(tree.engine().used, EngineKind::Tree);
    let before = asked.get();
    let got = fm_transcript(&mut on);
    // the rebuild asks for the compiled engine again; its shape is the one opened, so the cache answers it
    assert_eq!(
        on.engine().requested,
        EngineKind::Wasm,
        "the slider's preview rebuilt on the compiled engine"
    );
    assert_eq!(asked.get(), before, "the preview's module came from the shape cache");
    assert_eq!(got, fm_transcript(&mut tree));
    assert!(got.contains("in force true"), "the preview took: {got}");
}

#[test]
fn a_grips_preview_and_commit_on_a_compiler_are_the_tree_walkers() {
    let (compiler, asked) = refusing();
    let mut on = Live::open_on("lens.bench", LENS, Default::default(), Some(CompilerRef(compiler)))
        .expect("opens")
        .expect("views");
    assert_eq!(on.engine().requested, EngineKind::Wasm);
    let opened = asked.get();
    assert!(opened > 0, "the hooks went to the compiled engine");
    let mut tree = Live::open("lens.bench", LENS).expect("opens").expect("views");
    let got = grip_transcript(&mut on);
    assert_eq!(
        on.engine().requested,
        EngineKind::Wasm,
        "the drag's preview rebuilt on the compiled engine"
    );
    assert_eq!(asked.get(), opened, "the drag's module came from the shape cache");
    assert_eq!(got, grip_transcript(&mut tree));
}

fn fm_job(n: u32) -> RunJob {
    RunJob {
        job: n,
        name: "fm.bench".into(),
        text: fm(),
        step: n,
        base_step: n.saturating_sub(1),
        kind: job_kind::TEXT,
        ..RunJob::default()
    }
}

#[test]
fn a_session_on_a_compiler_opens_restarts_and_recovers_a_programs_run_on_it() {
    let (compiler, asked) = refusing();
    let mut s = SessionRun::new().with_compiler(compiler);
    assert_eq!(s.take(&fm_job(1), None).taken, Taken::Opened);
    assert!(asked.get() > 0, "the opened run's hooks went to the compiled engine");
    assert_eq!(s.live().expect("a run").engine().requested, EngineKind::Wasm);
    // new package code takes a new run: judged whole, on the same engine
    let mut j = fm_job(2);
    j.files = vec![RunFile {
        pkg: 0,
        path: "pkg/a.bench".into(),
        bytes: "bench 1\n".into(),
    }];
    assert_eq!(s.take(&j, None).taken, Taken::Restarted);
    assert_eq!(s.live().expect("a run").engine().requested, EngineKind::Wasm);
    // a fresh worker's recovery opens on the same engine
    let mut fresh = SessionRun::new().with_compiler(compiler);
    let mut r = fm_job(3);
    r.kind = job_kind::RECOVER;
    fresh.take(&r, None);
    assert_eq!(fresh.live().expect("a run").engine().requested, EngineKind::Wasm);
    // a session with no compiler plays on the tree walker
    let mut plain = SessionRun::new();
    plain.take(&fm_job(1), None);
    assert_eq!(plain.live().expect("a run").engine().requested, EngineKind::Tree);
}
