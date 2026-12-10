#![allow(unsafe_code)] // a counting allocator: every method forwards to `System`

//! UGO1tU: a bridged call's fixed cost. The codec reads an argument's block in one access, not a
//! load per word; each table entry's layouts are made once (in `Bridge::new`), not per call; and a
//! call allocates only what its values need. Counted through a memory that counts its accesses and
//! an allocator that counts allocations; the values still agree with bench-eval in
//! `lower_bridge.rs` and the codec tests.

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

/// A machine as a codec memory that counts each access (a load, a store, a byte read or write).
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
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.note();
        self.m.write_bytes(addr, bytes)
    }
}

/// One bridged call of the first primitive named `prim` in `src`'s entry `f`, on `args`: the
/// memory accesses the bridge made reading them (writing the result excluded: the result's own
/// stores are counted apart), the allocations of a second call (the first sizes its buffers), and
/// the result.
fn call(src: &str, prim: &str, args: &[Val]) -> (u32, u64) {
    let c = check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    let ir = bench_ir::lower(&c, &["f"]).expect("lowers");
    let lir = bench_lir::lower::lower(&ir, &["f"]).expect("compiles");
    let (i, entry) = lir
        .prims
        .iter()
        .enumerate()
        .find(|(_, e)| e.name == prim)
        .unwrap_or_else(|| panic!("{prim} is bridged: {:?}", lir.prims));
    let bridge = Bridge::new(&ir, &lir);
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
    let result = at + 512;
    let place = at + 1024;
    for (v, (ty, off)) in args.iter().zip(&entry.args) {
        codec.write(&mut m, *ty, v, place + off).expect("argument written");
    }
    let accesses = Cell::new(0);
    let mut last = (0, 0);
    for _ in 0..2 {
        accesses.set(0);
        let before = allocs();
        let mut mem = Counted {
            m: &mut m,
            accesses: &accesses,
        };
        let status = bridge.call(&mut mem, RUN_BLOCK_AT, i as u32, 0, place, result);
        assert_eq!(status, 0, "{prim}");
        last = (accesses.get(), allocs() - before);
    }
    last
}

#[test]
fn a_string_call_reads_each_argument_in_a_few_accesses() {
    bench_lir::lower::force_bridge(true);
    let (accesses, _) = call(
        "fn f(s: String, p: String) -> bool { return s.endsWith(p) }",
        "endsWith",
        &[Val::str("hello world"), Val::str("hello")],
    );
    // The argument area once, each string's block in one read (a default read is two accesses),
    // the result's one store.
    assert!(accesses <= 6, "{accesses} accesses");
}

#[test]
fn a_list_of_strings_is_read_a_block_at_a_time() {
    bench_lir::lower::force_bridge(true);
    let xs: Vec<Val> = (0..100).map(|i| Val::str(&format!("item {i}"))).collect();
    let (accesses, _) = call(
        "fn f(xs: [String]) -> String { return xs.join(\",\") }",
        "join",
        &[Val::list(xs), Val::str(",")],
    );
    // The args area, the list's block, each string's block (two accesses by default), the
    // result's string (its stores).
    assert!(accesses <= 100 * 2 + 20, "{accesses} accesses");
}

#[test]
fn a_list_of_plain_items_is_read_in_a_constant_number_of_accesses() {
    bench_lir::lower::force_bridge(true);
    let xs: Vec<Val> = (0..1000).map(Val::Int).collect();
    let (accesses, _) = call("fn f(xs: [int]) -> int? { return xs.min() }", "min", &[Val::list(xs)]);
    assert!(accesses <= 12, "{accesses} accesses");
}

#[test]
fn a_call_allocates_only_what_its_values_need() {
    bench_lir::lower::force_bridge(true);
    let (_, allocs) = call(
        "fn f(s: String, p: String) -> bool { return s.endsWith(p) }",
        "endsWith",
        &[Val::str("hello world"), Val::str("hello")],
    );
    // Two strings (a buffer and an `Rc` each), the argument area's buffer, and slack; the layouts
    // and their memo tables are no longer made per call.
    assert!(allocs <= 5, "{allocs} allocations");
}

#[test]
fn a_call_that_traps_leaves_nothing_held() {
    bench_lir::lower::force_bridge(true);
    let src = "bench 1\nfn f(s: String, n: int) -> String { return s.repeat(n) }\n";
    let c = check_source(src);
    assert!(c.ok());
    let ir = bench_ir::lower(&c, &["f"]).expect("lowers");
    let lir = bench_lir::lower::lower(&ir, &["f"]).expect("compiles");
    let (i, entry) = lir
        .prims
        .iter()
        .enumerate()
        .find(|(_, e)| e.name.contains("repeat"))
        .expect("bridged");
    let bridge = Bridge::new(&ir, &lir);
    let mut m = Machine::new(&lir);
    m.begin(Budget {
        steps: 1_000_000,
        depth: 50,
        cells: 10,
    });
    let codec = Codec {
        types: &ir.types,
        params: &ir.params,
    };
    let at = m.region_mut().chunk(4096).expect("chunk");
    for (v, (ty, off)) in [Val::str("abc"), Val::Int(100)].iter().zip(&entry.args) {
        codec.write(&mut m, *ty, v, at + 1024 + off).expect("written");
    }
    let status = bridge.call(&mut m, RUN_BLOCK_AT, i as u32, 0, at + 1024, at + 512);
    assert_eq!(status, 2, "the cells trap");
    assert_eq!(bridge.held(), 0);
}
