//! [`Be`], the compiled engine's backend over any wasmi context, and [`WasmiBackend`], the one over an
//! owned store. Everything the module's imports reach lives in the store's data ([`Host`]), so a host
//! function that gets a `Caller` builds a `Be` over it and serves the same operations the engine does
//! between calls.

use crate::arena::Arena;
use crate::imports;
use bench_lir::Mem;
use bench_wasm::engine::Backend;
use bench_wasm::meter::MemMeter;
use wasmi::{AsContextMut, Config, Engine, Extern, Func, Global, Memory, MemoryType, Module, Mutability, Store, Val};

/// A wasm page.
const PAGE: u64 = 65_536;
/// The memory the module starts with: its pages beyond are grown as chunks need them.
const START_PAGES: u32 = 32;
/// The most pages a memory can have under `u32` addresses (the last page's last byte is 4 GiB - 1).
const MAX_PAGES: u64 = 65_535;

/// What the host will give a module, and the engine's stack limits.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// The most memory chunks may reach, in bytes (rounded down to pages, between the starting 2 MiB and 4 GiB).
    /// A request past it is refused as out of memory, which a program sees as the page's would.
    pub memory_bytes: u64,
    /// How many wasm frames may nest before wasmi traps. Compiled frames live on wasmi's own stack, not the
    /// host's, so this bounds memory, not a crash; the depth rule keeps real programs far under it.
    pub call_depth: usize,
    /// The value stack's most bytes before wasmi traps.
    pub stack_bytes: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            memory_bytes: 2 << 30,
            call_depth: 1 << 20,
            stack_bytes: 256 << 20,
        }
    }
}

/// Which list a chunk is on, as the page's backend keeps three.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The run's own: freed by [`Backend::run_free`].
    Run,
    /// A module's state: freed by [`Backend::state_free`].
    State,
    /// A session region's: freed by [`Backend::region_free`].
    Keep,
}

#[derive(Debug)]
struct Chunk {
    addr: u32,
    len: u32,
    kind: Kind,
    /// The region a `Keep` chunk belongs to; 0 otherwise.
    owner: u32,
}

/// The store's data: what the module's imports and the engine's calls share.
pub struct Host {
    /// The module's one linear memory, set when the backend is made.
    memory: Option<Memory>,
    /// The function table: slot `first + i` is a module's `i`th function export; released slots are `None`.
    table: Vec<Option<Func>>,
    arena: Arena,
    chunks: Vec<Chunk>,
    /// The region `rt_chunk` and [`Backend::run_chunk`] serve now: 0 is the run's own list.
    owner: u32,
    regions: u32,
    /// The running run's memory meter, once the engine has set one (`Backend::set_run_memory`):
    /// the run's own chunks are refused past its limit, as the interpreter's region refuses.
    meter: Option<MemMeter>,
}

impl Host {
    fn new(memory_bytes: u64) -> Host {
        Host {
            memory: None,
            table: Vec::new(),
            arena: Arena::new(memory_bytes),
            chunks: Vec::new(),
            owner: 0,
            regions: 0,
            meter: None,
        }
    }

    /// Where `n` consecutive slots are free: the first hole that fits, else the end.
    fn place(&mut self, funcs: Vec<Func>) -> u32 {
        let n = funcs.len();
        let mut run = 0;
        let mut at = self.table.len();
        for (i, slot) in self.table.iter().enumerate() {
            run = if slot.is_none() { run + 1 } else { 0 };
            if run == n {
                at = i + 1 - n;
                break;
            }
        }
        for (i, f) in funcs.into_iter().enumerate() {
            match self.table.get_mut(at + i) {
                Some(slot) => *slot = Some(f),
                None => self.table.push(Some(f)),
            }
        }
        at as u32
    }
}

/// The backend over a wasmi context: an owned [`Store`] (the engine's), or a `Caller` (a host function's).
pub struct Be<C: AsContextMut<Data = Host>> {
    ctx: C,
}

/// The backend the native host's [`bench_wasm::engine::Compiler`] holds: one store, one memory.
pub type WasmiBackend = Be<Store<Host>>;

impl Be<Store<Host>> {
    /// A backend with its own engine, store and memory.
    pub fn new(limits: Limits) -> WasmiBackend {
        let mut config = Config::default();
        config.set_max_recursion_depth(limits.call_depth);
        // The minimum stack is small by default and the maximum has to be at least that.
        config.set_max_stack_height(limits.stack_bytes.max(1 << 20));
        let engine = Engine::new(&config);
        let pages = (limits.memory_bytes / PAGE).clamp(u64::from(START_PAGES), MAX_PAGES);
        let mut store = Store::new(&engine, Host::new(pages * PAGE));
        // A fresh memory with a valid type cannot fail to exist; if it somehow did, every chunk request is refused
        // (`memory()` is `None`) and every run takes the interpreter's path.
        let memory = Memory::new(&mut store, MemoryType::new(START_PAGES, Some(pages as u32))).ok();
        store.data_mut().memory = memory;
        Be { ctx: store }
    }
}

impl<C: AsContextMut<Data = Host>> Be<C> {
    pub(crate) fn over(ctx: C) -> Be<C> {
        Be { ctx }
    }

    /// `f` on the store's data.
    fn with_host<R>(&mut self, f: impl FnOnce(&mut Host) -> R) -> R {
        let mut cx = self.ctx.as_context_mut();
        f(cx.data_mut())
    }

    fn memory(&self) -> Option<Memory> {
        self.ctx.as_context().data().memory
    }

    fn func_at(&self, slot: u32) -> Option<Func> {
        self.ctx.as_context().data().table.get(slot as usize).copied().flatten()
    }

    /// A zeroed chunk of `min` bytes on `kind`'s list (a region's, when one is selected and the kind is the run's).
    fn alloc(&mut self, kind: Kind, min: u32) -> Option<u32> {
        let memory = self.memory()?;
        let (kind, owner, taken) = self.with_host(|h| {
            let (kind, owner) = match (kind, h.owner) {
                (Kind::Run, 0) => (Kind::Run, 0),
                (Kind::Run, owner) => (Kind::Keep, owner),
                (kind, _) => (kind, 0),
            };
            // A chunk of the run's own list follows the interpreter's region (`Region::chunk`):
            // at least MIN_CHUNK bytes, and under the run's memory limit the meter refuses past
            // it before the arena sees the ask. A refusal ends the run (the prelude records the
            // `memory` trap), so a chunk counted but never handed out needs no giving back.
            let min = match kind {
                Kind::Run => {
                    let min = min.max(bench_lir::region::MIN_CHUNK);
                    let refused = match h.meter.as_mut() {
                        Some(meter) => meter.chunk(min).is_none(),
                        None => false,
                    };
                    if refused {
                        return (kind, owner, None);
                    }
                    min
                }
                _ => min,
            };
            (kind, owner, h.arena.take(min))
        });
        let taken = taken?;
        let have = memory.size(&self.ctx) * PAGE;
        if taken.end > have && memory.grow(&mut self.ctx, (taken.end - have).div_ceil(PAGE)).is_err() {
            self.with_host(|h| h.arena.give(taken.addr, taken.len));
            return None;
        }
        let start = taken.addr as usize;
        let range = start..start + taken.len as usize;
        match memory.data_mut(self.ctx.as_context_mut()).get_mut(range) {
            Some(bytes) => bytes.fill(0),
            None => {
                self.with_host(|h| h.arena.give(taken.addr, taken.len));
                return None;
            }
        }
        self.with_host(|h| {
            h.chunks.push(Chunk {
                addr: taken.addr,
                len: taken.len,
                kind,
                owner,
            })
        });
        Some(taken.addr)
    }

    /// Frees every chunk `gone` picks.
    fn free_where(&mut self, gone: impl Fn(&Chunk) -> bool) {
        self.with_host(|h| {
            let all = std::mem::take(&mut h.chunks);
            let (freed, kept): (Vec<Chunk>, Vec<Chunk>) = all.into_iter().partition(|c| gone(c));
            h.chunks = kept;
            for c in freed {
                h.arena.give(c.addr, c.len);
            }
        });
    }

    /// The module's `rt_chunk(min) -> address`: at least [`bench_lir::region::MIN_CHUNK`] bytes, or 0 when out of memory.
    pub(crate) fn chunk_for_module(&mut self, min: u32) -> u32 {
        self.alloc(Kind::Run, min.max(bench_lir::region::MIN_CHUNK))
            .unwrap_or(0)
    }

    fn bytes(&self, addr: u32, len: u32) -> Option<&[u8]> {
        let start = addr as usize;
        let end = start.checked_add(len as usize)?;
        self.memory()?.data(self.ctx.as_context()).get(start..end)
    }

    fn bytes_mut(&mut self, addr: u32, len: u32) -> Option<&mut [u8]> {
        let start = addr as usize;
        let end = start.checked_add(len as usize)?;
        let memory = self.memory()?;
        memory.data_mut(self.ctx.as_context_mut()).get_mut(start..end)
    }
}

impl<C: AsContextMut<Data = Host>> Backend for Be<C> {
    fn instantiate(&mut self, bytes: &[u8], block: u32) -> Result<u32, i32> {
        let engine = self.ctx.as_context().engine().clone();
        let module = Module::new(&engine, bytes).map_err(|_| -1)?;
        // The page answers -2 for a module that wants an import the core lacks, which the engine remembers
        // as a refusal; any other failure is -1 or -3 and is retried.
        if module.imports().any(|i| !imports::provides(i.module(), i.name())) {
            return Err(-2);
        }
        let memory = self.memory().ok_or(-1)?;
        let mut linker = imports::linker(&engine);
        let block = Global::new(&mut self.ctx, Val::I32(block as i32), Mutability::Const);
        linker.define("env", "memory", memory).map_err(|_| -1)?;
        linker.define("env", "block", block).map_err(|_| -1)?;
        let instance = linker.instantiate_and_start(&mut self.ctx, &module).map_err(|_| -3)?;
        let mut funcs = Vec::new();
        for export in module.exports().filter(|e| e.ty().func().is_some()) {
            funcs.push(
                instance
                    .get_export(&self.ctx, export.name())
                    .and_then(Extern::into_func)
                    .ok_or(-3)?,
            );
        }
        Ok(self.with_host(|h| h.place(funcs)))
    }

    fn release(&mut self, first: u32, n: u32) {
        self.with_host(|h| {
            for slot in h.table.iter_mut().skip(first as usize).take(n as usize) {
                *slot = None;
            }
            while h.table.last().is_some_and(Option::is_none) {
                h.table.pop();
            }
        });
    }

    fn state_alloc(&mut self, bytes: u32) -> Option<u32> {
        self.alloc(Kind::State, bytes)
    }

    fn state_free(&mut self, addr: u32) {
        self.free_where(|c| c.kind == Kind::State && c.addr == addr);
    }

    fn run_free(&mut self) {
        self.free_where(|c| c.kind == Kind::Run);
        // The run's meter ends with its chunks; the next run sets a new one (`set_run_memory`).
        self.with_host(|h| h.meter = None);
    }

    fn run_chunk(&mut self, min: u32) -> Option<u32> {
        self.alloc(Kind::Run, min)
    }

    fn set_run_memory(&mut self, data_end: u32, limit: u32) {
        self.with_host(|h| h.meter = Some(MemMeter::new(data_end, limit)));
    }

    fn region_open(&mut self) -> u32 {
        self.with_host(|h| {
            h.regions += 1;
            h.regions
        })
    }

    fn region_select(&mut self, id: u32) {
        self.with_host(|h| h.owner = id);
    }

    fn region_free(&mut self, id: u32) {
        self.free_where(|c| c.kind == Kind::Keep && c.owner == id);
    }

    fn call_entry(&mut self, slot: u32, args: u32, result: u32) -> Option<i32> {
        let f = self.func_at(slot)?.typed::<(i32, i32), i32>(&self.ctx).ok()?;
        // An error is a trap (a limit): the thin layer's `None`.
        f.call(&mut self.ctx, (args as i32, result as i32)).ok()
    }

    fn call_alloc(&mut self, slot: u32, size: u32) -> u32 {
        let Some(f) = self.func_at(slot).and_then(|f| f.typed::<i32, i32>(&self.ctx).ok()) else {
            return 0;
        };
        match f.call(&mut self.ctx, size as i32) {
            Ok(address) => address as u32,
            Err(_) => 0,
        }
    }

    fn call_drop(&mut self, slot: u32, address: u32, heap: u32) {
        let Some(f) = self
            .func_at(slot)
            .and_then(|f| f.typed::<(i32, i32), ()>(&self.ctx).ok())
        else {
            return;
        };
        // A drop that traps leaves a block of a run about to be freed whole.
        let _ = f.call(&mut self.ctx, (address as i32, heap as i32));
    }

    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        self.bytes(addr, mem.bytes()).map(|b| mem.decode(b))
    }

    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        mem.encode(bits, self.bytes_mut(addr, mem.bytes())?);
        Some(())
    }

    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.bytes(addr, len).map(<[u8]>::to_vec)
    }

    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.bytes_mut(addr, u32::try_from(bytes.len()).ok()?)?
            .copy_from_slice(bytes);
        Some(())
    }

    fn with_block(&self, at: u32, items_at: u32, unit: u32, f: &mut dyn FnMut(u32, &[u8])) -> Option<()> {
        let n = u32::from_le_bytes(self.bytes(at.checked_add(4)?, 4)?.try_into().ok()?);
        f(n, self.bytes(at.checked_add(items_at)?, n.checked_mul(unit)?)?);
        Some(())
    }
}
