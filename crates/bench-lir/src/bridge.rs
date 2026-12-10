//! The primitive bridge: compiled code's `env.rt_prim(prim, site, args, result) -> status` for
//! every bench-rt primitive the lowering does not lower natively. One implementation, over
//! [`CodecMem`]: the LIR interpreter serves the import with it natively, and the core's wasm
//! exports it for compiled modules (through bench-wasm's engine).
//!
//! A call reads the arguments from the args area into `Val`s with the shared codec, runs the
//! primitive through bench-ir's [`call_prim`] (the IR interpreter's own dispatch, which ends in
//! bench-rt's `core_call_named`) with a [`CoreHost`] whose meter is the run block, and writes the
//! result into the result area as fresh counted blocks the caller owns. The arguments are borrowed:
//! nothing the caller holds changes count. So a bridged primitive counts and traps exactly as the
//! interpreters do, because it is the same code.
//!
//! Status 0: the result is written. Status 2: the run block holds the trap's kind and the call's
//! site (a `cells` trap, or a primitive's own `index`, `overflow`, ...), or kind 0 for an internal
//! error (a bad table entry, a value the codec cannot read or write, a callback into Bench code),
//! which an engine reports as internal. A primitive never fails, so the bridge never returns 1.
//!
//! **Allocation.** Writing the result needs blocks while compiled code is running: the memory's
//! own `CodecMem::alloc`, which is the program's `rt_alloc` called once more (a nested call into
//! the interpreter's machine; in wasm the module's exported `rt_alloc` through the core's table).
//! There is no Rust copy of the allocator.

use crate::codec::{Codec, CodecMem, ReadCx, ReadMem, Window};
use crate::layout::{Shape, layout};
use crate::lir::PrimEntry;
use crate::run_block::{self as rb, STATUS_OK, STATUS_TRAPPED};
use bench_check::{DeclRef, FileId, TyId, TyKind};
use bench_ir::interp::{call_prim, type_kinds};
use bench_ir::{ParamDecl, TypeTable};
use bench_rt::{CoreHost, Flow, Internal, R, Trap, TrapKind, Val};
use std::cell::{Cell, UnsafeCell};
use std::rc::Rc;
use wb_base::Span;

/// What the bridge reads a running program by: its type table and params (for the codec), its
/// primitive table, and the checker's kind of each type (for bench-rt's primitives). Built once
/// per lowered program; owns its data so a host can keep it for a module's life.
pub struct Bridge {
    types: TypeTable,
    params: Vec<ParamDecl>,
    prims: Vec<PrimEntry>,
    kinds: Vec<TyKind>,
    /// Each table entry's layouts, made once here; `None` for an entry whose types do not lay out
    /// (a call of it is an internal error).
    shapes: Vec<Option<Shapes>>,
    /// Calls per table entry: the debug counter the measurement leaf reads ([`Bridge::calls`]).
    calls: Vec<Cell<u64>>,
    /// What a call keeps while it runs (see [`Scratch`]).
    scratch: UnsafeCell<Scratch>,
}

/// A table entry's argument shapes, its result's, and how many bytes its args area spans.
struct Shapes {
    args: Vec<Shape>,
    result: Shape,
    span: u32,
}

fn shapes_of(types: &TypeTable, e: &PrimEntry) -> Option<Shapes> {
    let mut span = 0u32;
    let mut args = Vec::with_capacity(e.args.len());
    for (ty, off) in &e.args {
        let l = layout(types, *ty).ok()?;
        span = span.max(off.checked_add(l.size)?);
        args.push(l.shape);
    }
    Some(Shapes {
        args,
        result: layout(types, e.result).ok()?.shape,
        span,
    })
}

/// The values a call holds while compiled code may throw through it (the result's `alloc` calls
/// back into the module, and so may a memory access): a throw never returns into [`Bridge::run`],
/// so anything its frame owned would leak. They live here instead, are cleared when the next call
/// starts and when this one finishes by any return (a trap or an error too), and are freed with
/// the bridge.
#[derive(Default)]
struct Scratch {
    vals: Vec<Val>,
    out: Option<Val>,
    /// What the argument reads keep from call to call: its string pool holds strings of earlier
    /// calls nothing else held, so a call whose arguments are strings allocates none once warm.
    read: ReadCx,
    /// The empty string a value's slot is left holding when its string moves to the pool.
    empty: Rc<String>,
}

/// The most strings the pool keeps, and the longest (in bytes of capacity) it keeps one: a call
/// that read a huge string must not pin its buffer for good.
const POOL_STRINGS: usize = 8;
const POOL_CAPACITY: usize = 4096;

impl Scratch {
    /// Empties the call's values, keeping the strings only it held.
    fn clear(&mut self) {
        let Scratch { vals, out, read, empty } = self;
        while let Some(mut v) = vals.pop() {
            keep(&mut read.pool, empty, &mut v);
        }
        if let Some(mut v) = out.take() {
            keep(&mut read.pool, empty, &mut v);
        }
    }
}

/// Moves `v`'s string to `pool` when nothing else holds it (a `Val` has a `Drop`, so a string
/// leaves it by swapping in the shared `empty` one).
fn keep(pool: &mut Vec<Rc<String>>, empty: &Rc<String>, v: &mut Val) {
    if let Val::Str(rc) = v
        && pool.len() < POOL_STRINGS
        && Rc::strong_count(rc) == 1
        && Rc::weak_count(rc) == 0
        && rc.capacity() <= POOL_CAPACITY
    {
        pool.push(std::mem::replace(rc, Rc::clone(empty)));
    }
}

impl Bridge {
    /// The bridge, told where the program's constants image lies (`len` bytes at `base`): a string
    /// block read from it is read once, not once a call. A run does write inside the range (the
    /// bridged args and result areas, the param table), but never a string block there: those are
    /// immortal (count 0), which `rt_unique` copies instead of changing, and the memo is keyed by
    /// the block's address.
    pub fn with_image(self, base: u32, len: u32) -> Bridge {
        self.scratch().read.fixed = base..base.saturating_add(len);
        self
    }

    /// The bridge of `lir`, lowered from `ir`.
    pub fn new(ir: &bench_ir::Program, lir: &crate::lir::Program) -> Bridge {
        Bridge {
            shapes: lir.prims.iter().map(|e| shapes_of(&ir.types, e)).collect(),
            types: ir.types.clone(),
            params: ir.params.clone(),
            prims: lir.prims.clone(),
            kinds: type_kinds(&ir.types),
            calls: lir.prims.iter().map(|_| Cell::new(0)).collect(),
            scratch: UnsafeCell::new(Scratch::default()),
        }
    }

    /// Calls so far per primitive name (entries of one name summed), in table order of first
    /// appearance; a name never called is listed with 0.
    pub fn calls(&self) -> Vec<(String, u64)> {
        let mut out: Vec<(String, u64)> = Vec::new();
        for (e, n) in self.prims.iter().zip(&self.calls) {
            match out.iter_mut().find(|(name, _)| *name == e.name) {
                Some((_, total)) => *total += n.get(),
                None => out.push((e.name.clone(), n.get())),
            }
        }
        out
    }

    /// How many values the last call still holds: 0 after any call that returned, a trap or an
    /// error too (a throw out of compiled code is the one exit that skips the clearing).
    #[doc(hidden)]
    pub fn held(&self) -> usize {
        // SAFETY: read between calls, when no `&mut` to the scratch is live (see `scratch`).
        #[allow(unsafe_code)]
        let s = unsafe { &*self.scratch.get() };
        s.vals.len() + usize::from(s.out.is_some())
    }

    /// Clears the call counters.
    pub fn reset_calls(&self) {
        self.calls.iter().for_each(|c| c.set(0));
    }

    /// `rt_prim(prim, site, args, result) -> status` over `m`, whose run block is at `block`.
    pub fn call<M: CodecMem>(&self, m: &mut M, block: u32, prim: u32, site: u32, args: u32, result: u32) -> i32 {
        // What the primitive allocates (its result's blocks) serves this call: a refused chunk is
        // `memory` here. The site is set before the first allocation only, so a call that
        // allocates nothing touches no more memory than it did.
        let mut sited = Sited {
            m: &mut *m,
            block,
            site: Some(site),
        };
        let r = self.run(&mut sited, block, prim, args, result, site);
        match r {
            Ok(()) => STATUS_OK,
            // The allocator halted the nested call and recorded `memory` (the interpreter and wasmi
            // come back here; V8's throw never does): the record stands.
            Err(None) if rb::recorded(&AsBlock(m), block) == Some(TrapKind::Memory) => STATUS_TRAPPED,
            Err(kind) => {
                // A run block out of reach keeps whatever record it had; the engine's read of it
                // then fails as internal, which is what this is.
                let _ = rb::record_trap(&mut AsBlock(m), block, kind, site);
                STATUS_TRAPPED
            }
        }
    }

    /// The call's work; `Err(Some(kind))` a trap, `Err(None)` an internal error.
    fn run<M: CodecMem>(
        &self,
        m: &mut M,
        block: u32,
        prim: u32,
        args: u32,
        result: u32,
        site: u32,
    ) -> Result<(), Option<TrapKind>> {
        let (Some(e), Some(n), Some(Some(sh))) = (
            self.prims.get(prim as usize),
            self.calls.get(prim as usize),
            self.shapes.get(prim as usize),
        ) else {
            return Err(None);
        };
        n.set(n.get() + 1);
        let scratch = self.scratch();
        scratch.clear();

        let r = self.work(m, block, e, sh, args, result, site, scratch);
        // Every way out leaves the scratch empty (a throw out of compiled code skips this; the
        // next call's start clears it).
        scratch.clear();

        r
    }

    #[allow(clippy::too_many_arguments)]
    fn work<M: CodecMem>(
        &self,
        m: &mut M,
        block: u32,
        e: &PrimEntry,
        sh: &Shapes,
        args: u32,
        result: u32,
        site: u32,
        scratch: &mut Scratch,
    ) -> Result<(), Option<TrapKind>> {
        let codec = Codec {
            types: &self.types,
            params: &self.params,
        };
        {
            // The args area in one access; what an argument points to is read behind it.
            let behind: &dyn ReadMem = &*m;
            let area = Window::new(behind, args, sh.span).ok_or(None)?;
            for ((ty, off), shape) in e.args.iter().zip(&sh.args) {
                let at = args.checked_add(*off).ok_or(None)?;
                let v = codec.read_shaped_in(&area, *ty, shape, at, &mut scratch.read);
                scratch.vals.push(v.ok_or(None)?);
            }
        }
        let first = e.args.first().map(|(t, _)| *t);
        let mut host = Host {
            m: &mut *m,
            block,
            site,
            kinds: &self.kinds,
        };
        let here = (FileId(0), Span::new(0, 0));
        let v = match call_prim(
            &mut host,
            &self.types,
            &e.name,
            e.result,
            first,
            &mut scratch.vals,
            here,
        ) {
            Ok(v) => v,
            Err(Flow::Trap(t)) => return Err(Some(t.kind)),
            Err(_) => return Err(None),
        };
        scratch.clear();
        let v = scratch.out.insert(v);
        codec.write_shaped(m, e.result, &sh.result, v, result).ok_or(None)
    }

    /// The call's buffers.
    #[allow(unsafe_code)] // the one unsafe block: see SAFETY below
    #[allow(clippy::mut_from_ref)]
    fn scratch(&self) -> &mut Scratch {
        // SAFETY: a `Bridge` is `!Sync` (the `UnsafeCell`), so one thread uses it; the only caller
        // is `run`. `run` can be re-entered only through code it calls while the `&mut` is live:
        // (1) `call_prim` -> bench-rt: a primitive reaches Bench code only by `CoreHost::call_value`,
        // which this bridge's `Host` answers with an internal error, and the lowering refuses a
        // primitive given a function value, so it never re-enters; (2) the memory's `alloc`/`store`:
        // the program's `rt_alloc` and the run block's stores are prelude code, which imports only
        // `rt_chunk`, never `rt_prim`. A throw abandons the reference, and the next call takes a
        // fresh one after the old one is dead. So no two references to the buffers are live together.
        // (A busy flag would not help: a throw would leave it set for every later call.)
        unsafe { &mut *self.scratch.get() }
    }
}

/// A codec's memory as the run block's.
/// A codec's memory that sets the run block's allocation site before its first allocation.
struct Sited<'m, M> {
    m: &'m mut M,
    block: u32,
    /// The site still to set; `None` once set.
    site: Option<u32>,
}

impl<M: CodecMem> CodecMem for Sited<'_, M> {
    fn load(&self, mem: crate::lir::Mem, addr: u32) -> Option<u64> {
        self.m.load(mem, addr)
    }
    fn store(&mut self, mem: crate::lir::Mem, addr: u32, bits: u64) -> Option<()> {
        self.m.store(mem, addr, bits)
    }
    fn alloc(&mut self, size: u32) -> Option<u32> {
        if let Some(site) = self.site.take() {
            rb::set_alloc_site(&mut AsBlock(&mut *self.m), self.block, site)?;
        }
        self.m.alloc(size)
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.m.read_bytes(addr, len)
    }
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.m.write_bytes(addr, bytes)
    }
    fn read_block(&self, at: u32, items_at: u32, unit: u32) -> Option<(u32, Vec<u8>)> {
        self.m.read_block(at, items_at, unit)
    }
    fn with_bytes(&self, addr: u32, len: u32, f: &mut dyn FnMut(&[u8])) -> Option<()> {
        self.m.with_bytes(addr, len, f)
    }
    fn with_block(&self, at: u32, items_at: u32, unit: u32, f: &mut dyn FnMut(u32, &[u8])) -> Option<()> {
        self.m.with_block(at, items_at, unit, f)
    }
}

struct AsBlock<'m, M>(&'m mut M);

impl<M: CodecMem> rb::BlockMem for AsBlock<'_, M> {
    fn load(&self, mem: crate::lir::Mem, addr: u32) -> Option<u64> {
        self.0.load(mem, addr)
    }
    fn store(&mut self, mem: crate::lir::Mem, addr: u32, bits: u64) -> Option<()> {
        self.0.store(mem, addr, bits)
    }
}

/// A codec's memory as the run block's, read only (for [`rb::fits`]).
struct Looking<'m, M>(&'m M);

impl<M: CodecMem> rb::BlockMem for Looking<'_, M> {
    fn load(&self, mem: crate::lir::Mem, addr: u32) -> Option<u64> {
        self.0.load(mem, addr)
    }
    fn store(&mut self, _: crate::lir::Mem, _: u32, _: u64) -> Option<()> {
        None
    }
}

/// bench-rt's view of the engine during a bridged call: the run block is the meter.
struct Host<'a, M> {
    m: &'a mut M,
    block: u32,
    site: u32,
    kinds: &'a [TyKind],
}

impl<M: CodecMem> Host<'_, M> {
    fn answer(&self, r: Option<Result<(), TrapKind>>, fid: FileId, span: Span) -> R<()> {
        match r {
            Some(Ok(())) => Ok(()),
            Some(Err(kind)) => Err(self.trap_at(fid, kind, span)),
            None => Err(self.internal(fid, span)),
        }
    }
}

impl<M: CodecMem> CoreHost for Host<'_, M> {
    /// The LIR's `Charge` exactly: held while a hold is open, else counted, then the cells trap.
    fn charge(&mut self, n: usize, fid: FileId, span: Span) -> R<()> {
        // Nothing to count changes nothing (neither the hold nor the budget), and costs three
        // accesses of the run block.
        if n == 0 {
            return Ok(());
        }
        let r = rb::charge(&mut AsBlock(&mut *self.m), self.block, n as u64, self.site);
        self.answer(r, fid, span)
    }
    /// The LIR's `Reserve` exactly (the record is written when the call returns).
    fn guard(&self, n: usize, fid: FileId, span: Span) -> R<()> {
        match rb::fits(&Looking(&*self.m), self.block, n as u64) {
            Some(true) => Ok(()),
            Some(false) => Err(self.trap_at(fid, TrapKind::Cells, span)),
            None => Err(self.internal(fid, span)),
        }
    }
    fn trap_at(&self, fid: FileId, kind: TrapKind, span: Span) -> Flow {
        Flow::Trap(Box::new(Trap::new(kind, fid, span)))
    }
    fn internal(&self, fid: FileId, span: Span) -> Flow {
        Flow::Internal(Internal { file: fid, span })
    }
    /// Never reached from compiled code: the lowering refuses a primitive given a function (the
    /// higher-order core functions are Bench bodies, `core_bodies.bench`, lowered like any other).
    fn call_value(&mut self, _f: &Val, _args: Vec<Val>, site: (FileId, Span)) -> R {
        Err(self.internal(site.0, site.1))
    }
    fn kind(&self, t: TyId) -> &TyKind {
        const ERROR: TyKind = TyKind::Error;
        match self.kinds.get(t.0 as usize).unwrap_or(&ERROR) {
            TyKind::Optional(inner) => self.kinds.get(inner.0 as usize).unwrap_or(&ERROR),
            other => other,
        }
    }
    fn core_name(&self, _d: DeclRef) -> String {
        String::new()
    }
    fn first_param_ty(&self, _d: DeclRef) -> Option<TyId> {
        None
    }
}
