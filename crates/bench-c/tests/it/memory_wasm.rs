//! The `memory` trap replays on the compiled wasm engine as it does on the interpreter and C
//! (leaf `ZWGj0K`): a per-run region meter in bench-wasm (`MemMeter`), which the `Compiler` sets
//! (`set_memory_limit`), makes wasmi refuse a chunk where the interpreter's region refuses it, so
//! the trap's record, counts and memory hash agree. The limits, per Program: one byte under its
//! real need (the run traps), exactly at it (the run ends) and memory.rs's small fixed limit.
//!
//! V8 (the page's engine) is held to the interpreter's end, trap, counts and value, not its hash, by
//! `crates/bench-wasm-check/tests/memory.test.mjs`.
//!
//! The C leg is this file's `parity`, which holds the interpreter and C to each other at every
//! limit. The memory hash is read from wasmi's linear memory through the `Spy` backend below: it
//! records where the module's run block landed and copies the run's memory at the `run_free` that
//! follows the metering — the engine opens a run with a `run_free` before any chunk is asked for
//! (the meter is not set then, so the Spy stays quiet) and closes it with one after it has read
//! its result and before the run's chunks go back, so the copy is the run's memory as the run left
//! it. The hash covers the bytes from the run block, the interpreter's hash covers them from the
//! null guard, which is the run block's address: the same span of memory, engine to engine.

use crate::harness::{Case, End, interpret, parity};
use crate::memory::{B, LIMIT, LIST, STRING, span_of};
use crate::run_common::{checked, lowered};
use bench_lir::region::NULL_GUARD;
use bench_lir::run_block as rb;
use bench_rt::{Outcome, RunError, TrapKind, Val};
use bench_wasm::engine::{Backend, Compiler, Used};
use bench_wasmi::{Limits, WasmiBackend};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn fnv(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// A backend over a wasmi backend that records where the module's run block landed (from
/// `instantiate`) and copies the run's memory at each `run_free`: `want` bytes past the run block
/// into `got`, the test's window.
struct Spy {
    inner: WasmiBackend,
    block: Cell<u32>,
    want: Rc<Cell<u32>>,
    got: Rc<RefCell<Vec<u8>>>,
    /// Set by `set_run_memory`: a run's metering began, so its `run_free` closes the run.
    armed: Cell<bool>,
}

impl Backend for Spy {
    fn instantiate(&mut self, bytes: &[u8], block: u32) -> Result<u32, i32> {
        self.block.set(block);
        self.inner.instantiate(bytes, block)
    }
    fn release(&mut self, first: u32, n: u32) {
        self.inner.release(first, n)
    }
    fn state_alloc(&mut self, bytes: u32) -> Option<u32> {
        self.inner.state_alloc(bytes)
    }
    fn state_free(&mut self, addr: u32) {
        self.inner.state_free(addr)
    }
    fn run_free(&mut self) {
        let want = self.want.get();
        if self.armed.replace(false) && want > 0 && self.block.get() != 0 {
            match self.inner.read_bytes(self.block.get(), want) {
                Some(bytes) => *self.got.borrow_mut() = bytes,
                None => panic!("the run's memory does not cover its {} bytes past the run block", want),
            }
        }
        self.inner.run_free()
    }
    fn run_chunk(&mut self, min: u32) -> Option<u32> {
        self.inner.run_chunk(min)
    }
    fn set_run_memory(&mut self, data_end: u32, limit: u32) {
        self.armed.set(true);
        self.inner.set_run_memory(data_end, limit)
    }
    fn call_entry(&mut self, slot: u32, args: u32, result: u32) -> Option<i32> {
        self.inner.call_entry(slot, args, result)
    }
    fn call_alloc(&mut self, slot: u32, size: u32) -> u32 {
        self.inner.call_alloc(slot, size)
    }
    fn call_drop(&mut self, slot: u32, address: u32, heap: u32) {
        self.inner.call_drop(slot, address, heap)
    }
    fn load(&self, mem: bench_lir::Mem, addr: u32) -> Option<u64> {
        self.inner.load(mem, addr)
    }
    fn store(&mut self, mem: bench_lir::Mem, addr: u32, bits: u64) -> Option<()> {
        self.inner.store(mem, addr, bits)
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.inner.read_bytes(addr, len)
    }
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.inner.write_bytes(addr, bytes)
    }
}

/// One run's record: how it ended, the trap's kind and site, the counts, the value and the
/// memory hash over the run's memory from its run block.
struct Record {
    end: End,
    trap: Option<(u32, (usize, usize))>,
    counts: (u64, u64, u32),
    value: Option<u64>,
    hash: u64,
}

/// One run of `src`'s `main` on wasmi under `limit`, through a `Compiler` holding the memory
/// limit.
fn wasmi_run(c: &bench_check::Checked, p: &bench_ir::Program, limit: u32, window: u32) -> Record {
    let got: Rc<RefCell<Vec<u8>>> = Rc::new(RefCell::new(Vec::new()));
    let want = Rc::new(Cell::new(window));
    let mut k = Compiler::new(Box::new(Spy {
        inner: WasmiBackend::new(Limits::default()),
        block: Cell::new(0),
        want: Rc::clone(&want),
        got: Rc::clone(&got),
        armed: Cell::new(false),
    }));
    k.set_memory_limit(Some(limit));
    let ran = k.run(c, p, "main", vec![], B);
    assert_eq!(ran.used, Used::Compiled, "the run ran compiled at limit {limit}");
    let bytes = got.borrow().clone();
    assert_eq!(bytes.len(), window as usize, "the window came back at limit {limit}");
    let hash = fnv(&bytes);
    let counts = ran.execution.counts;
    let (end, trap, value) = match &ran.execution.result {
        Err(RunError::Trap(t)) => (
            End::Trap,
            Some((rb::trap_code(t.kind), (t.span.start, t.span.end))),
            None,
        ),
        Ok(Outcome::Value(v)) => {
            let Val::Int(n) = *v else {
                panic!("the Program returns an int, not {v:?}")
            };
            (End::Value, None, Some(n as u64))
        }
        other => panic!("the run ended {other:?}"),
    };
    Record {
        end,
        trap,
        counts: (counts.steps, counts.cells, counts.depth),
        value,
        hash,
    }
}

fn check(src: &str, needle: &str) {
    let c = checked(src);
    let p = lowered(&c, "main").expect("lowers");
    let lir = bench_lir::lower::lower(&p, &["main"]).expect("compiles");
    let fid = p.entries.iter().find(|(n, _)| n == "main").expect("main").1;
    let abi = bench_lir::lower::entry_abi(&p, fid).expect("abi");
    let area = Some((abi.args_size.next_multiple_of(16), abi.result_size));
    // The Program's real need: the memory its whole run uses, from the interpreter's run with room.
    let mut free = Case::new("entry$main", &[], B);
    free.entry = area;
    free.limit = crate::harness::LIMIT;
    let roomy = interpret(&lir, &free);
    assert_eq!(roomy.end, End::Value, "{needle}: the Program runs to the end with room");
    let need = roomy.mem_len;
    let (from, to) = span_of(&format!("bench 1\n{src}"), needle);

    for limit in [need - 1, need, LIMIT] {
        let mut case = Case::new("entry$main", &[], B);
        case.entry = area;
        case.limit = limit;
        // The interpreter's run at this limit, and `parity`, which holds C to the interpreter.
        let want = interpret(&lir, &case);
        parity(&lir, std::slice::from_ref(&case), &["-O0"], true);
        let Record {
            end,
            trap,
            counts,
            value,
            hash,
        } = wasmi_run(&c, &p, limit, want.mem_len - NULL_GUARD);
        let ctx = format!("{needle} at limit {limit}");
        match &want.end {
            End::Trap => {
                let (code, site) = want.trap.expect("the interpreter's trap record");
                let at = &lir.sites[site as usize].at;
                let site_range = (at.range.start, at.range.end);
                // The fixed limit traps at the growing operation itself, as memory.rs holds the
                // interpreter and C to; a limit one byte under the run's need can trap at the
                // program's last allocation instead (the string's `s.chars` view), so the needle
                // is anchored only at the fixed limit and the rest compares wasmi to the
                // interpreter's own site.
                if limit == LIMIT {
                    assert_eq!(site_range, (from, to), "{ctx}: the interpreter's trap is at the site");
                }
                assert_eq!(
                    (end, trap),
                    (End::Trap, Some((code, site_range))),
                    "{ctx}: wasmi traps `memory` at the interpreter's site"
                );
                assert_eq!(rb::trap_kind(code), Some(TrapKind::Memory), "{ctx}: the kind");
            }
            End::Value => {
                assert_eq!(end, End::Value, "{ctx}: the run fits its limit on wasmi too");
                assert_eq!(trap, None, "{ctx}: no trap");
                // The entry wrapper carries the result in the result area, so the interpreter's
                // run holds it as bytes, not as a returned value (as `parity` compares it).
                let mut area = [0u8; 8];
                area[..want.bytes.len().min(8)].copy_from_slice(&want.bytes);
                assert_eq!(value, Some(u64::from_le_bytes(area)), "{ctx}: the value");
            }
            other => panic!("{ctx}: unexpected {other:?}"),
        }
        assert_eq!(counts, want.counts, "{ctx}: the counts");
        assert_eq!(hash, want.hash, "{ctx}: the memory hash");
    }
}

#[test]
fn a_list_that_outgrows_a_memory_limit_traps_memory_at_the_same_point_on_wasmi_as_on_the_interpreter_and_c() {
    check(LIST, "xs.push(i)");
}

#[test]
fn a_string_that_outgrows_a_memory_limit_traps_memory_at_the_same_point_on_wasmi_as_on_the_interpreter_and_c() {
    check(STRING, "s + \"abcdefgh\"");
}
