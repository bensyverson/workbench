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

use crate::codec::{Codec, CodecMem};
use crate::lir::PrimEntry;
use crate::run_block::{self as rb, STATUS_OK, STATUS_TRAPPED};
use bench_check::{DeclRef, FileId, TyId, TyKind};
use bench_ir::interp::{call_prim, type_kinds};
use bench_ir::{ParamDecl, TypeTable};
use bench_rt::{CoreHost, Flow, Internal, R, Trap, TrapKind, Val};
use std::cell::{Cell, UnsafeCell};
use wb_base::Span;

/// What the bridge reads a running program by: its type table and params (for the codec), its
/// primitive table, and the checker's kind of each type (for bench-rt's primitives). Built once
/// per lowered program; owns its data so a host can keep it for a module's life.
pub struct Bridge {
    types: TypeTable,
    params: Vec<ParamDecl>,
    prims: Vec<PrimEntry>,
    kinds: Vec<TyKind>,
    /// Calls per table entry: the debug counter the measurement leaf reads ([`Bridge::calls`]).
    calls: Vec<Cell<u64>>,
    /// What a call keeps while it runs (see [`Scratch`]).
    scratch: UnsafeCell<Scratch>,
}

/// The values a call holds while compiled code may throw through it (the result's `alloc` calls
/// back into the module, and so may a memory access): a throw never returns into [`Bridge::run`],
/// so anything its frame owned would leak. They live here instead, are cleared when the next call
/// starts (and when this one finishes), and are freed with the bridge.
#[derive(Default)]
struct Scratch {
    vals: Vec<Val>,
    out: Option<Val>,
}

impl Bridge {
    /// The bridge of `lir`, lowered from `ir`.
    pub fn new(ir: &bench_ir::Program, lir: &crate::lir::Program) -> Bridge {
        Bridge {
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

    /// Clears the call counters.
    pub fn reset_calls(&self) {
        self.calls.iter().for_each(|c| c.set(0));
    }

    /// `rt_prim(prim, site, args, result) -> status` over `m`, whose run block is at `block`.
    pub fn call<M: CodecMem>(&self, m: &mut M, block: u32, prim: u32, site: u32, args: u32, result: u32) -> i32 {
        match self.run(m, block, prim, args, result, site) {
            Ok(()) => STATUS_OK,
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
        let (Some(e), Some(n)) = (self.prims.get(prim as usize), self.calls.get(prim as usize)) else {
            return Err(None);
        };
        n.set(n.get() + 1);
        let codec = Codec {
            types: &self.types,
            params: &self.params,
        };
        let scratch = self.scratch();
        scratch.vals.clear();
        scratch.out = None;
        for (ty, off) in &e.args {
            let v = codec.read(m, *ty, args.checked_add(*off).ok_or(None)?).ok_or(None)?;
            scratch.vals.push(v);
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
        scratch.vals.clear();
        let v = scratch.out.insert(v);
        let written = codec.write(m, e.result, v, result).ok_or(None);
        scratch.out = None;
        written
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
