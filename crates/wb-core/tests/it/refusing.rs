//! A compiled-code engine natively: a backend whose instantiator refuses, counting how often the engine asked. Enough to
//! show that a run's hooks reached the compiled engine, which then fell back along the chain with the same record
//! (natively there is no table to call through; the real engine runs in bench-wasm-check's node tests).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use bench_wasm::engine::{Backend, Compiler};

struct Refusing(Rc<Cell<u32>>);

impl Backend for Refusing {
    fn instantiate(&mut self, _bytes: &[u8], _block: u32) -> Result<u32, i32> {
        self.0.set(self.0.get() + 1);
        // -2: the core lacks an import the module needs, which the compiler remembers
        Err(-2)
    }
    fn release(&mut self, _first: u32, _n: u32) {}
    fn state_alloc(&mut self, _bytes: u32) -> Option<u32> {
        Some(16)
    }
    fn state_free(&mut self, _addr: u32) {}
    fn run_free(&mut self) {}
    fn run_chunk(&mut self, _min: u32) -> Option<u32> {
        None
    }
    fn call_entry(&mut self, _slot: u32, _args: u32, _result: u32) -> Option<i32> {
        None
    }
    fn call_alloc(&mut self, _slot: u32, _size: u32) -> u32 {
        0
    }
    fn call_drop(&mut self, _slot: u32, _address: u32, _heap: u32) {}
    fn load(&self, _mem: bench_lir::Mem, _addr: u32) -> Option<u64> {
        None
    }
    fn store(&mut self, _mem: bench_lir::Mem, _addr: u32, _bits: u64) -> Option<()> {
        Some(())
    }
    fn read_bytes(&self, _addr: u32, _len: u32) -> Option<Vec<u8>> {
        None
    }
    fn write_bytes(&mut self, _addr: u32, _bytes: &[u8]) -> Option<()> {
        Some(())
    }
}

/// A leaked compiler over the refusing backend (a run borrows it for `'static`, as the page's leaked `RUNNER`), and the
/// count of how often it was asked to instantiate.
pub fn refusing() -> (&'static RefCell<Compiler>, Rc<Cell<u32>>) {
    let asked = Rc::new(Cell::new(0));
    let compiler = Box::leak(Box::new(RefCell::new(Compiler::new(Box::new(Refusing(asked.clone()))))));
    (compiler, asked)
}
