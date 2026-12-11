//! Audio out (MODULES.md "Audio out"): a Program with a `.audio(rate:, block:)` clock steps once per block, its `Mono` or
//! `Stereo` output is read as f32 blocks, T is samples made over the rate, and a replay of the log gives the same blocks.

use crate::common;
use common::{checked, json, s};
use wb_run::{AudioBlock, Clock, Driver, Input, Run, RunOptions, Seconds, replay};

/// An FM-shaped Program: voices played from keys, a phase-modulated sine each, one `Mono` block a step.
const SYNTH: &str = r#"
record Key { index: int in 0...127, on: bool }

pub builder Synth {
  rate: int in 8000...96000 = 48000,
  block: int in 16...4096 = 256,
  ratio: f64 = 2.0,
}

record Voice { inc: f64 = 0.0, cphase: f64 = 0.0, mphase: f64 = 0.0, held: bool = false, note: int = 0 }

record State { out meter: f64, voices: [Voice], steps: int }

fn wrap(x: f64) -> f64 { return x - floor(x) }

pub language Synth {
  fn clock(p: Synth) -> Clock { return .audio(rate: p.rate, block: p.block) }
  fn init(p: Synth) -> State {
    return State(meter: 0.0, voices: List(2, (i) => Voice()), steps: 0)
  }
  fn step(st: inout State, p: Synth, keys: [Key max 4], audio: inout Mono) {
    st.steps += 1
    for k in keys {
      if k.on {
        st.voices[0] = Voice(inc: 440.0 * pow(2.0, f64(k.index - 69) / 12.0) / f64(p.rate), held: true, note: k.index)
      } else if st.voices[0].note == k.index {
        st.voices[0].held = false
      }
    }
    var peak = 0.0
    for i in 0 ..< audio.samples.count {
      var sum = 0.0
      for j in 0 ..< st.voices.count {
        var v = st.voices[j]
        if v.held {
          v.mphase = wrap(v.mphase + v.inc * p.ratio)
          v.cphase = wrap(v.cphase + v.inc)
          sum += 0.5 * sin(2.0 * pi * v.cphase + 1.5 * sin(2.0 * pi * v.mphase))
          st.voices[j] = v
        }
      }
      audio.samples[i] = f32(sum)
      peak = max(peak, abs(sum))
    }
    st.meter = peak
  }
}

pub let synth = Synth()
"#;

fn collecting() -> RunOptions<'static> {
    RunOptions {
        collect_audio: true,
        ..RunOptions::default()
    }
}

fn run_of(src: &'static str, name: &str) -> Run<'static> {
    Run::start(checked(src), name, collecting()).expect("starts")
}

fn synth() -> Run<'static> {
    run_of(SYNTH, "synth")
}

fn key(t: Seconds, index: i64, on: bool) -> Input {
    Input::event(t, "keys", json(&format!(r#"{{"index": {index}, "on": {on}}}"#)))
}

fn bits(blocks: &[AudioBlock]) -> Vec<Vec<u32>> {
    blocks
        .iter()
        .flat_map(|b| b.channels.iter().map(|c| c.iter().map(|x| x.to_bits()).collect()))
        .collect()
}

fn peak(b: &AudioBlock) -> f32 {
    b.channels[0].iter().fold(0.0, |m, x| m.max(x.abs()))
}

#[test]
fn an_audio_clock_is_read_and_its_period_is_block_over_rate() {
    let run = synth();
    assert_eq!(
        run.clock(),
        Clock::Audio {
            rate: 48000,
            block: 256
        }
    );
    assert_eq!(run.clock().period(), Some(s(256, 48000)));
    let f = run.audio_format().expect("an audio output");
    assert_eq!((f.rate, f.block, f.channels), (48000, 256, 1));
    assert_eq!(Clock::Frame.period(), None);
}

#[test]
fn one_block_a_step_and_t_is_samples_made_over_the_rate() {
    let mut run = synth();
    run.run_until(s(1, 1)).unwrap();
    let blocks = run.take_audio();
    // 48000 / 256 = 187.5 blocks a second: instants 0, 256/48000, ... up to 1 s
    assert_eq!(blocks.len(), 188);
    assert!(
        blocks
            .iter()
            .all(|b| b.channels.len() == 1 && b.channels[0].len() == 256)
    );
    assert_eq!(blocks[0].t, Seconds::ZERO);
    assert_eq!(blocks[3].t, s(3 * 256, 48000));
    assert!(run.take_audio().is_empty(), "taken blocks are gone");
}

#[test]
fn silence_until_a_key_and_sound_after() {
    let mut run = synth();
    run.input(key(s(1, 100), 69, true)).unwrap();
    run.input(key(s(1, 10), 69, false)).unwrap();
    run.run_until(s(1, 5)).unwrap();
    let blocks = run.take_audio();
    let first_sound = blocks.iter().position(|b| peak(b) > 0.0).expect("a key sounds");
    // the key is stamped 1/100 s; the first instant at or after it is block 2 (512/48000 = 0.0107 s)
    assert_eq!(blocks[first_sound].t, s(2 * 256, 48000));
    assert!(blocks[..first_sound].iter().all(|b| peak(b) == 0.0));
    let last_sound = blocks.iter().rposition(|b| peak(b) > 0.0).unwrap();
    assert!(
        blocks[last_sound].t <= s(1, 10).plus(s(256, 48000)).unwrap(),
        "released at 1/10 s"
    );
    assert!(peak(&blocks[first_sound]) <= 0.5 + 1e-6);
}

#[test]
fn a_replay_of_the_log_gives_the_same_hashes_and_the_same_blocks() {
    let play = |chunks: &[Seconds]| {
        let mut run = synth();
        run.input(key(s(1, 100), 60, true)).unwrap();
        run.input(key(s(3, 100), 64, true)).unwrap();
        run.input(key(s(1, 20), 60, false)).unwrap();
        for t in chunks {
            run.run_until(*t).unwrap();
        }
        run
    };
    let mut whole = play(&[s(1, 4)]);
    let mut chunked = play(&[s(1, 50), s(1, 7), s(1, 4)]);
    assert_eq!(whole.hashes(), chunked.hashes());
    let (a, b) = (whole.take_audio(), chunked.take_audio());
    assert_eq!(
        bits(&a),
        bits(&b),
        "however the run is chunked, it makes the same samples"
    );
    assert!(a.iter().any(|b| peak(b) > 0.0));

    let record = whole.record();
    let mut rp = replay(checked(SYNTH), &record, collecting()).unwrap();
    assert!(rp.diverged.is_none(), "{:?}", rp.diverged);
    assert_eq!(rp.run.hashes(), whole.hashes());
    assert_eq!(
        bits(&rp.run.take_audio()),
        bits(&a),
        "the replay makes the very samples"
    );
}

#[test]
fn a_run_that_is_not_collecting_keeps_no_blocks() {
    let mut run = Run::start(checked(SYNTH), "synth", RunOptions::default()).unwrap();
    run.run_until(s(1, 2)).unwrap();
    assert!(run.take_audio().is_empty());
    assert!(!run.hashes().is_empty());
}

#[test]
fn a_rewind_takes_back_the_blocks_it_replayed() {
    let mut run = synth();
    run.run_until(s(1, 4)).unwrap();
    run.take_audio();
    run.rewind(s(1, 8), wb_run::Later::Keep).unwrap();
    assert!(run.take_audio().is_empty(), "the past plays nothing");
}

const STEREO: &str = r#"
pub builder Pan { left: f64 = 0.25, right: f64 = -0.5 }
record State { n: int }
pub language Pan {
  fn clock(p: Pan) -> Clock { return .audio(rate: 8000, block: 16) }
  fn init(p: Pan) -> State { return State(n: 0) }
  fn step(st: inout State, p: Pan, out: inout Stereo) {
    for i in 0 ..< out.left.count {
      out.left[i] = f32(p.left)
      out.right[i] = f32(p.right)
    }
    st.n += 1
  }
}
pub let pan = Pan()
"#;

#[test]
fn a_stereo_output_gives_two_channels() {
    let mut run = run_of(STEREO, "pan");
    assert_eq!(run.audio_format().map(|f| f.channels), Some(2));
    run.run_until(s(1, 100)).unwrap();
    let blocks = run.take_audio();
    assert_eq!(blocks.len(), 6, "instants 0, 2, 4, 6, 8 and 10 ms");
    assert_eq!(blocks[0].channels[0], vec![0.25f32; 16]);
    assert_eq!(blocks[0].channels[1], vec![-0.5f32; 16]);
}

fn wrong(body: &str) -> String {
    format!(
        r#"
pub builder W {{ n: int = 0 }}
record State {{ n: int }}
pub language W {{
  fn clock(p: W) -> Clock {{ return .audio(rate: 8000, block: 16) }}
  fn init(p: W) -> State {{ return State(n: 0) }}
  fn step(st: inout State, p: W, out: inout Mono) {{
    {body}
    st.n += 1
  }}
}}
pub let w = W()
"#
    )
}

#[test]
fn a_block_of_the_wrong_length_stops_the_run_with_n025() {
    let src: &'static str = Box::leak(wrong("out.samples.push(f32(0.5))").into_boxed_str());
    let mut run = run_of(src, "w");
    let e = run.run_until(s(1, 100)).unwrap_err();
    assert_eq!(e.code, "N025");
    assert!(
        e.message.contains("out") && e.message.contains("16") && e.message.contains("17"),
        "{}",
        e.message
    );
    assert!(run.stopped().is_some());
    assert!(run.take_audio().is_empty(), "nothing is padded or cut");
}

#[test]
fn nan_and_inf_play_as_silence_and_are_counted() {
    let src: &'static str = Box::leak(
        wrong("out.samples[0] = f32(nan)\n    out.samples[1] = f32(inf)\n    out.samples[2] = f32(0.5)")
            .into_boxed_str(),
    );
    let mut run = run_of(src, "w");
    run.run_until(s(1, 1000)).unwrap();
    let blocks = run.take_audio();
    assert_eq!(blocks.len(), 1);
    assert_eq!(&blocks[0].channels[0][..4], &[0.0, 0.0, 0.5, 0.0]);
    assert_eq!(run.audio_nonfinite(), 2);
}

const WRONG_CLOCK: [&str; 2] = [
    // an audio output with a clock that is not audio
    r#"
pub builder W { n: int = 0 }
record State { n: int }
pub language W {
  fn clock(p: W) -> Clock { return .tick(seconds: 0.5) }
  fn init(p: W) -> State { return State(n: 0) }
  fn step(st: inout State, p: W, out: inout Mono) { st.n += 1 }
}
pub let w = W()
"#,
    // an audio clock with no audio output
    r#"
pub builder W { n: int = 0 }
record State { n: int }
pub language W {
  fn clock(p: W) -> Clock { return .audio(rate: 8000, block: 16) }
  fn init(p: W) -> State { return State(n: 0) }
  fn step(st: inout State, p: W) { st.n += 1 }
}
pub let w = W()
"#,
];

#[test]
fn an_audio_clock_and_an_audio_output_go_together_or_the_run_does_not_start() {
    for src in WRONG_CLOCK {
        let e = Run::start(checked(src), "w", RunOptions::default())
            .err()
            .expect("refused");
        assert_eq!(e.code, "N006", "{}", e.message);
    }
}

#[test]
fn a_rate_or_block_outside_its_range_stops_the_run_before_it_starts() {
    for (rate, block) in [(7999, 256), (96001, 256), (48000, 15), (48000, 4097)] {
        let src = STEREO.replace("rate: 8000, block: 16", &format!("rate: {rate}, block: {block}"));
        let src: &'static str = Box::leak(src.into_boxed_str());
        let e = Run::start(checked(src), "pan", RunOptions::default())
            .err()
            .expect("refused");
        assert_eq!(e.code, "N006", "{rate} {block}: {}", e.message);
    }
}

#[test]
fn the_driver_pulls_blocks_on_demand_and_logs_nothing_for_them() {
    let mut run = synth();
    let mut driver = Driver::new();
    let got = driver.pull(&mut run, 3).unwrap();
    assert_eq!(got.len(), 3);
    assert_eq!(run.t(), s(2 * 256, 48000), "T stands at the last block made");
    assert_eq!(run.log_len(), 0, "a pull is no input");
    let more = driver.pull(&mut run, 2).unwrap();
    assert_eq!(more[0].t, s(3 * 256, 48000));
    driver.pause();
    assert!(
        driver.pull(&mut run, 4).unwrap().is_empty(),
        "paused: the run makes no block"
    );
    assert_eq!(run.t(), s(4 * 256, 48000));
    driver.resume(&run);
    assert_eq!(driver.pull(&mut run, 1).unwrap().len(), 1);
}

#[test]
fn a_key_is_heard_at_the_next_block_the_run_has_not_made() {
    let mut run = synth();
    let mut driver = Driver::new();
    driver.pull(&mut run, 4).unwrap();
    // the run stands at block 3; a key now is stamped just after it
    let at = run.t().plus(Seconds::MILLI).unwrap();
    run.input(key(at, 69, true)).unwrap();
    let next = driver.pull(&mut run, 2).unwrap();
    assert_eq!(next[0].t, s(4 * 256, 48000));
    assert!(peak(&next[0]) > 0.0, "the next block hears it");
}

#[test]
fn the_ir_and_the_compiled_hooks_make_the_trees_blocks() {
    let play = |engine: wb_run::EngineKind| {
        let mut run = Run::start(
            checked(SYNTH),
            "synth",
            RunOptions {
                engine,
                c: Some(crate::common::c_backend()),
                ..collecting()
            },
        )
        .unwrap();
        assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
        run.input(key(s(1, 100), 69, true)).unwrap();
        run.input(key(s(1, 20), 69, false)).unwrap();
        run.run_until(s(1, 10)).unwrap();
        (run.hashes().to_vec(), bits(&run.take_audio()))
    };
    let want = play(wb_run::EngineKind::Tree);
    assert!(want.1.iter().flatten().any(|b| *b != 0));
    for engine in [wb_run::EngineKind::Ir, wb_run::EngineKind::Lir, wb_run::EngineKind::C] {
        assert_eq!(play(engine), want, "{engine:?}");
    }
}
