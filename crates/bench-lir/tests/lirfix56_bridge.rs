#![allow(unsafe_code)] // a counting allocator: every method forwards to `System`

//! lirfix56 (wQpjnW): a throw out of compiled code with a bridged call open never returns into
//! `Bridge::run`, so whatever its frame owns is leaked. Here the throw is a panic out of the
//! memory (a store while the primitive charges, or the `alloc` of the result), and a counting
//! allocator tells what the frame owned: an abandoned frame that owns nothing frees nothing while
//! the panic unwinds it, so the live allocation count is the same where the panic starts and
//! after it was caught (the bridge's own buffers are freed at its next call or when it drops).

use bench_check::check_source;
use bench_lir::Machine;
use bench_lir::bridge::Bridge;
use bench_lir::codec::{Codec, CodecMem};
use bench_lir::lir::Mem;
use bench_lir::region::RUN_BLOCK_AT;
use bench_rt::{Budget, Val};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

thread_local! {
    static LIVE: Cell<isize> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: every method forwards to `System`; the counter is a plain thread-local cell.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        LIVE.with(|c| c.set(c.get() + 1));
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.with(|c| c.set(c.get() - 1));
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static A: Counting = Counting;

fn live() -> isize {
    LIVE.with(Cell::get)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    /// The primitive's charge writes the run block: a memory access of the module throws.
    Store,
    /// The result's blocks are allocated: the module's `rt_alloc` throws.
    Alloc,
}

/// A machine as a codec memory that throws at one kind of access, after noting how much was live.
struct Throws<'a, 'p> {
    m: &'a mut Machine<'p>,
    at: At,
    at_throw: &'a Cell<isize>,
}

impl Throws<'_, '_> {
    fn throw(&self) -> ! {
        self.at_throw.set(live());
        // No payload that allocates, no hook that prints: only the unwind.
        resume_unwind(Box::new(()))
    }
}

impl CodecMem for Throws<'_, '_> {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        self.m.load(mem, addr)
    }
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        if self.at == At::Store {
            self.throw();
        }
        self.m.store(mem, addr, bits)
    }
    fn alloc(&mut self, size: u32) -> Option<u32> {
        if self.at == At::Alloc {
            self.throw();
        }
        self.m.alloc(size)
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.m.read_bytes(addr, len)
    }
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.m.write_bytes(addr, bytes)
    }
}

fn abandoned(at: At) {
    let src = "bench 1\nfn f(s: String) -> String { return s.repeat(3) }\n";
    let c = check_source(src);
    assert!(c.ok());
    let ir = bench_ir::lower(&c, &["f"]).expect("lowers");
    let lir = bench_lir::lower::lower(&ir, &["f"]).expect("compiles");
    let (prim, entry) = lir
        .prims
        .iter()
        .enumerate()
        .find(|(_, e)| e.name == "String.repeat")
        .or_else(|| lir.prims.iter().enumerate().find(|(_, e)| e.name.contains("repeat")))
        .expect("repeat is bridged");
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
    let args = m.region_mut().chunk(256).expect("chunk");
    let result = args + 128;
    for (v, (ty, off)) in [Val::str("ab "), Val::Int(3)].iter().zip(&entry.args) {
        codec.write(&mut m, *ty, v, args + off).expect("argument written");
    }

    let at_throw = Cell::new(-1);
    let before = live();
    let r = catch_unwind(AssertUnwindSafe(|| {
        let mut mem = Throws {
            m: &mut m,
            at,
            at_throw: &at_throw,
        };
        bridge.call(&mut mem, RUN_BLOCK_AT, prim as u32, 0, args, result)
    }));
    assert!(r.is_err(), "{at:?}: the call did not throw");
    let after = live();
    assert!(
        at_throw.get() > before,
        "{at:?}: the call owned nothing at all while it ran"
    );
    assert_eq!(
        after,
        at_throw.get(),
        "{at:?}: the abandoned frame owned {} allocation(s) that a throw leaks",
        at_throw.get() - after
    );

    // The bridge is usable after the throw, and its next call reuses what the abandoned one left.
    let status = bridge.call(&mut m, RUN_BLOCK_AT, prim as u32, 0, args, result);
    assert_eq!(status, 0, "{at:?}: the next call");
}

#[test]
fn a_throw_during_a_bridged_primitive_leaves_nothing_owned_by_the_frame() {
    bench_lir::lower::force_bridge(true);
    abandoned(At::Store);
}

#[test]
fn a_throw_while_the_result_is_allocated_leaves_nothing_owned_by_the_frame() {
    bench_lir::lower::force_bridge(true);
    abandoned(At::Alloc);
}
