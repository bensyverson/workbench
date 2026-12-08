//! The native compiled-code engine beats as the interpreters do (leaf UMQGmf): a `Tick` that brings the steps to a
//! multiple of `bench_rt::BEAT_STEPS` calls `bench_rt::beat`, so the two compiled engines stay alike. The hook is
//! process-wide, so the count is a lower bound.

use crate::common;

use bench_lir::*;
use bench_rt::{BEAT_STEPS, TrapKind, set_beat};
use common::*;
use std::sync::atomic::{AtomicU64, Ordering};

static BEATS: AtomicU64 = AtomicU64::new(0);

fn count() {
    BEATS.fetch_add(1, Ordering::SeqCst);
}

/// `spin(n)`: a loop of `n` passes, each a tick.
fn spin(p: &mut Program) {
    let s = site(p, &[TrapKind::Steps], 10, "spin");
    let mut b = FuncBuilder::new("spin", &[I32], &[], true);
    let (n, i) = (b.param(0), b.local(I32));
    b.block(|b, out| {
        b.loop_(|b, top| {
            let done = b.let_(I32, Op::Bin(BinKind::GeS, I32, i.into(), n.into()));
            b.emit(Stmt::BrIf {
                cond: done.into(),
                label: out,
            });
            b.emit(Stmt::Tick(s));
            b.set(i, Op::Bin(BinKind::Add, I32, i.into(), i32c(1)));
            b.emit(Stmt::Br(top));
        });
    });
    b.emit(Stmt::Return(vec![]));
    p.add_func(b.finish());
}

#[test]
fn a_loop_of_ticks_beats_once_every_beat_steps() {
    set_beat(Some(count));
    let mut p = Program::default();
    spin(&mut p);
    let before = BEATS.load(Ordering::SeqCst);
    let r = run(&p, "spin", &[c32(3 * BEAT_STEPS as i32)]);
    assert_eq!(r.result, Ok(Returned::Value(vec![])));
    assert_eq!(r.counts.steps, 3 * BEAT_STEPS);
    let beats = BEATS.load(Ordering::SeqCst) - before;
    assert!(beats >= 3, "three beat periods of ticks beat three times, got {beats}");
}
