//! What one slider preview costs on Lens Bench's workbench page (leaf yI5GHq): the event (the run rebuilt on the text with
//! the literal written, on the composition in force, leaf 7ifUxY) and the frame and measure answers after it. A
//! measurement, not a check: `cargo test --release -p wb-core --test it a_slider_preview_costs -- --ignored --nocapture`;
//! the wasm's is `scripts/preview-cost`.

use super::lens_bench_fixture::{WORKBENCH, run_files};
use wb_abi::schema::event;
use wb_abi::{Event, MeasureAnswer, MeasureJob, Patch, Request, RunFile};
use wb_core::live_bench::LiveBench;
use wb_core::sources::sources_of;

fn ev(kind: u32, node: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: 5.0,
        y: 5.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.into(),
        under: vec![],
    }
}

fn answer_of(request: &Request) -> Vec<u8> {
    let Request::Measure { bytes, .. } = request else {
        panic!("not a measure request");
    };
    let job = MeasureJob::decode(bytes).expect("a job");
    MeasureAnswer {
        job: job.job,
        widths: job.asks.iter().map(|a| a.text.chars().count() as f32 * 5.5).collect(),
    }
    .encode()
}

/// Answers every measure ask until none is left; what drew.
fn drain(b: &mut LiveBench) -> Vec<Patch> {
    let mut drawn = Vec::new();
    for _ in 0..40 {
        let Some(request) = b.take_request() else { break };
        drawn.extend(b.measured(&answer_of(&request)).expect("a readable answer"));
    }
    drawn
}

/// The workbench opened and shown: the patches of the page, then those the panels drew once each had a box.
fn open_page(name: &str, text: &str, files: &[RunFile]) -> (LiveBench, Vec<Patch>, Vec<Patch>) {
    let mut b = LiveBench::open(name, text, sources_of(files))
        .expect("composes")
        .expect("holds a workbench");
    let shown = b.show();
    let hosts: Vec<u32> = shown
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, value } if name == "class" && value.split(' ').any(|c| c == "wb-panel") => {
                Some(*id)
            }
            _ => None,
        })
        .collect();
    assert!(!hosts.is_empty(), "the page has a panel");
    let mut panels = Vec::new();
    for host in hosts {
        let sized = Event {
            box_w: 400.0,
            box_h: 300.0,
            ..ev(event::RESIZE, host, "")
        };
        panels.extend(b.event(&sized));
        panels.extend(drain(&mut b));
    }
    (b, shown, panels)
}

/// The nodes made with `type` set to `range`.
fn ranges(patches: &[Patch]) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, value } if name == "type" && value == "range" => Some(*id),
            _ => None,
        })
        .collect()
}

#[test]
#[ignore = "measurement: run with --release --ignored --nocapture"]
fn a_slider_preview_costs_what_it_costs() {
    let (mut b, shown, panels) = open_page("lens-bench.bench", WORKBENCH, &run_files());
    let _ = &panels;
    let sliders = ranges(&shown);
    eprintln!("form ranges: {sliders:?}");
    for (name, node, lo, hi) in [
        ("sensor", sliders[0], 10.0f64, 100.0f64),
        ("fnumber", sliders[1], 1.0, 16.0),
        ("objdist", sliders[2], 200.0, 5000.0),
    ] {
        for pass in 0..2 {
            let n = 15;
            let mut ev_t = 0.0;
            let mut fr_t = 0.0;
            let mut patches = 0;
            for i in 0..n {
                let v = lo + (hi - lo) * (i as f64 + 0.5) / n as f64;
                let t = std::time::Instant::now();
                let out = b.event(&ev(event::INPUT, node, &format!("{v}")));
                ev_t += t.elapsed().as_secs_f64() * 1e3;
                patches += out.len();
                let t = std::time::Instant::now();
                let mut o2 = b.frame(0.016);
                o2.extend(drain(&mut b));
                fr_t += t.elapsed().as_secs_f64() * 1e3;
                patches += o2.len();
            }
            eprintln!(
                "PREVIEW COST {name} pass{pass}: event {:.1} ms, frame+measure {:.1} ms per preview, {} patches/preview",
                ev_t / n as f64,
                fr_t / n as f64,
                patches / n
            );
        }
    }
}
