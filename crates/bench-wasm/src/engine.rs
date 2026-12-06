//! The compiled engine: a program lowered, encoded, instantiated through a [`Backend`] and run by
//! calling its entry through the core's own function table. Everything here is safe Rust over the
//! backend's small surface; the one `unsafe` (a slot to a function pointer) is the backend's, in
//! `wb-wasm`. The shared codec writes arguments and reads results, as the LIR engine's does, and
//! the run block gives the counts and the trap.
//!
//! A program the lowering refuses, a module that will not instantiate, or a depth budget over the
//! measured ceiling runs on the IR interpreter instead, per program, and the run says why.

use crate::encode;
use bench_check::{Checked, FileId};
use bench_ir::Program;
use bench_lir::codec::{Codec, CodecMem, place_data};
use bench_lir::layout::align_up;
use bench_lir::lower::NotCompiled;
use bench_lir::lower::{entry_abi, lower_at};
use bench_lir::run_block as rb;
use bench_lir::{FuncId, Mem};
use bench_rt::{Budget, Counts, Engine, Execution, Internal, Outcome, RunError, Trap, Val};
use std::collections::HashMap;
use std::rc::Rc;
use wb_base::{Span, sha256_hex};

/// The emitter's version: part of every cache key, so a changed lowering or encoder never serves
/// an older module. Bump it with any change to either.
pub const EMITTER_VERSION: u32 = 1;
/// How many modules the cache keeps before it releases the least recently used one.
pub const CACHE_SIZE: usize = 8;
/// The deepest depth budget the compiled engine runs: compiled frames live on the wasm engine's
/// own stack, which the core cannot measure, so a deeper budget runs on the IR interpreter, whose
/// frames are on the heap. Measured per engine by `node scripts/compiled-depth/measure.mjs`: V8 in
/// node 26.13.1 ran 41,250 deep on the main thread (about a megabyte of stack, like a browser's
/// Worker) and 164,500 in a Worker with node's 4 MB; this is a tenth of the smaller, since other
/// engines and unoptimized code use more per frame (2026-12-06).
pub const DEPTH_CEILING: u32 = 4_000;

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
    /// `(args address, result address) -> status`: the entry wrapper at `slot`.
    fn call_entry(&mut self, slot: u32, args: u32, result: u32) -> i32;
    /// `rt_alloc(size) -> address` at `slot`.
    fn call_alloc(&mut self, slot: u32, size: u32) -> u32;
    /// `rt_drop(address, heap id)` at `slot`.
    fn call_drop(&mut self, slot: u32, address: u32, heap: u32);
    fn load(&self, mem: Mem, addr: u32) -> Option<u64>;
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()>;
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>>;
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()>;
}

/// Why a program ran on the IR interpreter.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// The lowering does not compile a form of it.
    NotCompiled(String),
    /// The module would not be made or instantiated (a code: the encoder's or the thin layer's).
    Instantiate(String),
    /// The depth budget is over the compiled ceiling.
    Depth { budget: u32, ceiling: u32 },
}

impl std::fmt::Display for Why {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Why::NotCompiled(s) => write!(f, "{s}"),
            Why::Instantiate(s) => write!(f, "the module did not instantiate: {s}"),
            Why::Depth { budget, ceiling } => {
                write!(f, "the depth budget {budget} is over the compiled ceiling {ceiling}")
            }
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
struct Module {
    first: u32,
    slots: u32,
    state: u32,
    block: u32,
    prog: Rc<bench_lir::Program>,
    heaps: Vec<bench_ir::TypeId>,
    abi: bench_lir::lower::EntryAbi,
    used: u64,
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
    backend: Box<dyn Backend>,
    cache: HashMap<String, Module>,
    tick: u64,
    stats: CacheStats,
    ceiling: u32,
}

/// The cache key of an entry of a program: the emitter's version and the printed IR with every
/// expression's span, which covers everything the module depends on: a trap site is an expression's
/// place, so two programs that print alike without spans must not share a module. `wb-run`'s build
/// key replaces it when it lands.
pub fn cache_key(ir: &Program, entry: &str) -> String {
    let printed = bench_ir::print_program_with(ir, &bench_ir::PrintOptions { expr_spans: true });
    sha256_hex(format!("{EMITTER_VERSION}\n{entry}\n{printed}").as_bytes())
}

fn internal() -> RunError {
    RunError::Internal(Internal {
        file: FileId(0),
        span: Span::new(0, 0),
    })
}

struct Mem2<'b> {
    b: &'b mut dyn Backend,
    alloc: u32,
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
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.b.write_bytes(addr, bytes)
    }
}

impl Compiler {
    pub fn new(backend: Box<dyn Backend>) -> Compiler {
        Compiler {
            backend,
            cache: HashMap::new(),
            tick: 0,
            stats: CacheStats::default(),
            ceiling: DEPTH_CEILING,
        }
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

    /// The first table slot a cached module of `ir`'s `entry` holds, if it is cached.
    pub fn slot_of(&self, ir: &Program, entry: &str) -> Option<u32> {
        self.cache.get(&cache_key(ir, entry)).map(|m| m.first)
    }

    /// Runs `entry` of `ir` (lowered from `c`) compiled, or on the IR interpreter and says why.
    pub fn run(&mut self, c: &Checked, ir: &Program, entry: &str, args: Vec<Val>, budget: Budget) -> Ran {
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
        let key = cache_key(ir, entry);
        if let Err(why) = self.ensure(&key, ir, entry) {
            return interpret(c, ir, entry, args, budget, why);
        }
        let Some(m) = self.cache.get_mut(&key) else {
            let why = Why::Instantiate("the module was evicted".into());
            return interpret(c, ir, entry, args, budget, why);
        };
        self.tick += 1;
        m.used = self.tick;
        let execution = run_module(self.backend.as_mut(), m, c, ir, entry, args, budget);
        Ran {
            execution,
            used: Used::Compiled,
        }
    }

    fn ensure(&mut self, key: &str, ir: &Program, entry: &str) -> Result<(), Why> {
        if self.cache.contains_key(key) {
            self.stats.hits += 1;
            return Ok(());
        }
        self.stats.misses += 1;
        let module = self.make(ir, entry)?;
        while self.cache.len() >= CACHE_SIZE {
            let oldest = self.cache.iter().min_by_key(|(_, m)| m.used).map(|(k, _)| k.clone());
            let Some(m) = oldest.and_then(|k| self.cache.remove(&k)) else {
                break;
            };
            self.backend.release(m.first, m.slots);
            self.backend.state_free(m.state);
            self.stats.evicted += 1;
        }
        self.cache.insert(key.to_string(), module);
        Ok(())
    }

    /// Lowers, encodes and instantiates. The constants image is the core's to write: the
    /// lowering is told where, a chunk this module owns with the run block ahead of the image.
    fn make(&mut self, ir: &Program, entry: &str) -> Result<Module, Why> {
        let not = |n: NotCompiled| Why::NotCompiled(n.to_string());
        // The image's size does not depend on its base, so the first lowering finds it out.
        let first = lower_at(ir, &[entry], 0).map_err(not)?;
        let head = align_up(rb::SIZE, 16);
        let state = self
            .backend
            .state_alloc(head + first.data.len() as u32)
            .ok_or_else(|| Why::Instantiate("no memory for the module's state".into()))?;
        let prog = if first.data.is_empty() {
            first
        } else {
            match lower_at(ir, &[entry], state + head) {
                Ok(p) => p,
                Err(e) => {
                    self.backend.state_free(state);
                    return Err(not(e));
                }
            }
        };
        let built = self.build(&prog, ir, entry, state, head);
        if built.is_err() {
            self.backend.state_free(state);
        }
        built
    }

    fn build(
        &mut self,
        prog: &bench_lir::Program,
        ir: &Program,
        entry: &str,
        state: u32,
        head: u32,
    ) -> Result<Module, Why> {
        let bad = |what: &str| Why::Instantiate(what.to_string());
        let fid = ir.entries.iter().find(|(n, _)| n == entry).map(|(_, f)| *f);
        let abi = fid
            .and_then(|f| entry_abi(ir, f).ok())
            .ok_or_else(|| bad("no entry signature"))?;
        let wrapper = prog
            .find_func(&format!("entry${entry}"))
            .ok_or_else(|| bad("no entry wrapper"))?;
        let rt = prog.runtime.clone().ok_or_else(|| bad("no runtime"))?;
        let entries: [FuncId; 3] = [wrapper, rt.alloc, rt.drop];
        let bytes = encode(prog, &entries).map_err(|e| Why::Instantiate(format!("encode: {e:?}")))?;
        let mut mem = Mem2 {
            b: self.backend.as_mut(),
            alloc: 0,
        };
        place_data(&mut mem, state + head, &prog.data).ok_or_else(|| bad("the image does not fit"))?;
        let first = self
            .backend
            .instantiate(&bytes, state)
            .map_err(|code| Why::Instantiate(format!("code {code}")))?;
        Ok(Module {
            first,
            slots: entries.len() as u32,
            state,
            block: state,
            prog: Rc::new(prog.clone()),
            heaps: prog.heaps.iter().map(|h| h.ty).collect(),
            abi,
            used: 0,
        })
    }
}

impl Drop for Compiler {
    fn drop(&mut self) {
        for (_, m) in self.cache.drain() {
            self.backend.release(m.first, m.slots);
            self.backend.state_free(m.state);
        }
    }
}

/// The IR interpreter's run of `entry`, with the reason it ran there.
pub fn interpret(c: &Checked, ir: &Program, entry: &str, args: Vec<Val>, budget: Budget, why: Why) -> Ran {
    let used = Used::Interpreted(why);
    let execution = match bench_ir::interp::Interp::new(ir) {
        Ok(it) => it.with_checked(c).execute(entry, args, budget),
        Err(_) => Execution {
            result: Err(internal()),
            counts: Counts::default(),
        },
    };
    Ran { execution, used }
}

/// One call of a module's entry: the codec writes the arguments, the wrapper runs, the run block
/// and the result area are read back, and what was read out is released.
fn run_module(
    b: &mut dyn Backend,
    m: &Module,
    c: &Checked,
    ir: &Program,
    entry: &str,
    args: Vec<Val>,
    budget: Budget,
) -> Execution {
    let fail = |e: RunError| Execution {
        result: Err(e),
        counts: Counts::default(),
    };
    let Some(idx) = ir.entries.iter().position(|(n, _)| n == entry) else {
        return fail(RunError::NoSuchFunction(entry.to_string()));
    };
    let Some(func) = ir.funcs.get(ir.entries[idx].1.index()) else {
        return fail(RunError::NoSuchFunction(entry.to_string()));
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
        return fail(RunError::Arity {
            expected: func.params.len(),
            got: args.len(),
        });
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
        return fail(internal());
    }
    let res_off = align_up(abi.args_size, 16);
    let Some(base) = b.run_chunk(res_off + abi.result_size + 16) else {
        b.run_free();
        return fail(internal());
    };
    let res_at = base + res_off;
    let codec = Codec { types: &ir.types };
    let (wrapper, alloc, drop) = (m.first, m.first + 1, m.first + 2);
    if b.store(Mem::I32, base, args.len() as u64).is_none() {
        b.run_free();
        return fail(internal());
    }
    for (v, (ty, off)) in args.iter().zip(&abi.params) {
        let mut mm = Mem2 { b: &mut *b, alloc };
        if codec.write(&mut mm, *ty, v, base + off).is_none() {
            b.run_free();
            return fail(internal());
        }
    }
    let status = b.call_entry(wrapper, base, res_at);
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
        let mut inouts = Vec::new();
        for (i, t, off) in &abi.inouts {
            if let Some(v) = read(*t, *off, b) {
                inouts.push((*i, v));
            }
        }
        // What was read out is released; a block still live after that leaked.
        for (ty, p) in std::mem::take(&mut owned) {
            if let Some(h) = m.heaps.iter().position(|t| *t == ty) {
                b.call_drop(drop, p, h as u32);
            }
        }
    }
    b.run_free();
    Execution { result, counts }
}

/// A [`Compiler`] as a bench-rt [`Engine`] over one program and its checked source.
pub struct CompiledEngine<'a> {
    pub compiler: &'a mut Compiler,
    pub checked: &'a Checked,
    pub ir: &'a Program,
    /// How the last call ran.
    pub used: Option<Used>,
}

impl Engine for CompiledEngine<'_> {
    fn execute(&mut self, entry: &str, args: Vec<Val>, budget: Budget) -> Execution {
        let r = self.compiler.run(self.checked, self.ir, entry, args, budget);
        self.used = Some(r.used);
        r.execution
    }
}
