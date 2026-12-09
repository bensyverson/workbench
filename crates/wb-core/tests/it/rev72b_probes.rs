//! rev72b's probes of the headless page's virtual clock (commit 04740294), now the clock's regression tests.

use wb_core::headless::{Page, Status};
use wb_core::texts::Open;

fn counter() -> Open {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/headless_counter.bench"),
    )
    .expect("the counter fixture");
    Open {
        book: Vec::new(),
        program: Some(("main.bench".into(), text)),
        packages: Vec::new(),
    }
}

/// Ten waits of 0.01 s are 0.1 s of clock, not a rounded frame each.
#[test]
fn small_waits_add_up_to_their_sum_not_a_frame_each() {
    let mut page = Page::open(counter());
    let b = page.run_script(&"wait for=0.01\n".repeat(10));
    assert!(!b.failed());
    assert!((page.clock() - 0.1).abs() < 1.0 / 60.0, "clock {}", page.clock());
}

/// Waits of 0.004 s each are not lost: a thousand of them are 4 s.
#[test]
fn tiny_waits_are_not_lost() {
    let mut page = Page::open(counter());
    let b = page.run_script(&"wait for=0.004\n".repeat(1000));
    assert!(!b.failed());
    assert!((page.clock() - 4.0).abs() < 0.1, "clock {}", page.clock());
}

/// An absurd wait or `@T` is refused with its own code, and the clock stays where it was.
#[test]
fn an_absurd_wait_is_refused_not_looped() {
    let mut page = Page::open(counter());
    let b = page.run_script("wait for=0.5\nwait for=1e15\n@999999999 print\nwait for=0.5\n");
    let code = |i: usize| match &b.blocks[i].status {
        Status::Error { code, .. } => code.clone(),
        s => format!("{s:?}"),
    };
    assert_eq!(code(1), "WB025");
    assert_eq!(code(2), "WB025");
    assert!(matches!(b.blocks[3].status, Status::Ok | Status::Cascaded { .. }));
}

/// `@T` lands on the frame at or before T, and a T inside the current frame is not past.
#[test]
fn at_t_lands_on_the_frame_at_or_before() {
    let mut page = Page::open(counter());
    let b = page.run_script("@0.1 print\n@0.105 print\n@0.11 print\n");
    assert!(!b.failed(), "{b:?}");
    // 0.11 s is frame 6 (0.1 s), not frame 7
    assert!((page.clock() - 0.1).abs() < 1e-9, "clock {}", page.clock());
}
