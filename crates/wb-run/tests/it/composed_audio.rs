//! A composed run plays the sound of its part with an audio output (`[wb.audio]`, MODULES.md "Audio out"): the device's
//! pulls pace the run as they do a Program's, the other parts step on the same T by their own clocks, and a workbench with
//! no sound makes no block.

use crate::composed::*;
use bench_check::MemorySources;
use wb_run::{AudioFormat, Driver, Pacing, RunOptions, Source, WorkbenchRun};

const TONE: &str = r#"bench 1
record Key { index: int in 0...127, on: bool }
export builder Tone { level: f64 = 0.25 }
record State { n: int = 0 }
pub language Tone {
  fn clock(p: Tone) -> Clock { return .audio(rate: 48000, block: 64) }
  fn init(p: Tone) -> State { return State() }
  fn step(st: inout State, p: Tone, keys: [Key max 4], out: inout Mono) {
    st.n += 1
    for i in 0 ..< out.samples.count { out.samples[i] = f32(p.level) }
  }
  fn text(st: State, p: Tone) -> String { return "blocks {st.n}" }
}
"#;

fn entry(parts: &str) -> String {
    let voice = if parts.contains("voice") {
        "let voice = Tone().level(0.5)\n"
    } else {
        ""
    };
    format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"relay\" {{ Relay }}\nuse \"tone\" {{ Tone }}\nlet gain = param(1.0, in: 0.0...100.0)\n\
         let quiet = Relay().gain(gain)\n{voice}pub let w = Workbench()\n{parts}  .show(quiet)\n"
    )
}

fn sources() -> MemorySources {
    MemorySources::new()
        .with_package("relay", RELAY)
        .with_package("tone", TONE)
}

fn start(text: &str) -> WorkbenchRun<'static> {
    let m: &'static MemorySources = Box::leak(Box::new(sources()));
    let text: &'static str = Box::leak(text.to_owned().into_boxed_str());
    let options = RunOptions {
        pacing: Pacing::Display,
        collect_audio: true,
        ..RunOptions::default()
    };
    let composed = fixture(&sources(), text, "w").composed;
    WorkbenchRun::start_source(&Source::new(m, "main.bench", text), &composed, options)
        .unwrap_or_else(|e| panic!("{e:?}"))
}

#[test]
fn a_composed_run_says_its_audio_format_and_the_pulls_pace_it() {
    let mut run = start(&entry("  .part(quiet)\n  .part(voice)\n"));
    assert_eq!(
        run.audio_format(),
        Some(AudioFormat {
            rate: 48000,
            block: 64,
            channels: 1
        })
    );
    let mut driver = Driver::new();
    let first = driver.pull(&mut run, 5).expect("pulls");
    assert_eq!(first.len(), 5);
    assert!(first.iter().all(|b| b.channels[0].iter().all(|x| *x == 0.5)));
    let second = driver.pull(&mut run, 3).expect("pulls");
    assert_eq!(second.len(), 3);
    assert!(
        second[0].t > first[4].t,
        "the second pull goes on from where the first stopped"
    );
    // T moved by blocks only: 8 blocks of 64 samples at 48000 a second
    assert!(
        (run.t().as_f64() - 7.0 * 64.0 / 48000.0).abs() < 1e-9,
        "{}",
        run.t().as_f64()
    );
}

#[test]
fn a_composed_run_with_no_sound_makes_no_block() {
    let mut run = start(&entry("  .part(quiet)\n"));
    assert_eq!(run.audio_format(), None);
    let mut driver = Driver::new();
    assert!(driver.pull(&mut run, 4).expect("pulls").is_empty());
}

#[test]
fn a_paused_composed_run_makes_no_block_and_the_blocks_nobody_plays_do_not_pile_up() {
    let mut run = start(&entry("  .part(quiet)\n  .part(voice)\n"));
    let mut driver = Driver::new();
    driver.pause();
    assert!(driver.pull(&mut run, 4).expect("pulls").is_empty());
    driver.resume(&run);
    assert_eq!(driver.pull(&mut run, 4).expect("pulls").len(), 4);
    // every part's blocks are taken, so the ones nobody plays do not pile up
    assert!(run.take_audio().is_empty());
}
