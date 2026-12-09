//! I7QMlM: a drag's logged rebuilds hold their entry text once per distinct value, and a changed span as a patch.
//! A fast sibling of `mem80_drag_growth` (which measures the process): this sums the bytes the logged rebuild
//! inputs' texts own, for a package-literal drag (every rebuild names the same entry text) and an entry drag (every
//! rebuild's text differs by a literal).

use super::session_bench_package_grip::{handle, lens, pointer, workbench};
use super::session_bench_package_write::{CAMERA, LENSBENCH, files};
use wb_abi::Event;
use wb_abi::schema::event;
use wb_core::live_bench::LiveBench;

const FRAMES: usize = 120;

fn pad(kib: usize) -> String {
    "// padding padding padding padding padding padding padding pad\n".repeat(kib * 1024 / 62)
}

/// What the logged rebuilds' texts own, and how many there are.
fn held(b: &LiveBench) -> (usize, usize) {
    let record = b.record();
    let texts: Vec<_> = record
        .inputs
        .iter()
        .filter(|i| i.kind == wb_run::InputKind::Rebuild)
        .filter_map(|i| i.text())
        .collect();
    (wb_run::Text::held_bytes(texts.iter().copied()), texts.len())
}

#[test]
fn a_package_literal_drag_holds_its_entry_text_once() {
    let text = format!("{}{}", workbench(), pad(100));
    let mut b = LiveBench::open("camera.bench", &text, &files(&lens()))
        .expect("composes")
        .expect("holds a workbench");
    let h = handle(&b.show());
    b.event(&pointer(event::POINTER_DOWN, h, [500.0, 500.0]));
    for i in 0..FRAMES {
        b.event(&pointer(event::POINTER_MOVE, h, [500.0 + 60.0 * i as f32, 500.0]));
        b.frame(1.0 / 60.0);
    }
    let (bytes, n) = held(&b);
    assert!(n >= FRAMES / 2, "the drag logged its rebuilds: {n}");
    assert!(
        bytes < 2 * text.len(),
        "{n} rebuilds hold {bytes} bytes of a {} byte text",
        text.len()
    );
}

#[test]
fn an_entry_literal_drag_holds_a_patch_per_rebuild() {
    let text = format!("{CAMERA}{}", pad(100));
    let mut e = LiveBench::open("camera.bench", &text, &files(LENSBENCH))
        .expect("composes")
        .expect("holds a workbench");
    e.show();
    let (row, _) = e.slider_nodes("sensor").expect("the sensor slider");
    for i in 0..FRAMES {
        e.event(&Event {
            kind: event::INPUT,
            value: format!("{}", 60.0 + i as f64 / 40.0),
            ..pointer(event::INPUT, row, [0.0, 0.0])
        });
        e.frame(1.0 / 60.0);
    }
    let (bytes, n) = held(&e);
    assert!(n >= FRAMES / 2, "the drag logged its rebuilds: {n}");
    assert!(
        bytes < 2 * text.len(),
        "{n} rebuilds hold {bytes} bytes of a {} byte text",
        text.len()
    );
}
