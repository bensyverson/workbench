//! Lens Bench as a person drives it: the headless page over `examples/lens-bench/`. The stage is the `scene` package
//! the gallery's two cameras carry (`examples/virtual-camera/packages/scene`, the same text as
//! `examples/designed-camera/packages/scene`), so the page a person sees there holds the picture a tap focuses through.
//! The tap's request crosses the delayed wire back to the lens with no display frame between: the workbench is
//! `.clock(.none)` and the scene no longer ticks every frame to carry it (1a402e14 runs a pending crossing on the
//! input that sent it).

use super::headless_page::example;
use wb_core::headless::{Page, batch_text};

fn page() -> Page {
    Page::open(example("lens-bench", "lens-bench.bench"))
}

/// Runs `script` and demands that every line passes.
fn run(page: &mut Page, script: &str) {
    let b = page.run_script(script);
    assert!(!b.failed(), "{}", batch_text(&b));
}

/// The stand-in scene listed its shapes by position alone; the package names each shape and reports it by name and
/// depth, and the page holds the picture a tap lands on.
#[test]
fn the_lens_bench_stage_is_the_scene_package_the_two_cameras_share() {
    let mut page = page();
    run(&mut page, "expect text=stage has=\"cone: at (0.40, 0.50, 2.40) m\"\n");
    run(&mut page, "expect text=stage has=\"selected card\"\n");
    // and the picture the tap lands on is a pane of the page, drawn through the lens the wire delivers
    run(&mut page, "expect pane=stage.picture has=\"focus 1000.00 m\"\n");
}

/// A tap on the scene asks the lens to focus there. The press plays the tap into the scene, which asks; the request
/// crosses the delayed wire to the lens, which solves and sends its camera back — with no `wait` between, so no
/// display frame carries it ([wb.clock]: `.clock(.none)` steps only when an input arrives).
#[test]
fn a_tap_on_the_lens_bench_picture_refocuses_the_lens_with_no_frame_between() {
    let mut page = page();
    // before the tap the lens is at its object distance, an infinite 1000 m
    run(&mut page, "expect text=stage has=\"focus 1000.00 m\"\n");
    // the picture's middle: the ball sits on the lens axis, so the tap lands on it, 1.5 m out
    run(&mut page, "press at=64,48 view=stage.picture\n");
    run(&mut page, "expect text=stage has=\"focus 1.50 m\"\n");
}
