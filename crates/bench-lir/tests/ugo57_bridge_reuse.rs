#![allow(unsafe_code)] // a counting allocator: every method forwards to `System`

//! UGO1tU, second half: a bridged call reuses what it can. The strings of one call are filled
//! again by the next (a warm call allocates nothing), a constant string argument is read once
//! (the memory behind it is the constants image, which a run never writes), and a load or store
//! copies a fixed width instead of calling `memcpy` with a length. Counted through a memory that
//! counts accesses and an allocator that counts allocations; the values agree with bench-eval in
//! `lower_bridge.rs`, `bridge_cost57.rs` and the real-wasm test `ugo57.test.mjs`.

use bench_check::check_source;
use bench_lir::Machine;
use bench_lir::bridge::Bridge;
use bench_lir::codec::{Codec, CodecMem};
use bench_lir::lir::Mem;
use bench_lir::region::RUN_BLOCK_AT;
use bench_rt::{Budget, Val};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: every method forwards to `System`; the counter is a plain thread-local cell.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.with(|c| c.set(c.get() + 1));
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static A: Counting = Counting;

fn allocs() -> u64 {
    ALLOCS.with(Cell::get)
}

/// A machine as a codec memory that counts each access.
struct Counted<'a, 'p> {
    m: &'a mut Machine<'p>,
    accesses: &'a Cell<u32>,
}

impl Counted<'_, '_> {
    fn note(&self) {
        self.accesses.set(self.accesses.get() + 1);
    }
}

impl CodecMem for Counted<'_, '_> {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        self.note();
        self.m.load(mem, addr)
    }
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        self.note();
        self.m.store(mem, addr, bits)
    }
    fn alloc(&mut self, size: u32) -> Option<u32> {
        self.m.alloc(size)
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.note();
        self.m.read_bytes(addr, len)
    }
    fn with_bytes(&self, addr: u32, len: u32, f: &mut dyn FnMut(&[u8])) -> Option<()> {
        self.note();
        self.m.with_bytes(addr, len, f)
    }
    fn with_block(&self, at: u32, items_at: u32, unit: u32, f: &mut dyn FnMut(u32, &[u8])) -> Option<()> {
        self.note();
        self.m.with_block(at, items_at, unit, f)
    }
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.note();
        self.m.write_bytes(addr, bytes)
    }
}

const SRC: &str = "bench 1\nfn f(s: String, p: String) -> bool { return s.endsWith(p) }\n";

/// What one run of `calls` bridged `endsWith` calls on `s` and `p` cost: per call, the memory
/// accesses and allocations, and the result each call wrote. The args are written inside a chunk
/// whose range is given to the bridge as its image when `image` is set.
fn run(s: &str, p: &str, calls: usize, image: bool) -> Vec<(u32, u64, bool)> {
    let c = check_source(SRC);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let ir = bench_ir::lower(&c, &["f"]).expect("lowers");
    let lir = bench_lir::lower::lower(&ir, &["f"]).expect("compiles");
    let (i, entry) = lir
        .prims
        .iter()
        .enumerate()
        .find(|(_, e)| e.name == "endsWith")
        .expect("bridged");
    let mut bridge = Bridge::new(&ir, &lir);
    let mut m = Machine::new(&lir);
    m.begin(Budget {
        steps: 1_000_000,
        depth: 50,
        cells: 1_000_000,
    });
    let codec = Codec {
        types: &ir.types,
        params: &ir.params,
    };
    let at = m.region_mut().chunk(4096).expect("chunk");
    let (result, place) = (at + 512, at + 1024);
    for (v, (ty, off)) in [Val::str(s), Val::str(p)].iter().zip(&entry.args) {
        codec.write(&mut m, *ty, v, place + off).expect("argument written");
    }
    if image {
        // The strings' blocks are allocated after the args, from the run's heap: a range that
        // holds all of them stands in for the constants image (the test never writes there).
        bridge = bridge.with_image(0, u32::MAX);
    }
    let accesses = Cell::new(0);
    let mut out = Vec::new();
    for _ in 0..calls {
        accesses.set(0);
        let before = allocs();
        let mut mem = Counted {
            m: &mut m,
            accesses: &accesses,
        };
        assert_eq!(bridge.call(&mut mem, RUN_BLOCK_AT, i as u32, 0, place, result), 0);
        let used = (accesses.get(), allocs() - before);
        let bits = m.load(Mem::I8U, result).expect("result");
        out.push((used.0, used.1, bits == 1));
    }
    out
}

#[test]
fn a_warm_string_call_allocates_nothing() {
    bench_lir::lower::force_bridge(true);
    for (s, p, want) in [
        ("hello world", "world", true),
        ("hello", "world", false),
        ("", "", true),
    ] {
        let runs = run(s, p, 4, false);
        assert!(runs.iter().all(|r| r.2 == want), "{s:?} {p:?}: {runs:?}");
        // The first call fills the pool; every one after reads into what it kept.
        for (n, r) in runs.iter().enumerate().skip(1) {
            assert_eq!(r.1, 0, "call {n} of {s:?}.endsWith({p:?}) allocated {} times", r.1);
        }
    }
}

#[test]
fn a_string_too_long_to_keep_is_still_read_whole() {
    bench_lir::lower::force_bridge(true);
    let long = "z".repeat(10_000);
    let runs = run(&format!("tail{long}"), &long, 3, false);
    assert!(runs.iter().all(|r| r.2), "{runs:?}");
}

#[test]
fn a_string_in_the_fixed_range_is_read_once() {
    bench_lir::lower::force_bridge(true);
    let plain = run("hello world", "world", 3, false);
    let fixed = run("hello world", "world", 3, true);
    assert!(fixed.iter().all(|r| r.2) && plain.iter().all(|r| r.2));
    // The first call reads both strings (and remembers them); the next two touch only the args
    // area and the result.
    assert_eq!(fixed[0].0, plain[0].0, "the first read is the same");
    assert!(fixed[1].0 < plain[1].0, "{fixed:?} against {plain:?}");
    assert!(fixed[2].0 <= 2, "{fixed:?}");
    assert_eq!(fixed[2].1, 0, "nothing allocated once remembered");
}

#[test]
fn a_load_and_a_store_round_trip_every_width() {
    bench_lir::lower::force_bridge(true);
    let bits = [
        0u64,
        1,
        0x7f,
        0x80,
        0xff,
        0x7fff,
        0x8000,
        0xffff,
        0x8000_0000,
        0xdead_beef,
        u64::MAX,
        0x0123_4567_89ab_cdef,
    ];
    let mems = [
        Mem::I8S,
        Mem::I8U,
        Mem::I16S,
        Mem::I16U,
        Mem::I32,
        Mem::I64,
        Mem::F32,
        Mem::F64,
    ];
    for mem in mems {
        for b in bits {
            let mut buf = vec![0u8; mem.bytes() as usize];
            mem.encode(b, &mut buf);
            assert_eq!(buf, b.to_le_bytes()[..mem.bytes() as usize], "{mem:?} {b:#x}");
            let want = match mem {
                Mem::I8S => b as u8 as i8 as i32 as u32 as u64,
                Mem::I16S => b as u16 as i16 as i32 as u32 as u64,
                Mem::I8U => b & 0xff,
                Mem::I16U => b & 0xffff,
                Mem::I32 | Mem::F32 => b & 0xffff_ffff,
                Mem::I64 | Mem::F64 => b,
            };
            assert_eq!(mem.decode(&buf), want, "{mem:?} {b:#x}");
        }
    }
}
