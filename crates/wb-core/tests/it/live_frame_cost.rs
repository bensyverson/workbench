//! What a display frame costs the FM synth's live run while six keys are held (leaf loRuJ5): the views drawn again as the
//! run moves, apart from the audio pulled between frames. A measurement, not a check:
//! `cargo test --release -p wb-core --test it a_live_frame_costs -- --ignored --nocapture`; the wasm's (the page's build
//! and engine) is `scripts/preview-cost/cadence.mjs`.

use std::path::Path;
use std::time::Instant;

use bench_check::MemorySources;
use wb_abi::schema::event;
use wb_abi::{Event, MeasureAnswer, MeasureJob, Request};
use wb_core::live::Live;

fn ev(kind: u32, value: &str) -> Event {
    Event {
        node: 0,
        target: 0,
        kind,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.to_owned(),
        under: vec![],
    }
}

/// The whole FM synth file opened as the page opens it, every view shown and the Patch panel sized and measured.
pub(crate) fn open_whole() -> Live {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fm-synth");
    let entry = std::fs::read_to_string(root.join("fm-synth.bench")).expect("the entry file");
    let mut files: Vec<(String, String)> = Vec::new();
    for e in std::fs::read_dir(root.join("packages/fm")).expect("the package folder") {
        let path = e.expect("an entry").path();
        if path.extension().is_some_and(|x| x == "bench") {
            let name = path.file_name().expect("a name").to_string_lossy().into_owned();
            files.push((name, std::fs::read_to_string(&path).expect("a module")));
        }
    }
    let list: Vec<(&str, &str)> = files.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
    let provider = MemorySources::new().with_package_files("fm", &list);
    let mut live = Live::open_in("fm-synth.bench", &entry, provider)
        .expect("opens")
        .expect("a Program with views");
    let panel = live
        .views()
        .iter()
        .position(|v| v.name == "patch")
        .expect("the Patch panel");
    live.show(panel);
    live.resize(400.0, 600.0);
    for _ in 0..30 {
        let Some(Request::Measure { bytes, .. }) = live.take_request() else {
            break;
        };
        let job = MeasureJob::decode(&bytes).expect("a job");
        let answer = MeasureAnswer {
            job: job.job,
            widths: job.asks.iter().map(|a| a.text.chars().count() as f32 * 5.5).collect(),
        };
        live.measured(&answer.encode()).expect("a readable answer");
    }
    live.event(&ev(event::GESTURE, ""));
    live
}

#[test]
#[ignore = "prerelease"]
fn a_live_frame_costs() {
    let mut live = open_whole();
    for k in 0..6 {
        live.event(&ev(
            event::MIDI,
            &format!(r#"{{"t":0,"bytes":[144,{},100]}}"#, 48 + 3 * k),
        ));
    }
    let format = live.audio_format().expect("sound");
    let (rate, block) = (f64::from(format.rate), f64::from(format.block));
    let (mut frames, mut pulls, mut ring) = (Vec::new(), Vec::new(), 0.0);
    for _ in 0..300 {
        let t = Instant::now();
        live.frame(1.0 / 60.0);
        frames.push(t.elapsed().as_secs_f64() * 1000.0);
        ring = f64::max(0.0, ring - rate / 60.0);
        if ring < 8192.0 {
            let n = ((8192.0 - ring) / block).ceil().min(64.0) as usize;
            let t = Instant::now();
            ring += live.pull_audio(n).len() as f64 * block;
            pulls.push(t.elapsed().as_secs_f64() * 1000.0);
        }
    }
    frames.sort_by(f64::total_cmp);
    let median = frames[frames.len() / 2];
    let sound: f64 = pulls.iter().sum();
    println!(
        "frame median {median:.2} ms ({:.0}% of a 16.7 ms frame); {} pulls, {sound:.0} ms of work for 5 s of audio ({:.1}%)",
        median / (1000.0 / 60.0) * 100.0,
        pulls.len(),
        sound / 5000.0 * 100.0
    );
}
