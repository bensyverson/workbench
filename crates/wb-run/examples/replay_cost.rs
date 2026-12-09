//! What a replay of a long log costs, for the page's watchdog (the page core design,
//! `project/2026-12-07-page-core-design.md`, question 2): a fresh run worker recovers a session by
//! replaying the record the editor core kept, so the replay's wall time is how long the page is
//! without a run after a watchdog's termination.
//!
//! `cargo run --release -p wb-run --example replay_cost [seconds]` (default 600: ten minutes of
//! play). Each scenario is played live, then replayed from its record, on the tree walker and the
//! IR interpreter; it prints the steps, the inputs, the record's JSON size (hashes included), the
//! log's alone, the bytes of the rebuild texts it holds, and both wall times.
//! The Programs are the FM-shaped parity fixtures (`tests/parity/mod.rs`), the synth also at an
//! audio block rate (375 blocks a second, 48 kHz in blocks of 128) and with a text edit (a rebuild,
//! as fork B1 logs every settled text that builds) every two seconds.

#[path = "../tests/parity/mod.rs"]
#[allow(unused_imports)]
mod parity;

#[path = "../tests/seeded/mod.rs"]
#[allow(dead_code, unused_imports)]
mod seeded;

use bench_check::{MemorySources, check};
use std::time::Instant;
use wb_run::{EngineKind, Input, Run, RunOptions, Seconds, Source, replay, replay_source};

fn secs(n: i64, d: i64) -> Seconds {
    Seconds::new(n, d).expect("seconds")
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn entry(src: &str) -> &'static str {
    leak(format!("bench 1\n{src}\n"))
}

struct Row {
    name: String,
    engine: EngineKind,
    steps: usize,
    inputs: usize,
    record_bytes: usize,
    log_bytes: usize,
    text_bytes: usize,
    play_ms: f64,
    replay_ms: f64,
}

fn options(engine: EngineKind) -> RunOptions<'static> {
    RunOptions {
        engine,
        ..RunOptions::default()
    }
}

/// Plays `program` of `text` with `inputs` to `until`, then replays its record from the text.
fn measure(name: &str, text: &'static str, program: &str, inputs: &[Input], until: Seconds, engine: EngineKind) -> Row {
    let provider: &'static MemorySources = Box::leak(Box::new(MemorySources::new()));
    let source = Source::new(provider, "main.bench", text);
    let rebuilds = inputs.iter().any(|i| matches!(i.kind, wb_run::InputKind::Rebuild));
    let t0 = Instant::now();
    let mut run = if rebuilds {
        Run::start_source(&source, program, options(engine)).expect("start")
    } else {
        let ck: &'static _ = Box::leak(Box::new(check("main.bench", text, provider)));
        Run::start(ck, program, options(engine)).expect("start")
    };
    for i in inputs {
        run.input(i.clone()).expect("input");
    }
    run.run_until(until).expect("run");
    let play_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let record = run.record();
    let record_bytes = wb_base::canonical(&record.to_json()).len();
    let log_bytes = wb_base::canonical(&record.log.to_json()).len();
    let text_bytes: usize = inputs
        .iter()
        .filter(|i| matches!(i.kind, wb_run::InputKind::Rebuild))
        .map(|i| i.json_value().as_str().map_or(0, str::len))
        .sum();
    let steps = run.hashes().len();
    let t1 = Instant::now();
    let replayed = if rebuilds {
        replay_source(&source, &record, options(engine)).expect("replay")
    } else {
        let ck: &'static _ = Box::leak(Box::new(check("main.bench", text, provider)));
        replay(ck, &record, options(engine)).expect("replay")
    };
    let replay_ms = t1.elapsed().as_secs_f64() * 1000.0;
    assert!(
        replayed.diverged.is_none(),
        "{name}: the replay diverged: {:?}",
        replayed.diverged
    );
    Row {
        name: name.to_string(),
        engine,
        steps,
        inputs: inputs.len(),
        record_bytes,
        log_bytes,
        text_bytes,
        play_ms,
        replay_ms,
    }
}

fn main() {
    let total: i64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(600);
    let until = secs(total, 1);
    let synth = entry(parity::FM_SYNTH);
    let synth_audio = entry(&parity::FM_SYNTH.replace("seconds: 0.125", "seconds: 0.0026666666666666666"));
    let voices = entry(parity::FM_VOICES);

    // A key down every quarter second and its release an eighth later.
    let mut keys = Vec::new();
    for i in 0..(total * 4) {
        let note = 48 + (i % 24);
        keys.push(Input::event(
            secs(2 * i + 1, 8),
            "down",
            wb_base::parse(&format!(r#"{{"note": {note}, "vel": 0.8}}"#)).unwrap(),
        ));
        keys.push(Input::event(
            secs(2 * i + 2, 8),
            "up",
            wb_base::parse(&format!(r#"{{"note": {note}}}"#)).unwrap(),
        ));
    }

    // A text edit every two seconds, as a settle under live text logs it: the ratio's default moves.
    let mut edits = Vec::new();
    for i in 1..(total / 2) {
        let text = entry(&parity::FM_SYNTH.replace("ratio: f64 = 2.0", &format!("ratio: f64 = 2.{}", i % 97 + 1)));
        edits.push(Input::rebuild(
            secs(2 * i, 1).plus(secs(1, 1000)).expect("seconds"),
            text,
        ));
    }

    let mut rows = Vec::new();
    for engine in [EngineKind::Tree, EngineKind::Ir] {
        rows.push(measure("synth, 8 blocks/s", synth, "synth", &[], until, engine));
        rows.push(measure("synth, 375 blocks/s", synth_audio, "synth", &[], until, engine));
        rows.push(measure("voices, 8 keys/s", voices, "mgr", &keys, until, engine));
        rows.push(measure(
            "synth, an edit every 2 s",
            synth,
            "synth",
            &edits,
            until,
            engine,
        ));
    }
    println!("{total} s of play; wall times on this machine, release build");
    println!(
        "{:<28} {:<5} {:>8} {:>7} {:>12} {:>10} {:>10} {:>10} {:>10}",
        "scenario", "eng", "steps", "inputs", "record B", "log B", "texts B", "play ms", "replay ms"
    );
    for r in rows {
        println!(
            "{:<28} {:<5} {:>8} {:>7} {:>12} {:>10} {:>10} {:>10.1} {:>10.1}",
            r.name,
            format!("{:?}", r.engine),
            r.steps,
            r.inputs,
            r.record_bytes,
            r.log_bytes,
            r.text_bytes,
            r.play_ms,
            r.replay_ms
        );
    }
}
