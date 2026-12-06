//! The run block's operations as Rust functions (`run_block::charge`, `fits`, `reserve`,
//! `record_trap`): the one expansion the interpreter's `Charge`/`Reserve`/trap and the primitive
//! bridge share, held to bench-rt's `Meter`.

use bench_lir::Region;
use bench_lir::run_block as rb;
use bench_rt::{Budget, Meter, TrapKind};

fn region(cells: u64) -> Region {
    Region::new(Budget {
        steps: 10,
        depth: 10,
        cells,
    })
}

#[test]
fn a_charge_counts_then_traps_past_the_budget_as_the_meter_does() {
    let mut r = region(5);
    let b = r.run_block();
    let mut meter = Meter::new(Budget {
        steps: 10,
        depth: 10,
        cells: 5,
    });
    for n in [2u64, 3, 1] {
        let want = meter.charge(n as usize);
        let got = rb::charge(&mut r, b, n, 7).expect("in memory");
        assert_eq!(got, want, "charge {n}");
        assert_eq!(r.counts().cells, meter.counts().cells, "after charge {n}");
    }
    assert_eq!(r.trap(), Some((TrapKind::Cells, bench_lir::SiteId(7))));
}

#[test]
fn a_charge_inside_an_open_hold_adds_to_the_held_count_and_settle_charges_it() {
    let mut r = region(5);
    let b = r.run_block();
    r.write_u32(b + rb::HELD, 0);
    assert_eq!(rb::charge(&mut r, b, 4, 1), Some(Ok(())));
    assert_eq!(
        rb::charge(&mut r, b, 4, 1),
        Some(Ok(())),
        "held, not charged: no trap yet"
    );
    assert_eq!(r.read_u32(b + rb::HELD), 8);
    assert_eq!(r.counts().cells, 0, "nothing counted while the hold is open");
    assert_eq!(rb::settle(&mut r, b, 2), Some(Err(TrapKind::Cells)));
    assert_eq!(r.counts().cells, 8, "the trapping charge is counted");
    assert_eq!(r.read_u32(b + rb::HELD) as i32, -1, "the hold is closed");
    assert_eq!(r.trap(), Some((TrapKind::Cells, bench_lir::SiteId(2))));
}

#[test]
fn reserve_traps_without_counting_and_fits_only_looks() {
    let mut r = region(5);
    let b = r.run_block();
    assert_eq!(rb::fits(&r, b, 5), Some(true));
    assert_eq!(rb::fits(&r, b, 6), Some(false));
    assert_eq!(r.trap(), None, "fits records nothing");
    assert_eq!(rb::reserve(&mut r, b, 5, 3), Some(Ok(())));
    assert_eq!(rb::reserve(&mut r, b, 6, 3), Some(Err(TrapKind::Cells)));
    assert_eq!(r.counts().cells, 0);
    assert_eq!(r.trap(), Some((TrapKind::Cells, bench_lir::SiteId(3))));
}

#[test]
fn a_trap_record_holds_the_kind_and_the_site() {
    let mut r = region(5);
    let b = r.run_block();
    assert_eq!(rb::record_trap(&mut r, b, Some(TrapKind::Index), 9), Some(()));
    assert_eq!(r.trap(), Some((TrapKind::Index, bench_lir::SiteId(9))));
    // No kind (an internal error behind a bridged call) records code 0, which names no trap.
    assert_eq!(rb::record_trap(&mut r, b, None, 4), Some(()));
    assert_eq!(r.read_u32(b + rb::TRAP_KIND), 0);
    assert_eq!(r.read_u32(b + rb::TRAP_SITE), 4);
}

#[test]
fn an_address_outside_memory_is_none_not_a_panic() {
    let mut r = region(5);
    assert_eq!(rb::charge(&mut r, u32::MAX - 4, 1, 0), None);
    assert_eq!(rb::fits(&r, u32::MAX - 4, 1), None);
}
