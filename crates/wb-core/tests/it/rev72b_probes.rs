//! rev72b's probes of the headless page's virtual clock (commit 04740294).

use wb_core::headless::Page;
use wb_core::texts::Open;

fn counter() -> Open {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/headless_counter.bench"),
    )
    .expect("the counter fixture");
    Open {
        program: Some(("main.bench".into(), text)),
        packages: Vec::new(),
    }
}

/// Ten waits of 0.01 s are 0.1 s of clock; each rounds to a whole 1/60 s frame (0.6 -> 1), so the clock reads 10/60.
#[test]
#[ignore = "red_probe_wait_rounds_each_call"]
fn red_probe_small_waits_add_up_to_their_sum_not_a_frame_each() {
    let mut page = Page::open(counter());
    let b = page.run_script(&"wait for=0.01\n".repeat(10));
    assert!(!b.failed());
    assert!((page.clock() - 0.1).abs() < 1.0 / 60.0, "clock {}", page.clock());
}

/// Waits of 0.004 s each round to zero frames: a thousand of them (4 s) never move the clock.
#[test]
#[ignore = "red_probe_wait_rounds_each_call"]
fn red_probe_tiny_waits_are_not_lost() {
    let mut page = Page::open(counter());
    let b = page.run_script(&"wait for=0.004\n".repeat(1000));
    assert!(!b.failed());
    assert!((page.clock() - 4.0).abs() < 0.1, "clock {}", page.clock());
}
