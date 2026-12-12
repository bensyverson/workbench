//! Review probes (revA84): arena edges seen through the backend, and instance growth.

use bench_wasm::engine::Backend;
use bench_wasmi::{Limits, WasmiBackend};

fn small(memory_bytes: u64) -> WasmiBackend {
    WasmiBackend::new(Limits {
        memory_bytes,
        ..Limits::default()
    })
}

#[test]
fn exact_fit_at_the_limit_is_served_and_one_unit_more_is_refused() {
    let mut b = small(64 << 20);
    // The arena starts at 16 (the interpreter's null guard) and a run chunk is at least
    // MIN_CHUNK, as the interpreter's region floors every chunk, so the room from the arena's
    // start to the limit is 64 MiB - 16.
    let all = (64u32 << 20) - 16;
    assert!(b.run_chunk(all + 1).is_none(), "one byte over rounds to 16 over");
    let a = b.run_chunk(all).expect("exact fit");
    assert_eq!(a, 16);
    assert_eq!(b.read_bytes(a + all - 4, 4), Some(vec![0; 4]));
    assert!(b.run_chunk(1).is_none());
    b.run_free();
    assert_eq!(b.run_chunk(all), Some(16), "and again after the free");
}

#[test]
fn a_random_mixed_run_hands_out_zeroed_disjoint_memory_through_the_backend() {
    let mut b = small(8 << 20);
    let mut live: Vec<(u32, u32, u8)> = Vec::new();
    let mut s = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    for round in 0..3000u32 {
        if live.is_empty() || next() % 3 != 0 {
            let len = (next() % 200_000) as u32 + 1;
            let state = next() % 2 == 0;
            let got = if state { b.state_alloc(len) } else { b.run_chunk(len) };
            if let Some(a) = got {
                // run chunks are at least the request; the whole rounded range must be zero
                let want = len.next_multiple_of(16);
                assert_eq!(b.read_bytes(a, want), Some(vec![0; want as usize]), "round {round}");
                let tag = (round % 250) as u8 + 1;
                b.write_bytes(a, &vec![tag; want as usize]).unwrap();
                live.push((a, want, tag));
            }
        } else {
            let i = (next() % live.len() as u64) as usize;
            let (a, want, tag) = live.swap_remove(i);
            assert_eq!(
                b.read_bytes(a, want),
                Some(vec![tag; want as usize]),
                "a neighbor's write reached this chunk"
            );
            // Frees by address only reach state chunks; the run ones go with run_free below.
            b.state_free(a);
        }
    }
}
