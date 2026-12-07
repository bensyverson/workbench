//! rev64-audio's probes of the audio half of 21b10edc.

use crate::common;
use bench_check::MemorySources;
use common::{json, s};
use wb_run::{Driver, Input, Run, RunOptions, Source};

fn collecting() -> RunOptions<'static> {
    RunOptions {
        collect_audio: true,
        ..RunOptions::default()
    }
}

fn text(block: u32, trap_at: i64) -> String {
    format!(
        r#"bench 1
record Key {{ index: int in 0...127, on: bool }}
pub builder W {{ n: int = 0 }}
record State {{ n: int, heard: int }}
pub language W {{
  fn clock(p: W) -> Clock {{ return .audio(rate: 48000, block: {block}) }}
  fn init(p: W) -> State {{ return State(n: 0, heard: 0) }}
  fn step(st: inout State, p: W, keys: [Key max 4], out: inout Mono) {{
    st.n += 1
    for k in keys {{ st.heard += 1 }}
    if st.n == {trap_at} {{
      let z = st.n - {trap_at}
      st.n = st.n / z
    }}
    for i in 0 ..< out.samples.count {{ out.samples[i] = f32(0.25) }}
  }}
}}
pub let w = W()
"#
    )
}

fn source(entry: String) -> Source<'static> {
    let provider = Box::leak(Box::new(MemorySources::new()));
    Source::new(provider, "main.bench", Box::leak(entry.into_boxed_str()))
}

#[test]
fn blocks_made_before_a_trap_in_one_pull_still_play() {
    let mut run = Run::start_source(&source(text(256, 4)), "w", collecting()).unwrap();
    let mut driver = Driver::new();
    let got = driver.pull(&mut run, 10);
    // Live::pull_audio documents: "the blocks made before it still play"
    let n = match &got {
        Ok(b) => b.len(),
        Err(_) => run.take_audio().len(),
    };
    assert_eq!(n, 3, "blocks 1..3 were made before the trap in step 4: {got:?}");
}

#[test]
fn a_rebuild_to_another_block_size_does_not_mix_sizes_in_one_pull() {
    let mut run = Run::start_source(&source(text(256, 0)), "w", collecting()).unwrap();
    let mut driver = Driver::new();
    run.input(Input::rebuild(
        s(3 * 256, 48000).plus(s(1, 1000)).unwrap(),
        &text(512, 0),
    ))
    .unwrap();
    let got = driver.pull(&mut run, 10).unwrap();
    let sizes: std::collections::BTreeSet<usize> = got.iter().map(|b| b.channels[0].len()).collect();
    assert_eq!(
        sizes.len(),
        1,
        "one AudioBlocks request carries one block size: {sizes:?}"
    );
    // the blocks of the new format are not lost: the next pull makes them, first
    let next = driver.pull(&mut run, 3).unwrap();
    assert_eq!(next.len(), 3);
    assert!(
        next.iter().all(|b| b.channels[0].len() == 512),
        "{:?}",
        next.iter().map(|b| b.t).collect::<Vec<_>>()
    );
    assert_eq!(run.audio_format().map(|f| f.block), Some(512));
}

#[test]
fn t_stays_samples_made_over_the_rate_across_a_rebuild_to_another_block() {
    let mut run = Run::start_source(&source(text(256, 0)), "w", collecting()).unwrap();
    // what the page stamps an edit's rebuild at after block 2 (T = 512 samples): a millisecond on
    run.input(Input::rebuild(
        s(2 * 256, 48000).plus(s(1, 1000)).unwrap(),
        &text(512, 0),
    ))
    .unwrap();
    run.run_until(s(1, 20)).unwrap();
    let mut samples = 0i64;
    for b in run.take_audio() {
        assert_eq!(b.t, s(samples, 48000), "a block made after {samples} samples");
        samples += b.channels[0].len() as i64;
    }
}

#[test]
fn five_keys_between_two_blocks_are_not_lost() {
    let mut run = Run::start_source(&source(text(256, 0)), "w", collecting()).unwrap();
    let mut driver = Driver::new();
    driver.pull(&mut run, 2).unwrap();
    let at = run.t().plus(wb_run::Seconds::MILLI).unwrap();
    for i in 0..5 {
        let r = run.input(Input::event(
            at,
            "keys",
            json(&format!(r#"{{"index": {i}, "on": true}}"#)),
        ));
        assert!(r.is_ok(), "key {i}: {r:?}");
    }
    let r = driver.pull(&mut run, 3);
    assert!(r.is_ok(), "{r:?}");
}

fn rebuilt_run<'a>(src: &Source<'a>, to: &str) -> Run<'a> {
    let mut run = Run::start_source(src, "w", collecting()).unwrap();
    run.input(Input::rebuild(s(2 * 256, 48000).plus(s(1, 1000)).unwrap(), to))
        .unwrap();
    run.run_until(s(1, 20)).unwrap();
    run
}

fn at(v: &[wb_run::AudioBlock]) -> Vec<(wb_run::Seconds, usize)> {
    v.iter().map(|b| (b.t, b.channels[0].len())).collect()
}

#[test]
fn a_rebuild_to_the_same_format_does_not_move_the_grid() {
    let src = source(text(256, 0));
    let mut run = rebuilt_run(&src, &text(256, 0));
    for (i, b) in run.take_audio().iter().enumerate() {
        assert_eq!(b.t, s(i as i64 * 256, 48000));
    }
}

#[test]
fn a_rebuild_to_another_block_makes_the_same_blocks_and_hashes_on_every_engine() {
    let src = source(text(256, 0));
    let play = |engine: wb_run::EngineKind| {
        let options = RunOptions { engine, ..collecting() };
        let mut run = Run::start_source(&src, "w", options).unwrap();
        assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
        run.input(Input::rebuild(
            s(2 * 256, 48000).plus(s(1, 1000)).unwrap(),
            &text(512, 0),
        ))
        .unwrap();
        run.run_until(s(1, 20)).unwrap();
        let blocks = at(&run.take_audio());
        (run.hashes().to_vec(), blocks)
    };
    let want = play(wb_run::EngineKind::Tree);
    assert!(want.1.contains(&(s(768, 48000), 512)), "{:?}", want.1);
    for engine in [wb_run::EngineKind::Ir, wb_run::EngineKind::Lir] {
        assert_eq!(play(engine), want, "{engine:?}");
    }
}

#[test]
fn a_rebuild_to_another_block_replays_and_rewinds_to_the_same_blocks() {
    let src = source(text(256, 0));
    let mut run = rebuilt_run(&src, &text(512, 0));
    let first = at(&run.take_audio());
    assert!(first.contains(&(s(768, 48000), 512)), "{first:?}");
    let hashes = run.hashes().len();
    let again = wb_run::replay_source(&src, &run.record(), collecting()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    // back across the rebuild and forward again: the same blocks
    run.rewind(s(256, 48000), wb_run::Later::Keep).unwrap();
    run.run_until(s(1, 20)).unwrap();
    let second = at(&run.take_audio());
    assert_eq!(run.hashes().len(), hashes);
    assert!(first.ends_with(&second[1..]), "{first:?} vs {second:?}");
}
