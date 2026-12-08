//! The module cache keys on a program's shape (`bench_ir::print_shape`), not on its spans or its
//! params' build-time values: a param's literal edited (a slider's preview) finds the module made
//! before, and the tables a run reads are the edited program's, so a trap is reported at the
//! current text's span and a param reads its current build-time value. A backend over a plain
//! memory stands in for the core: its "compiled code" traps at a site the test names, which is
//! all a span needs.

use bench_lir::Mem;
use bench_lir::run_block as rb;
use bench_rt::{Budget, RunError, TrapKind, Val};
use bench_wasm::engine::{Backend, Compiler, Used};
use std::cell::Cell;
use std::rc::Rc;

/// A core's memory and table in a `Vec`: modules instantiate (nothing runs), and a call of an
/// entry "traps" with the kind and site in `trap`, written into the module's run block.
pub(crate) struct Plain {
    pub(crate) mem: Vec<u8>,
    pub(crate) next: u32,
    pub(crate) block: u32,
    pub(crate) trap: Rc<Cell<(u32, u32)>>,
    pub(crate) instantiated: Rc<Cell<u32>>,
}

impl Plain {
    fn chunk(&mut self, n: u32) -> Option<u32> {
        let at = self.next.next_multiple_of(16);
        self.next = at + n.max(16);
        (self.next as usize <= self.mem.len()).then_some(at)
    }
}

impl Backend for Plain {
    fn instantiate(&mut self, _: &[u8], block: u32) -> Result<u32, i32> {
        self.block = block;
        self.instantiated.set(self.instantiated.get() + 1);
        Ok(1)
    }
    fn release(&mut self, _: u32, _: u32) {}
    fn state_alloc(&mut self, bytes: u32) -> Option<u32> {
        self.chunk(bytes)
    }
    fn state_free(&mut self, _: u32) {}
    fn run_free(&mut self) {}
    fn run_chunk(&mut self, min: u32) -> Option<u32> {
        self.chunk(min)
    }
    fn call_entry(&mut self, _: u32, _: u32, _: u32) -> Option<i32> {
        let (kind, site) = self.trap.get();
        self.store(Mem::I32, self.block + rb::TRAP_KIND, u64::from(kind))?;
        self.store(Mem::I32, self.block + rb::TRAP_SITE, u64::from(site))?;
        Some(rb::STATUS_TRAPPED)
    }
    fn call_alloc(&mut self, _: u32, size: u32) -> u32 {
        self.chunk(size).unwrap_or(0)
    }
    fn call_drop(&mut self, _: u32, _: u32, _: u32) {}
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        let n = mem.bytes() as usize;
        let b = self.mem.get(addr as usize..addr as usize + n)?;
        let mut w = [0u8; 8];
        w[..n].copy_from_slice(b);
        Some(u64::from_le_bytes(w))
    }
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        let n = mem.bytes() as usize;
        self.mem
            .get_mut(addr as usize..addr as usize + n)?
            .copy_from_slice(&bits.to_le_bytes()[..n]);
        Some(())
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.mem.get(addr as usize..(addr + len) as usize).map(<[u8]>::to_vec)
    }
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.mem
            .get_mut(addr as usize..addr as usize + bytes.len())?
            .copy_from_slice(bytes);
        Some(())
    }
}

/// A function that indexes a list (it can trap) after a param whose literal the test edits.
fn source(boost: &str) -> String {
    format!(
        "bench 1\nlet boost = param({boost}, in: 0...10000)\n\
         fn pick(i: int) -> int {{\n  let xs = [1, 2, 3]\n  return xs[i] + boost.value\n}}\n"
    )
}

struct Lowered {
    c: bench_check::Checked,
    ir: bench_ir::Program,
}

fn lowered(boost: &str) -> Lowered {
    let c = bench_check::check_source(&source(boost));
    assert!(c.ok(), "{:?}", c.diagnostics);
    let ir = bench_ir::lower(&c, &["pick"]).expect("lowers");
    Lowered { c, ir }
}

/// The span of the index trap a fresh lowering of `l` reports, and that site's id.
fn index_site(l: &Lowered) -> (u32, bench_ir::SrcSpan) {
    let lir = bench_lir::lower::lower(&l.ir, &["pick"]).expect("lowers");
    let i = lir
        .sites
        .iter()
        .position(|s| s.kinds == [TrapKind::Index])
        .expect("an index site");
    (i as u32, lir.sites[i].at)
}

fn trap_span(k: &mut Compiler, l: &Lowered) -> (bench_check::FileId, wb_base::Span) {
    let ran = k.run(&l.c, &l.ir, "pick", vec![Val::Int(7)], Budget::default());
    assert_eq!(ran.used, Used::Compiled);
    match ran.execution.result {
        Err(RunError::Trap(t)) => (t.file, t.span),
        other => panic!("not a trap: {other:?}"),
    }
}

#[test]
fn a_params_literal_edited_hits_the_cache_and_traps_at_the_current_span() {
    let trap = Rc::new(Cell::new((0, 0)));
    let instantiated = Rc::new(Cell::new(0));
    let mut k = Compiler::new(Box::new(Plain {
        mem: vec![0; 1 << 20],
        next: 64,
        block: 0,
        trap: trap.clone(),
        instantiated: instantiated.clone(),
    }));
    let (a, b) = (lowered("10"), lowered("1000"));
    let ((site_a, at_a), (site_b, at_b)) = (index_site(&a), index_site(&b));
    assert_eq!(site_a, site_b, "one shape, one site table");
    assert_ne!(at_a, at_b, "the edit moved the trap's span");
    trap.set((rb::trap_code(TrapKind::Index), site_a));
    assert_eq!(trap_span(&mut k, &a), (at_a.file, at_a.range));
    assert_eq!(trap_span(&mut k, &b), (at_b.file, at_b.range), "the edited text's span");
    assert_eq!(instantiated.get(), 1, "the edited program ran on the module made first");
    assert_eq!((k.stats().misses, k.stats().hits), (1, 1));
    // And back: the first text's span again, on the same module.
    assert_eq!(trap_span(&mut k, &a), (at_a.file, at_a.range));
    assert_eq!(instantiated.get(), 1);
}

#[test]
fn a_change_to_what_the_code_reads_misses() {
    let trap = Rc::new(Cell::new((rb::trap_code(TrapKind::Index), 0)));
    let instantiated = Rc::new(Cell::new(0));
    let mut k = Compiler::new(Box::new(Plain {
        mem: vec![0; 1 << 20],
        next: 64,
        block: 0,
        trap,
        instantiated: instantiated.clone(),
    }));
    let a = lowered("10");
    let c = bench_check::check_source(&source("10").replace("[1, 2, 3]", "[1, 2, 4]"));
    let ir = bench_ir::lower(&c, &["pick"]).expect("lowers");
    let b = Lowered { c, ir };
    trap_span(&mut k, &a);
    trap_span(&mut k, &b);
    assert_eq!(instantiated.get(), 2, "a changed literal in the code is a new module");
}
