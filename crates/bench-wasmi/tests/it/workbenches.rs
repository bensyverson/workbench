//! Whole workbenches and gallery programs, played on the tree walker and on wasmi: the same views, patches, state
//! and sound. These are the pins that say a heavy behavior test of `wb-core` may run on the compiled engine
//! (and, measured, why none was moved: `crates/bench-wasmi/README.md`, "Moving tests").

use bench_check::MemorySources;
use std::cell::RefCell;
use wb_abi::Event;
use wb_abi::schema::event;
use wb_core::live::Live;
use wb_core::live_bench::LiveBench;
use wb_run::{CompilerRef, EngineKind};

#[path = "../../../wb-core/tests/it/lens_bench_fixture.rs"]
mod lens_bench_fixture;

thread_local! {
    static COMPILER: &'static RefCell<bench_wasm::engine::Compiler> =
        Box::leak(Box::new(RefCell::new(bench_wasmi::compiler())));
}

fn compiler() -> CompilerRef<'static> {
    CompilerRef(COMPILER.with(|c| *c))
}

fn modules() -> usize {
    COMPILER.with(|c| c.borrow().cached())
}

#[test]
fn lens_bench_shows_and_plays_the_same_on_the_compiled_engine() {
    let files = lens_bench_fixture::run_files();
    let open = |on: Option<CompilerRef<'static>>| {
        LiveBench::open_on("lens-bench.bench", lens_bench_fixture::WORKBENCH, &files, on)
            .expect("opens")
            .expect("a workbench")
    };
    let mut tree = open(None);
    let mut wasm = open(Some(compiler()));
    assert!(
        modules() > 0,
        "the parts' hooks went to the compiled engine and compiled"
    );
    assert_eq!(wasm.views(), tree.views());
    assert_eq!(wasm.findings(), tree.findings());
    assert_eq!(format!("{:?}", wasm.show()), format!("{:?}", tree.show()));
    for i in 0..40 {
        let wall = f64::from(i) * 0.05;
        assert_eq!(
            format!("{:?}", wasm.frame(wall)),
            format!("{:?}", tree.frame(wall)),
            "frame {i}"
        );
    }
    assert_eq!(wasm.in_force(), tree.in_force());
    assert_eq!(wasm.t(), tree.t());
}

fn fm_sources() -> (String, MemorySources) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fm-synth");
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
    (entry, MemorySources::new().with_package_files("fm", &list))
}

fn key(kind: u32, value: &str) -> Event {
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

/// The FM synth gallery example: a key held, then let go, gives the tree walker's samples bit for bit. About 7 s
/// unoptimized (wasmi at the dev profile's `opt-level = 0`), under 1 s with wasmi at 3.
#[test]
#[ignore = "prerelease"]
fn the_fm_synth_gallery_example_sounds_the_same_on_the_compiled_engine() {
    let play = |on: Option<CompilerRef<'static>>| {
        let (entry, provider) = fm_sources();
        let mut live = Live::open_on("fm-synth.bench", &entry, provider, on)
            .expect("opens")
            .expect("views");
        let engine = live.engine().clone();
        live.show(0);
        live.event(&key(event::GESTURE, ""));
        let mut audio = Vec::new();
        live.event(&key(event::KEY_DOWN, "KeyQ"));
        audio.extend(live.pull_audio(40));
        live.event(&key(event::KEY_UP, "KeyQ"));
        audio.extend(live.pull_audio(40));
        let bits: Vec<Vec<u32>> = audio
            .iter()
            .map(|b| b.channels.iter().flatten().map(|x| x.to_bits()).collect())
            .collect();
        (engine, bits, live.in_force())
    };
    let (tree_engine, tree_bits, tree_force) = play(None);
    let (wasm_engine, wasm_bits, wasm_force) = play(Some(compiler()));
    assert_eq!(tree_engine.used, EngineKind::Tree);
    assert_eq!(wasm_engine.used, EngineKind::Wasm, "{:?}", wasm_engine.reason);
    assert!(
        wasm_bits.iter().flatten().any(|b| f32::from_bits(*b).abs() > 1e-4),
        "the key sounded"
    );
    assert_eq!(wasm_bits, tree_bits);
    assert_eq!(wasm_force, tree_force);
}
