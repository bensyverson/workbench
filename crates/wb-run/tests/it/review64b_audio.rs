//! rev64b-run's probes of the audio grid's origin (bf4f01cc).

use crate::common::s;
use bench_check::MemorySources;
use wb_run::{Input, Run, RunOptions, Source};

fn collecting() -> RunOptions<'static> {
    RunOptions {
        collect_audio: true,
        ..RunOptions::default()
    }
}

fn text(rate: u32, block: u32) -> String {
    format!(
        r#"bench 1
pub builder W {{ n: int = 0 }}
record State {{ n: int }}
pub language W {{
  fn clock(p: W) -> Clock {{ return .audio(rate: {rate}, block: {block}) }}
  fn init(p: W) -> State {{ return State(n: 0) }}
  fn step(st: inout State, p: W, out: inout Mono) {{
    st.n += 1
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

fn at(v: &[wb_run::AudioBlock]) -> Vec<(wb_run::Seconds, usize)> {
    v.iter().map(|b| (b.t, b.channels[0].len())).collect()
}

/// every block's instant is the samples made before it over the rate (one rate per run)
fn exact(blocks: &[wb_run::AudioBlock], rate: i64) {
    let mut made = 0i64;
    for b in blocks {
        assert_eq!(b.t, s(made, rate), "{:?}", at(blocks));
        made += b.channels[0].len() as i64;
    }
}

fn chain<'a>(src: &Source<'a>) -> Run<'a> {
    let mut run = Run::start_source(src, "w", collecting()).unwrap();
    run.input(Input::rebuild(
        s(2 * 256, 48000).plus(s(1, 1000)).unwrap(),
        &text(48000, 512),
    ))
    .unwrap();
    run.input(Input::rebuild(s(1, 30), &text(48000, 128))).unwrap();
    run.input(Input::rebuild(s(1, 20), &text(48000, 128))).unwrap();
    run.input(Input::rebuild(s(1, 15), &text(48000, 256))).unwrap();
    run.run_until(s(1, 10)).unwrap();
    run
}

#[test]
fn a_rate_change_chain_replays_and_rewinds_alike() {
    let src = source(text(48000, 256));
    let mut run = Run::start_source(&src, "w", collecting()).unwrap();
    run.input(Input::rebuild(s(1, 90), &text(44100, 100))).unwrap();
    run.input(Input::rebuild(s(1, 40), &text(48000, 256))).unwrap();
    run.input(Input::rebuild(s(1, 20), &text(44100, 441))).unwrap();
    run.run_until(s(1, 10)).unwrap();
    let first = at(&run.take_audio());
    let hashes = run.hashes().to_vec();
    eprintln!("{first:?}");
    let again = wb_run::replay_source(&src, &run.record(), collecting()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    for back in [s(0, 1), s(1, 100), s(1, 50), s(1, 30), s(3, 40)] {
        run.rewind(back, wb_run::Later::Keep).unwrap();
        run.run_until(s(1, 10)).unwrap();
        let second = at(&run.take_audio());
        assert!(!second.is_empty());
        assert!(
            first.ends_with(&second[1..]) || first.ends_with(&second),
            "back {back:?}\n{first:?}\n{second:?}"
        );
        assert_eq!(run.hashes().to_vec(), hashes, "back {back:?}");
    }
}

#[test]
fn a_chain_of_rebuilds_stays_exact_and_replays_and_rewinds_alike() {
    let src = source(text(48000, 256));
    let mut run = chain(&src);
    let first = run.take_audio();
    exact(&first, 48000);
    let hashes = run.hashes().to_vec();
    let again = wb_run::replay_source(&src, &run.record(), collecting()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    for back in [s(0, 1), s(1, 100), s(1, 25), s(1, 14), s(1, 30), s(1, 20)] {
        run.rewind(back, wb_run::Later::Keep).unwrap();
        run.run_until(s(1, 10)).unwrap();
        let second = run.take_audio();
        let fs = at(&first);
        let ss = at(&second);
        assert!(!ss.is_empty());
        assert!(
            fs.ends_with(&ss[1..]) || fs.ends_with(&ss),
            "back {back:?}\n{fs:?}\n{ss:?}"
        );
        assert_eq!(run.hashes().to_vec(), hashes, "back {back:?}");
    }
}
