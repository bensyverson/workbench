//! The compiled engine: a program lowered, encoded, instantiated through a [`Backend`] and run by
//! calling its entry through the core's own function table. Everything here is safe Rust over the
//! backend's small surface; the one `unsafe` (a slot to a function pointer) is the backend's, in
//! `wb-wasm`. The shared codec writes arguments and reads results, as the LIR engine's does, and
//! the run block gives the counts and the trap.
//!
//! A program the lowering refuses, a module that will not instantiate, or a depth budget over the
//! measured ceiling runs on the IR interpreter instead, per program, and the run says why.

use crate::{Strip, encode_named};
use bench_check::{Checked, FileId};
use bench_ir::Program;
use bench_lir::bridge::Bridge;
use bench_lir::codec::{Codec, CodecMem, place_data, write_params};
use bench_lir::layout::align_up;
use bench_lir::lower::NotCompiled;
use bench_lir::lower::{entry_abi, lower_at};
use bench_lir::run_block as rb;
use bench_lir::{FuncId, Mem};
use bench_rt::{Budget, Counts, Engine, Execution, Internal, Outcome, ParamId, RunError, Trap, Val};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use wb_base::{Span, sha256_hex};

/// The emitter's version: part of every cache key, so a changed lowering or encoder never serves
/// an older module. Bump it with any change to either.
pub const EMITTER_VERSION: u32 = 4;
/// How many modules the cache keeps before it releases the least recently used one.
pub const CACHE_SIZE: usize = 8;

/// What `Backend::instantiate` answers when the core lacks an import the module needs (`web/compiled.js`).
const INSTANTIATE_MISSING_IMPORT: i32 = -2;
/// The deepest depth budget the compiled engine runs: compiled frames live on the wasm engine's
/// own stack, which the core cannot measure, so a deeper budget runs on the IR interpreter, whose
/// frames are on the heap. This caps even the narrowest frames (a tiny recursion ran 41,250 deep
/// on V8's main thread in node 26.13.1, 2026-12-06: a tenth of that); [`STACK_BYTES`] lowers it
/// for wide frames, and the thin layer's `call` catches what both let through.
pub const DEPTH_CEILING: u32 = 4_000;
/// The wasm engine's stack the compiled frames may fill, in the bytes [`frame_bytes`] counts:
/// `STACK_BYTES / frame_bytes(widest frame)` is the deepest budget a program runs compiled, so a
/// wide frame (many locals live across a call) gets a lower ceiling than a narrow one. Calibrated
/// by `node scripts/compiled-depth/measure.mjs` (its README has the numbers and the margin): V8's
/// main thread (about 984 KB) ran frames of 27 to 614 locals at 191 to 4,920 bytes each, which
/// `FRAME_BASE_BYTES + LOCAL_BYTES * locals` matches within 6% (over for narrow, under by at most
/// 6% in between); the budget is 81% of the stack. A miss costs a rerun, not a crash.
pub const STACK_BYTES: u64 = 800_000;
/// What a compiled frame costs besides its locals, in the same bytes.
pub const FRAME_BASE_BYTES: u64 = 64;
/// What each local of a frame costs, in the same bytes.
pub const LOCAL_BYTES: u64 = 8;

/// What one compiled frame of a function with `locals` locals costs on the engine's stack.
pub fn frame_bytes(locals: u32) -> u64 {
    FRAME_BASE_BYTES + LOCAL_BYTES * u64::from(locals)
}

/// Whether `depth` frames of `locals` locals fit in `stack` bytes.
pub fn fits_stack(depth: u32, locals: u32, stack: u64) -> bool {
    u64::from(depth).saturating_mul(frame_bytes(locals)) <= stack
}

/// What the core gives the engine: a wasm instantiator (the thin layer's two imports), the table
/// calls, and the core's memory as chunks it owns. Addresses are `u32`s of the module's memory.
pub trait Backend {
    /// Compiles and instantiates `bytes` with `block` as its run block's address; the first table
    /// slot of its exports in order, or a negative code (nothing unwinds).
    fn instantiate(&mut self, bytes: &[u8], block: u32) -> Result<u32, i32>;
    /// Clears `n` slots from `first`.
    fn release(&mut self, first: u32, n: u32);
    /// A zeroed, 16-aligned block of `bytes` that stays until [`Backend::state_free`].
    fn state_alloc(&mut self, bytes: u32) -> Option<u32>;
    fn state_free(&mut self, addr: u32);
    /// Frees every chunk the module's `rt_chunk` handed out and every one [`Backend::run_chunk`]
    /// did: the run's region.
    fn run_free(&mut self);
    /// A zeroed, 16-aligned chunk of the run's region.
    fn run_chunk(&mut self, min: u32) -> Option<u32>;
    /// `(args address, result address) -> status`: the entry wrapper at `slot`. `None` when the
    /// call threw (the engine's stack ran out): the thin layer catches it, so the core is intact.
    fn call_entry(&mut self, slot: u32, args: u32, result: u32) -> Option<i32>;
    /// `rt_alloc(size) -> address` at `slot`.
    fn call_alloc(&mut self, slot: u32, size: u32) -> u32;
    /// `rt_drop(address, heap id)` at `slot`.
    fn call_drop(&mut self, slot: u32, address: u32, heap: u32);
    fn load(&self, mem: Mem, addr: u32) -> Option<u64>;
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()>;
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>>;
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()>;
    /// A counted block's count and item bytes (`CodecMem::read_block`); a backend that finds
    /// memory by address overrides it to find the block once.
    fn read_block(&self, at: u32, items_at: u32, unit: u32) -> Option<(u32, Vec<u8>)> {
        let n = self.load(Mem::I32, at.checked_add(4)?)? as u32;
        Some((n, self.read_bytes(at.checked_add(items_at)?, n.checked_mul(unit)?)?))
    }
    /// `f` on the `len` bytes at `addr` (`CodecMem::with_bytes`): a backend that owns the bytes
    /// overrides it to lend them, copying nothing. `f` must not reach the backend again.
    fn with_bytes(&self, addr: u32, len: u32, f: &mut dyn FnMut(&[u8])) -> Option<()> {
        f(&self.read_bytes(addr, len)?);
        Some(())
    }
    /// A counted block lent: `f(count, items)` (`CodecMem::with_block`), under the same rule.
    fn with_block(&self, at: u32, items_at: u32, unit: u32, f: &mut dyn FnMut(u32, &[u8])) -> Option<()> {
        let (n, bytes) = self.read_block(at, items_at, unit)?;
        f(n, &bytes);
        Some(())
    }
    /// A new region for a session: a number that names chunks that outlive every run's
    /// [`Backend::run_free`] until [`Backend::region_free`], or 0 when the backend keeps none (a
    /// session is then refused).
    fn region_open(&mut self) -> u32 {
        0
    }
    /// Sends the chunks `rt_chunk` and [`Backend::run_chunk`] make from now on to region `id`;
    /// 0 sends them to the run's own list again.
    fn region_select(&mut self, _id: u32) {}
    /// Frees every chunk of region `id`.
    fn region_free(&mut self, _id: u32) {}
}

/// Why a program ran on the IR interpreter.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// The lowering does not compile a form of it.
    NotCompiled(String),
    /// The module would not be made or instantiated (a code: the encoder's or the thin layer's).
    Instantiate(String),
    /// The module could not be placed for lack of room now (state memory, the function table):
    /// not a fact about the program, so it is never remembered as a refusal.
    Resources(String),
    /// The depth budget is over the compiled ceiling.
    Depth { budget: u32, ceiling: u32 },
    /// The depth budget times the program's widest frame is over the engine's stack.
    Stack { budget: u32, locals: u32, stack: u64 },
    /// Compiled code threw (the engine's stack ran out, or it trapped): the run was repeated on
    /// the interpreter.
    Threw,
}

impl std::fmt::Display for Why {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Why::NotCompiled(s) => write!(f, "{s}"),
            Why::Instantiate(s) | Why::Resources(s) => write!(f, "the module did not instantiate: {s}"),
            Why::Depth { budget, ceiling } => {
                write!(f, "the depth budget {budget} is over the compiled ceiling {ceiling}")
            }
            Why::Stack { budget, locals, stack } => write!(
                f,
                "the depth budget {budget} of frames of {locals} locals ({} bytes each) is over the compiled stack of {stack} bytes",
                frame_bytes(*locals)
            ),
            Why::Threw => write!(f, "compiled code threw (the engine's stack ran out)"),
        }
    }
}

/// Which engine ran a call.
#[derive(Clone, Debug, PartialEq)]
pub enum Used {
    Compiled,
    Interpreted(Why),
}

/// A finished call: the execution and the engine that made it.
pub struct Ran {
    pub execution: Execution,
    pub used: Used,
}

/// A module made for one entry of one program, and what a run of it needs.
pub(crate) struct Module {
    pub(crate) first: u32,
    slots: u32,
    state: u32,
    pub(crate) block: u32,
    pub(crate) prog: Rc<bench_lir::Program>,
    heaps: Vec<bench_ir::TypeId>,
    abi: bench_lir::lower::EntryAbi,
    /// The most locals any function of the module has: the widest frame.
    pub(crate) locals: u32,
    used: u64,
    /// The primitive bridge, when the module imports `rt_prim`.
    pub(crate) bridge: Option<Rc<Bridge>>,
    /// What the constants' initializers give per budget (see `InitMemo`).
    inits: bench_lir::lower::InitMemo,
    /// How many entry wrappers the module exports before `rt_alloc` and `rt_drop`.
    pub(crate) entries: u32,
    /// The session whose run block bytes are in the module's block now, if any (`session.rs`).
    pub(crate) session: Option<u32>,
}

/// Cache statistics, for tests and the check cdylib.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub hits: u32,
    pub misses: u32,
    pub evicted: u32,
}

/// The compiled engine over one backend, with its module cache.
pub struct Compiler {
    pub(crate) backend: Box<dyn Backend>,
    pub(crate) cache: HashMap<String, Module>,
    /// Resident sessions by id (`session.rs`).
    pub(crate) sessions: HashMap<u32, crate::session::Live>,
    pub(crate) next_session: u32,
    /// Programs that could not be compiled or instantiated, so a rerun does not lower and encode
    /// them again just to fail; cleared when full.
    refused: HashMap<String, Why>,
    strip: Strip,
    tick: u64,
    stats: CacheStats,
    pub(crate) ceiling: u32,
    pub(crate) stack: u64,
}

/// The cache key of an entry of a program: the emitter's version and the printed IR with every
/// expression's span, which covers everything the module depends on: a trap site is an expression's
/// place, so two programs that print alike without spans must not share a module. `wb-run`'s build
/// key replaces it when it lands.
pub fn cache_key(ir: &Program, entry: &str) -> String {
    let printed = bench_ir::print_program_with(ir, &bench_ir::PrintOptions { expr_spans: true });
    sha256_hex(format!("{EMITTER_VERSION}\n{entry}\n{printed}").as_bytes())
}

pub(crate) fn internal() -> RunError {
    RunError::Internal(Internal {
        file: FileId(0),
        span: Span::new(0, 0),
    })
}

pub(crate) struct Mem2<'b> {
    pub(crate) b: &'b mut dyn Backend,
    pub(crate) alloc: u32,
}

impl CodecMem for Mem2<'_> {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        self.b.load(mem, addr)
    }
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        self.b.store(mem, addr, bits)
    }
    fn alloc(&mut self, size: u32) -> Option<u32> {
        match self.b.call_alloc(self.alloc, size) {
            0 => None,
            p => Some(p),
        }
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.b.read_bytes(addr, len)
    }
    fn read_block(&self, at: u32, items_at: u32, unit: u32) -> Option<(u32, Vec<u8>)> {
        self.b.read_block(at, items_at, unit)
    }
    fn with_bytes(&self, addr: u32, len: u32, f: &mut dyn FnMut(&[u8])) -> Option<()> {
        self.b.with_bytes(addr, len, f)
    }
    fn with_block(&self, at: u32, items_at: u32, unit: u32, f: &mut dyn FnMut(u32, &[u8])) -> Option<()> {
        self.b.with_block(at, items_at, unit, f)
    }
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.b.write_bytes(addr, bytes)
    }
}

impl Compiler {
    pub fn new(backend: Box<dyn Backend>) -> Compiler {
        Compiler {
            backend,
            cache: HashMap::new(),
            sessions: HashMap::new(),
            next_session: 1,
            refused: HashMap::new(),
            strip: Strip::NONE,
            tick: 0,
            stats: CacheStats::default(),
            ceiling: DEPTH_CEILING,
            stack: STACK_BYTES,
        }
    }

    /// Leaves `strip` out of the modules made from now on, for a timing that prices the checks and
    /// the budget (see [`Strip`]); the cache keeps each variant apart. Never set in the product.
    pub fn set_strip(&mut self, strip: Strip) {
        self.strip = strip;
    }

    /// The cache key of an entry under the current emitter switches.
    pub(crate) fn key(&self, ir: &Program, entry: &str) -> String {
        let key = cache_key(ir, entry);
        if self.strip == Strip::NONE {
            key
        } else {
            format!("{key}+{:?}", self.strip)
        }
    }

    /// Runs compiled code only while the depth budget times the widest frame fits `bytes` of stack.
    pub fn with_stack(mut self, bytes: u64) -> Compiler {
        self.stack = bytes;
        self
    }

    /// Changes both limits of a compiler already holding modules.
    pub fn set_limits(&mut self, ceiling: u32, stack: u64) {
        self.ceiling = ceiling;
        self.stack = stack;
    }

    /// The widest frame (most locals of any function) of a cached module of `ir`'s `entry`.
    pub fn locals_of(&self, ir: &Program, entry: &str) -> Option<u32> {
        self.cache.get(&self.key(ir, entry)).map(|m| m.locals)
    }

    /// Runs compiled code only up to this depth budget (the default is [`DEPTH_CEILING`]).
    pub fn with_ceiling(mut self, ceiling: u32) -> Compiler {
        self.ceiling = ceiling;
        self
    }

    pub fn stats(&self) -> CacheStats {
        self.stats
    }

    /// How many modules the cache holds.
    pub fn cached(&self) -> usize {
        self.cache.len()
    }

    /// Bridged calls per primitive of a cached module of `ir`'s `entry`, over every run of it
    /// (`Bridge::calls`); empty when it bridges none or is not cached.
    pub fn bridge_calls(&self, ir: &Program, entry: &str) -> Vec<(String, u64)> {
        self.cache
            .get(&self.key(ir, entry))
            .and_then(|m| m.bridge.as_ref())
            .map(|b| b.calls())
            .unwrap_or_default()
    }

    /// How many times the constants' initializers ran for a cached module's calls (one per
    /// distinct budget), if it is cached.
    pub fn init_runs(&self, ir: &Program, entry: &str) -> Option<u32> {
        self.cache.get(&self.key(ir, entry)).map(|m| m.inits.runs())
    }

    /// The first table slot a cached module of `ir`'s `entry` holds, if it is cached.
    pub fn slot_of(&self, ir: &Program, entry: &str) -> Option<u32> {
        self.cache.get(&self.key(ir, entry)).map(|m| m.first)
    }

    /// Runs `entry` of `ir` (lowered from `c`) compiled, or on the IR interpreter and says why.
    pub fn run(&mut self, c: &Checked, ir: &Program, entry: &str, args: Vec<Val>, budget: Budget) -> Ran {
        self.run_with(c, ir, entry, args, budget, &[])
    }

    /// [`Compiler::run`] with the live value of each param in `params` (`Engine::set_param`): the
    /// core writes them into the module's param table before the call, and the IR interpreter is
    /// given them when the run falls back. A param not listed reads its build-time value.
    pub fn run_with(
        &mut self,
        c: &Checked,
        ir: &Program,
        entry: &str,
        args: Vec<Val>,
        budget: Budget,
        params: &[(ParamId, Val)],
    ) -> Ran {
        let interpret = |c, ir, entry, args, budget, why| interpret_with(c, ir, entry, args, budget, why, params);
        if budget.depth > self.ceiling {
            return interpret(
                c,
                ir,
                entry,
                args,
                budget,
                Why::Depth {
                    budget: budget.depth,
                    ceiling: self.ceiling,
                },
            );
        }
        let key = self.key(ir, entry);
        if let Err(why) = self.ensure(&key, ir, entry) {
            return interpret(c, ir, entry, args, budget, why);
        }
        let Some(m) = self.cache.get_mut(&key) else {
            let why = Why::Instantiate("the module was evicted".into());
            return interpret(c, ir, entry, args, budget, why);
        };
        if !fits_stack(budget.depth, m.locals, self.stack) {
            let why = Why::Stack {
                budget: budget.depth,
                locals: m.locals,
                stack: self.stack,
            };
            return interpret(c, ir, entry, args, budget, why);
        }
        match run_module(self.backend.as_mut(), m, (c, ir), entry, args.clone(), budget, params) {
            Some(execution) => Ran {
                execution,
                used: Used::Compiled,
            },
            None => interpret(c, ir, entry, args, budget, Why::Threw),
        }
    }

    fn ensure(&mut self, key: &str, ir: &Program, entry: &str) -> Result<(), Why> {
        self.ensure_with(key, ir, &[entry])
    }

    /// The module of `entries` (all exported, in order), made and cached under `key` if it is not.
    pub(crate) fn ensure_with(&mut self, key: &str, ir: &Program, entries: &[&str]) -> Result<(), Why> {
        if self.cache.contains_key(key) {
            self.stats.hits += 1;
            self.touch(key);
            return Ok(());
        }
        if let Some(why) = self.refused.get(key) {
            self.stats.hits += 1;
            return Err(why.clone());
        }
        self.stats.misses += 1;
        let module = self.make(ir, entries).inspect_err(|why| {
            // Only a fact about the program is remembered: a refusal for room (eviction frees it) is tried again.
            if matches!(why, Why::Resources(_)) {
                return;
            }
            if self.refused.len() >= CACHE_SIZE {
                self.refused.clear();
            }
            self.refused.insert(key.to_string(), why.clone());
        })?;
        while self.cache.len() >= CACHE_SIZE {
            // A module a session uses is not evicted: its run block is the session's.
            let oldest = self
                .cache
                .iter()
                .filter(|(k, _)| !self.module_in_use(k))
                .min_by_key(|(_, m)| m.used)
                .map(|(k, _)| k.clone());
            let Some(m) = oldest.and_then(|k| self.cache.remove(&k)) else {
                self.backend.release(module.first, module.slots);
                self.backend.state_free(module.state);
                return Err(Why::Resources("every cached module is held by a session".into()));
            };
            self.backend.release(m.first, m.slots);
            self.backend.state_free(m.state);
            self.stats.evicted += 1;
        }
        self.cache.insert(key.to_string(), module);
        self.touch(key);
        Ok(())
    }

    /// Marks the module used now: eviction takes the least recently used one nothing holds.
    pub(crate) fn touch(&mut self, key: &str) {
        self.tick += 1;
        if let Some(m) = self.cache.get_mut(key) {
            m.used = self.tick;
        }
    }

    /// Lowers, encodes and instantiates. The constants image is the core's to write: the
    /// lowering is told where, a chunk this module owns with the run block ahead of the image.
    fn make(&mut self, ir: &Program, entries: &[&str]) -> Result<Module, Why> {
        let not = |n: NotCompiled| Why::NotCompiled(n.to_string());
        // The image's size does not depend on its base, so the first lowering finds it out.
        let first = lower_at(ir, entries, 0).map_err(not)?;
        let head = align_up(rb::SIZE, 16);
        let state = self
            .backend
            .state_alloc(head + first.data.len() as u32)
            .ok_or_else(|| Why::Resources("no memory for the module's state".into()))?;
        let prog = if first.data.is_empty() {
            first
        } else {
            match lower_at(ir, entries, state + head) {
                Ok(p) => p,
                Err(e) => {
                    self.backend.state_free(state);
                    return Err(not(e));
                }
            }
        };
        let built = self.build(&prog, ir, entries, state, head);
        if built.is_err() {
            self.backend.state_free(state);
        }
        built
    }

    fn build(
        &mut self,
        prog: &bench_lir::Program,
        ir: &Program,
        names: &[&str],
        state: u32,
        head: u32,
    ) -> Result<Module, Why> {
        let bad = |what: &str| Why::Instantiate(what.to_string());
        let entry = names.first().ok_or_else(|| bad("no entry"))?;
        let fid = ir.entries.iter().find(|(n, _)| n == entry).map(|(_, f)| *f);
        let abi = fid
            .and_then(|f| entry_abi(ir, f).ok())
            .ok_or_else(|| bad("no entry signature"))?;
        let mut entries: Vec<FuncId> = Vec::new();
        for name in names {
            entries.push(
                prog.find_func(&format!("entry${name}"))
                    .ok_or_else(|| bad("no entry wrapper"))?,
            );
        }
        let rt = prog.runtime.clone().ok_or_else(|| bad("no runtime"))?;
        let wrappers = entries.len() as u32;
        entries.extend([rt.alloc, rt.drop]);
        let bytes = encode_named(prog, &entries, self.strip).map_err(|e| Why::Instantiate(format!("encode: {e:?}")))?;
        let mut mem = Mem2 {
            b: self.backend.as_mut(),
            alloc: 0,
        };
        place_data(&mut mem, state + head, &prog.data)
            .ok_or_else(|| Why::Resources("the image does not fit".into()))?;
        // The page's instantiator answers -1 for any failure, a full function table among them, and
        // -2 when the core lacks an import the module needs (a fact about the module).
        let first = self.backend.instantiate(&bytes, state).map_err(|code| {
            let what = format!("code {code}");
            if code == INSTANTIATE_MISSING_IMPORT {
                Why::Instantiate(what)
            } else {
                Why::Resources(what)
            }
        })?;
        Ok(Module {
            first,
            slots: entries.len() as u32,
            state,
            block: state,
            prog: Rc::new(prog.clone()),
            heaps: prog.heaps.iter().map(|h| h.ty).collect(),
            abi,
            entries: wrappers,
            session: None,
            locals: widest_frame(prog),
            used: 0,
            inits: Default::default(),
            bridge: (!prog.prims.is_empty())
                .then(|| Rc::new(Bridge::new(ir, prog).with_image(state + head, prog.data.len() as u32))),
        })
    }
}

impl Drop for Compiler {
    fn drop(&mut self) {
        self.close_all_sessions();
        for (_, m) in self.cache.drain() {
            self.backend.release(m.first, m.slots);
            self.backend.state_free(m.state);
        }
    }
}

/// The IR interpreter's run of `entry`, with the reason it ran there.
pub fn interpret(c: &Checked, ir: &Program, entry: &str, args: Vec<Val>, budget: Budget, why: Why) -> Ran {
    interpret_with(c, ir, entry, args, budget, why, &[])
}

/// [`interpret`] with the live params `params`.
fn interpret_with(
    c: &Checked,
    ir: &Program,
    entry: &str,
    args: Vec<Val>,
    budget: Budget,
    why: Why,
    params: &[(ParamId, Val)],
) -> Ran {
    let used = Used::Interpreted(why);
    let execution = match bench_ir::interp::Interp::new(ir) {
        Ok(it) => {
            let mut it = it.with_checked(c);
            for (id, v) in params {
                it.set_param(*id, v.clone());
            }
            it.execute(entry, args, budget)
        }
        Err(_) => Execution {
            result: Err(internal()),
            counts: Counts::default(),
        },
    };
    Ran { execution, used }
}

/// What the core's `rt_prim` export reads while a compiled call runs: the running module's bridge,
/// its `rt_alloc` slot and its run block. The call is re-entrant (compiled code calls back into
/// the core), so nothing here is borrowed across it. The bridge is a pointer, not an `Rc` or a
/// borrow guard, because compiled code that throws leaves `bridge_call`'s frame behind without
/// running a destructor (wasm has no unwinding): anything the frame owned would leak (an `Rc`
/// count that keeps the module's bridge alive for good, or a guard that keeps the cell borrowed).
/// [`Published`] owns the `Rc` and is the one thing that is dropped on every path.
#[derive(Clone, Copy)]
pub(crate) struct Context {
    bridge: *const Bridge,
    alloc: u32,
    block: u32,
}

thread_local! {
    static CONTEXT: Cell<Option<Context>> = const { Cell::new(None) };
    /// Bridged calls entered and not yet returned: nonzero after a call only when compiled code
    /// threw while a bridged call was on the stack (its frames never returned).
    static OPEN: Cell<u32> = const { Cell::new(0) };
    /// How many compiled calls threw with a bridged call open ([`bridge_throws`]).
    static THREW_OPEN: Cell<u32> = const { Cell::new(0) };
}

/// The bridge's context for one compiled call: published when made, cleared when dropped, which
/// `run_module` does on every path out of the call, a throw included (the thin layer's `call`
/// catches it, so control comes back here).
pub(crate) struct Published {
    /// Keeps the bridge alive for as long as [`CONTEXT`] points at it.
    _bridge: Option<Rc<Bridge>>,
}

impl Published {
    pub(crate) fn new(bridge: Option<Rc<Bridge>>, alloc: u32, block: u32) -> Published {
        let cx = bridge.as_ref().map(|b| Context {
            bridge: Rc::as_ptr(b),
            alloc,
            block,
        });
        CONTEXT.with(|c| c.set(cx));
        OPEN.with(|o| o.set(0));
        Published { _bridge: bridge }
    }
}

impl Drop for Published {
    fn drop(&mut self) {
        CONTEXT.with(|c| c.set(None));
        if OPEN.with(|o| o.replace(0)) > 0 {
            THREW_OPEN.with(|t| t.set(t.get() + 1));
        }
    }
}

/// The core's `rt_prim(prim, site, args, result) -> status` export, over the backend `b` (the
/// core's memory and table): the running module's bridge with its memory, `rt_alloc` called back
/// through the table for the result's blocks. With no compiled call running it returns 2 with no
/// record written, which the engine reads as internal.
#[allow(unsafe_code)] // the one unsafe block: see SAFETY below, and the type of `Context`
pub fn bridge_call(b: &mut dyn Backend, prim: u32, site: u32, args: u32, result: u32) -> i32 {
    let Some(cx) = CONTEXT.with(Cell::get) else {
        return rb::STATUS_TRAPPED;
    };
    // SAFETY: `cx.bridge` came from `Rc::as_ptr` of the `Rc<Bridge>` that the live `Published`
    // owns, and `Published::drop` clears `CONTEXT` before that `Rc` is released; compiled code
    // (the only caller of `rt_prim`) runs only between the two, on this thread, so the pointee is
    // alive for the whole call. The call needs only `&Bridge` (its counters are `Cell`s), so a
    // re-entrant call makes a second shared reference, never a mutable one.
    let bridge = unsafe { &*cx.bridge };
    OPEN.with(|o| o.set(o.get() + 1));
    let mut mem = Mem2 { b, alloc: cx.alloc };
    let status = bridge.call(&mut mem, cx.block, prim, site, args, result);
    OPEN.with(|o| o.set(o.get().saturating_sub(1)));
    status
}

/// How many compiled calls threw while a bridged call was open, since the core started: a test's
/// proof that a throw out of compiled code during a bridged call happened (and the core went on).
pub fn bridge_throws() -> u32 {
    THREW_OPEN.with(Cell::get)
}

/// One call of a module's entry: the codec writes the arguments, the wrapper runs, the run block
/// and the result area are read back, and what was read out is released.
fn run_module(
    b: &mut dyn Backend,
    m: &Module,
    (c, ir): (&Checked, &Program),
    entry: &str,
    args: Vec<Val>,
    budget: Budget,
    params: &[(ParamId, Val)],
) -> Option<Execution> {
    let fail = |e: RunError| Execution {
        result: Err(e),
        counts: Counts::default(),
    };
    let Some(idx) = ir.entries.iter().position(|(n, _)| n == entry) else {
        return Some(fail(RunError::NoSuchFunction(entry.to_string())));
    };
    let Some(func) = ir.funcs.get(ir.entries[idx].1.index()) else {
        return Some(fail(RunError::NoSuchFunction(entry.to_string())));
    };
    let defaults = (args.len()..func.params.len())
        .filter(|i| {
            ir.entry_defaults
                .get(idx)
                .and_then(|d| d.get(*i))
                .copied()
                .flatten()
                .is_some()
        })
        .count();
    if args.len() > func.params.len() || args.len() + defaults != func.params.len() {
        return Some(fail(RunError::Arity {
            expected: func.params.len(),
            got: args.len(),
        }));
    }
    // The constants are values in the module's image; bench-eval computes them under the run's
    // budget first, so a budget below one's cost traps here too, with no counts.
    if let Some(e) = m.inits.check(ir, Some(c), budget) {
        return Some(fail(e));
    }
    // A run starts from a zeroed run block (the allocator's lists and counters are in it) and no
    // chunk from the last run.
    b.run_free();
    let block = m.block;
    let abi = &m.abi;
    let mut zero = vec![0u8; rb::SIZE as usize];
    zero[rb::STEPS_LEFT as usize..][..8].copy_from_slice(&budget.steps.to_le_bytes());
    zero[rb::CELLS_LEFT as usize..][..8].copy_from_slice(&budget.cells.to_le_bytes());
    zero[rb::DEPTH_LIMIT as usize..][..4].copy_from_slice(&budget.depth.to_le_bytes());
    zero[rb::HELD as usize..][..4].copy_from_slice(&u32::MAX.to_le_bytes());
    if b.write_bytes(block, &zero).is_none() {
        return Some(fail(internal()));
    }
    let codec = Codec {
        types: &ir.types,
        params: &ir.params,
    };
    // The param table holds each param's live value for this call (the image is the module's,
    // shared by every call, so a param not set gets its build-time value back).
    let mut live = Vec::new();
    for (id, v) in params {
        if let Some(bits) = m
            .prog
            .params
            .iter()
            .find(|s| s.id == *id)
            .and_then(|s| codec.param_bits(s, v))
        {
            live.push((*id, bits));
        }
    }
    let mut mm = Mem2 { b: &mut *b, alloc: 0 };
    if write_params(&mut mm, &m.prog.params, &live).is_none() {
        return Some(fail(internal()));
    }
    let res_off = align_up(abi.args_size, 16);
    let Some(base) = b.run_chunk(res_off + abi.result_size + 16) else {
        b.run_free();
        return Some(fail(internal()));
    };
    let res_at = base + res_off;
    let (wrapper, alloc, drop) = (m.first, m.first + m.entries, m.first + m.entries + 1);
    if b.store(Mem::I32, base, args.len() as u64).is_none() {
        b.run_free();
        return Some(fail(internal()));
    }
    for (v, (ty, off)) in args.iter().zip(&abi.params) {
        let mut mm = Mem2 { b: &mut *b, alloc };
        if codec.write(&mut mm, *ty, v, base + off).is_none() {
            b.run_free();
            return Some(fail(internal()));
        }
    }
    let published = Published::new(m.bridge.clone(), alloc, block);
    let status = b.call_entry(wrapper, base, res_at);
    std::mem::drop(published);
    let Some(status) = status else {
        // Compiled code threw: nothing it wrote can be trusted, and the next run starts from a
        // zeroed run block and no chunks.
        b.run_free();
        return None;
    };
    let field = |b: &dyn Backend, at: u32, mem: Mem| b.load(mem, block + at).unwrap_or(0);
    let counts = Counts {
        steps: budget.steps.wrapping_sub(field(&*b, rb::STEPS_LEFT, Mem::I64)),
        depth: field(&*b, rb::PEAK, Mem::I32) as u32,
        cells: budget.cells.wrapping_sub(field(&*b, rb::CELLS_LEFT, Mem::I64)),
    };
    let mut owned: Vec<(bench_ir::TypeId, u32)> = Vec::new();
    let mut read = |ty: bench_ir::TypeId, off: u32, b: &mut dyn Backend| {
        let mut mm = Mem2 { b, alloc };
        let v = codec.read(&mm, ty, res_at + off)?;
        codec.pointers(&mm, ty, res_at + off, &mut owned)?;
        let _ = &mut mm;
        Some(v)
    };
    let result = match status {
        rb::STATUS_OK => read(abi.result.0, abi.result.1, b)
            .map(Outcome::Value)
            .ok_or_else(internal),
        rb::STATUS_FAILED => match abi.fail {
            Some((t, off)) => read(t, off, b).map(Outcome::Failed).ok_or_else(internal),
            None => Err(internal()),
        },
        rb::STATUS_TRAPPED => {
            let kind = rb::trap_kind(field(&*b, rb::TRAP_KIND, Mem::I32) as u32);
            let site = field(&*b, rb::TRAP_SITE, Mem::I32) as usize;
            match (kind, m.prog.sites.get(site)) {
                (Some(kind), Some(s)) => {
                    let mut t = Trap::new(kind, s.at.file, s.at.range);
                    t.function = s.function.clone();
                    Err(RunError::Trap(t.name_function(c)))
                }
                _ => Err(internal()),
            }
        }
        _ => Err(internal()),
    };
    if result.is_ok() {
        // An in-out parameter's value is not part of the result; only the blocks it owns are.
        for (_, t, off) in &abi.inouts {
            let mm = Mem2 { b: &mut *b, alloc };
            codec.pointers(&mm, *t, res_at + off, &mut owned);
        }
        // What was read out is released; a block still live after that leaked.
        for (ty, p) in std::mem::take(&mut owned) {
            if let Some(h) = m.heaps.iter().position(|t| *t == ty) {
                b.call_drop(drop, p, h as u32);
            }
        }
    }
    b.run_free();
    Some(Execution { result, counts })
}

/// The most locals any of the program's own functions has: the widest frame that can recurse. The
/// runtime's functions (its allocator is wide, and recurses only as deep as a value nests) and the
/// entry wrappers do not count.
fn widest_frame(prog: &bench_lir::Program) -> u32 {
    let rt: Vec<FuncId> = prog.runtime.iter().flat_map(runtime_funcs).collect();
    prog.funcs
        .iter()
        .enumerate()
        .filter(|(i, f)| !f.name.starts_with("entry$") && !rt.contains(&FuncId(*i as u32)))
        .map(|(_, f)| f.locals.len() as u32)
        .max()
        .unwrap_or(0)
}

fn runtime_funcs(r: &bench_lir::Runtime) -> Vec<FuncId> {
    let mut v = vec![r.alloc, r.free, r.dup, r.drop, r.grow];
    v.extend(&r.unique);
    v
}

/// A [`Compiler`] as a bench-rt [`Engine`] over one program and its checked source.
pub struct CompiledEngine<'a> {
    pub compiler: &'a mut Compiler,
    pub checked: &'a Checked,
    pub ir: &'a Program,
    /// How the last call ran.
    pub used: Option<Used>,
    /// The live params (`Engine::set_param`), by id, for every later call.
    pub params: Vec<(ParamId, Val)>,
}

impl Engine for CompiledEngine<'_> {
    fn execute(&mut self, entry: &str, args: Vec<Val>, budget: Budget) -> Execution {
        let r = self
            .compiler
            .run_with(self.checked, self.ir, entry, args, budget, &self.params);
        self.used = Some(r.used);
        r.execution
    }

    /// Checked as the IR interpreter checks it (its own `set_param` on a fresh interpreter of the
    /// program), so the compiled and the interpreted runs refuse the same values.
    fn set_param(&mut self, id: ParamId, value: Val) -> bool {
        let Ok(mut it) = bench_ir::interp::Interp::new(self.ir) else {
            return false;
        };
        if !it.set_param(id, value.clone()) {
            return false;
        }
        self.params.retain(|(p, _)| *p != id);
        self.params.push((id, value));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_frame_fits_fewer_levels_than_a_narrow_one() {
        assert!(
            fits_stack(372, 256, STACK_BYTES),
            "the default budget of a wide real program"
        );
        assert!(
            fits_stack(4_000, 10, STACK_BYTES),
            "a narrow frame reaches the flat ceiling"
        );
        assert!(!fits_stack(4_000, 300, STACK_BYTES), "a wide frame does not");
        assert!(!fits_stack(u32::MAX, 300, STACK_BYTES), "no overflow in the product");
    }

    #[test]
    fn a_frame_costs_its_base_and_its_locals() {
        assert_eq!(frame_bytes(0), FRAME_BASE_BYTES);
        assert_eq!(frame_bytes(10), FRAME_BASE_BYTES + 10 * LOCAL_BYTES);
        assert!(fits_stack(5, 0, 5 * FRAME_BASE_BYTES));
        assert!(!fits_stack(5, 0, 5 * FRAME_BASE_BYTES - 1));
    }

    /// A backend whose state memory is full for its first `full_for` requests and whose instantiator
    /// answers `code`, counting each instantiation it is asked for.
    struct Scarce {
        full_for: u32,
        code: i32,
        instantiated: Rc<Cell<u32>>,
    }

    impl Backend for Scarce {
        fn instantiate(&mut self, _: &[u8], _: u32) -> Result<u32, i32> {
            self.instantiated.set(self.instantiated.get() + 1);
            Err(self.code)
        }
        fn release(&mut self, _: u32, _: u32) {}
        fn state_alloc(&mut self, _: u32) -> Option<u32> {
            if self.full_for > 0 {
                self.full_for -= 1;
                None
            } else {
                Some(16)
            }
        }
        fn state_free(&mut self, _: u32) {}
        fn run_free(&mut self) {}
        fn run_chunk(&mut self, _: u32) -> Option<u32> {
            None
        }
        fn call_entry(&mut self, _: u32, _: u32, _: u32) -> Option<i32> {
            None
        }
        fn call_alloc(&mut self, _: u32, _: u32) -> u32 {
            0
        }
        fn call_drop(&mut self, _: u32, _: u32, _: u32) {}
        fn load(&self, _: Mem, _: u32) -> Option<u64> {
            None
        }
        fn store(&mut self, _: Mem, _: u32, _: u64) -> Option<()> {
            Some(())
        }
        fn read_bytes(&self, _: u32, _: u32) -> Option<Vec<u8>> {
            None
        }
        fn write_bytes(&mut self, _: u32, _: &[u8]) -> Option<()> {
            Some(())
        }
    }

    /// A backend that instantiates anything, for the cache's eviction order.
    struct Roomy;

    impl Backend for Roomy {
        fn instantiate(&mut self, _: &[u8], _: u32) -> Result<u32, i32> {
            Ok(0)
        }
        fn release(&mut self, _: u32, _: u32) {}
        fn state_alloc(&mut self, _: u32) -> Option<u32> {
            Some(16)
        }
        fn state_free(&mut self, _: u32) {}
        fn run_free(&mut self) {}
        fn run_chunk(&mut self, _: u32) -> Option<u32> {
            None
        }
        fn call_entry(&mut self, _: u32, _: u32, _: u32) -> Option<i32> {
            None
        }
        fn call_alloc(&mut self, _: u32, _: u32) -> u32 {
            0
        }
        fn call_drop(&mut self, _: u32, _: u32, _: u32) {}
        fn load(&self, _: Mem, _: u32) -> Option<u64> {
            None
        }
        fn store(&mut self, _: Mem, _: u32, _: u64) -> Option<()> {
            Some(())
        }
        fn read_bytes(&self, _: u32, _: u32) -> Option<Vec<u8>> {
            None
        }
        fn write_bytes(&mut self, _: u32, _: &[u8]) -> Option<()> {
            Some(())
        }
    }

    /// Eviction among modules no session holds goes by use: a module a session just opened or
    /// asked for again survives, the stalest goes (1xSV57). Each round touches every key but one.
    #[test]
    fn eviction_spares_a_session_module_that_was_just_used() {
        let c = bench_check::check(
            "a.bench",
            "bench 1\nfn n() -> int { return 42 }\n",
            &bench_check::MemorySources::default(),
        );
        assert!(c.ok(), "{:?}", c.diagnostics);
        let ir = bench_ir::lower(&c, &["n"]).expect("lowers");
        let mut compiler = Compiler::new(Box::new(Roomy));
        let mut keys: Vec<String> = (0..CACHE_SIZE).map(|i| format!("session:{i}")).collect();
        for k in &keys {
            compiler.ensure_with(k, &ir, &["n"]).expect("made");
        }
        for round in 0..CACHE_SIZE {
            let stale = keys[round % keys.len()].clone();
            for k in keys.iter().filter(|k| **k != stale) {
                compiler.ensure_with(k, &ir, &["n"]).expect("a hit");
            }
            let fresh = format!("session:new{round}");
            compiler.ensure_with(&fresh, &ir, &["n"]).expect("made");
            assert!(
                !compiler.cache.contains_key(&stale),
                "round {round}: the stale module goes"
            );
            assert_eq!(compiler.cache.len(), CACHE_SIZE);
            keys.retain(|k| *k != stale);
            keys.push(fresh);
        }
    }

    fn scarce(full_for: u32, code: i32) -> (Compiler, Rc<Cell<u32>>, Program) {
        let c = bench_check::check(
            "a.bench",
            "bench 1\nfn n() -> int { return 42 }\n",
            &bench_check::MemorySources::default(),
        );
        assert!(c.ok(), "{:?}", c.diagnostics);
        let ir = bench_ir::lower(&c, &["n"]).expect("lowers");
        let instantiated = Rc::new(Cell::new(0));
        let backend = Scarce {
            full_for,
            code,
            instantiated: instantiated.clone(),
        };
        (Compiler::new(Box::new(backend)), instantiated, ir)
    }

    /// A refusal that is only about room now (no memory for the module's state) is asked again on
    /// the next run: it is not a fact about the program (qIDQrG).
    #[test]
    fn a_refusal_for_lack_of_memory_is_not_remembered() {
        let (mut compiler, instantiated, ir) = scarce(1, -1);
        let key = compiler.key(&ir, "n");
        assert!(matches!(compiler.ensure(&key, &ir, "n"), Err(Why::Resources(_))));
        assert_eq!(instantiated.get(), 0, "the first try never reached the instantiator");
        // Room is back: the second try gets as far as the instantiator, which refuses on its own.
        assert!(compiler.ensure(&key, &ir, "n").is_err());
        assert_eq!(instantiated.get(), 1, "the second try was made");
    }

    /// A refusal of the instantiator can be a full function table, which eviction frees: the same.
    #[test]
    fn a_refusal_of_the_instantiator_is_asked_again() {
        let (mut compiler, instantiated, ir) = scarce(0, -1);
        let key = compiler.key(&ir, "n");
        for n in 1..=2 {
            assert!(compiler.ensure(&key, &ir, "n").is_err());
            assert_eq!(instantiated.get(), n, "try {n} reached the instantiator");
        }
    }

    /// What must still be remembered: a program the lowering does not compile, and a module the
    /// page's instantiator says imports what the core lacks (code -2: a fact about the module).
    #[test]
    fn a_refusal_that_is_a_fact_about_the_program_is_remembered() {
        let (mut compiler, instantiated, ir) = scarce(0, -2);
        let key = compiler.key(&ir, "n");
        assert!(compiler.ensure(&key, &ir, "n").is_err());
        assert!(compiler.ensure(&key, &ir, "n").is_err());
        assert_eq!(instantiated.get(), 1, "the second try was answered from the cache");
        let (mut compiler, _, ir) = scarce(0, -1);
        let key = compiler.key(&ir, "no_such_entry");
        assert!(matches!(
            compiler.ensure(&key, &ir, "no_such_entry"),
            Err(Why::NotCompiled(_))
        ));
        assert!(compiler.refused.contains_key(&key), "a lowering refusal is cached");
    }

    /// A backend that only watches `Rc::strong_count` of a bridge while a bridged call runs: the
    /// record of a trap is written through `store`, which the bridge reaches from inside its call.
    struct Watch {
        bridge: Rc<Bridge>,
        seen: Vec<usize>,
    }

    impl Backend for Watch {
        fn instantiate(&mut self, _: &[u8], _: u32) -> Result<u32, i32> {
            unreachable!()
        }
        fn release(&mut self, _: u32, _: u32) {}
        fn state_alloc(&mut self, _: u32) -> Option<u32> {
            None
        }
        fn state_free(&mut self, _: u32) {}
        fn run_free(&mut self) {}
        fn run_chunk(&mut self, _: u32) -> Option<u32> {
            None
        }
        fn call_entry(&mut self, _: u32, _: u32, _: u32) -> Option<i32> {
            None
        }
        fn call_alloc(&mut self, _: u32, _: u32) -> u32 {
            0
        }
        fn call_drop(&mut self, _: u32, _: u32, _: u32) {}
        fn load(&self, _: Mem, _: u32) -> Option<u64> {
            Some(0)
        }
        fn store(&mut self, _: Mem, _: u32, _: u64) -> Option<()> {
            self.seen.push(Rc::strong_count(&self.bridge));
            Some(())
        }
        fn read_bytes(&self, _: u32, _: u32) -> Option<Vec<u8>> {
            None
        }
        fn write_bytes(&mut self, _: u32, _: &[u8]) -> Option<()> {
            None
        }
    }

    /// Compiled code that throws with a bridged call open never returns into `bridge_call`, so
    /// anything the call's frame owns is leaked: a clone of the module's `Rc<Bridge>` would stay
    /// counted forever and the module's bridge could never be freed. During the call the frame
    /// holds no count: the bridge is the one `Published` owns (and drops, throw or not).
    #[test]
    fn a_bridged_call_holds_no_count_of_the_bridge_in_its_frame() {
        let bridge = Rc::new(Bridge::new(&Program::default(), &bench_lir::Program::default()));
        let mut watch = Watch {
            bridge: bridge.clone(),
            seen: Vec::new(),
        };
        let published = Published::new(Some(bridge.clone()), 0, 0);
        // The test's two clones and `Published`'s own.
        let before = Rc::strong_count(&bridge);
        // A primitive the table lacks: the bridge records an internal error through `store`.
        bridge_call(&mut watch, 0, 0, 0, 0);
        assert!(!watch.seen.is_empty(), "the bridge never reached the backend");
        assert!(
            watch.seen.iter().all(|n| *n == before),
            "counts during the call {:?}, outside it {before}",
            watch.seen
        );
        drop(published);
        assert_eq!(Rc::strong_count(&bridge), before - 1, "Published let go of its count");
    }
}
