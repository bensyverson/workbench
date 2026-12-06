//! The compiled engine's host in the core's own wasm: the two imports the thin layer provides
//! (`instantiate`, `release`), the table calls (the one `unsafe`), the chunks of core memory the
//! module reads and writes, and the exports the module imports (`rt_chunk` and bench-math's
//! functions as `bench_math_<name>`). All of it is the page's wasm only: natively there is no
//! table to call through, and `wb bench run --engine lir` is the native compiled-code engine.

use bench_lir::Mem;
use bench_wasm::engine::{Backend, Compiler};
use std::cell::UnsafeCell;

#[link(wasm_import_module = "env")]
unsafe extern "C" {
    /// Compiles and instantiates the module at `bytes` and puts its exports in the core's table;
    /// the first slot, or a negative code. The thin layer's, synchronous, catching everything.
    fn instantiate(bytes: *const u8, len: usize, block: u32) -> i32;
    /// Clears `n` table slots from `first`.
    fn release(first: u32, n: u32);
    /// Calls the entry wrapper at table slot `slot` with `(args, result)`: its status, or
    /// [`THREW`] when it threw (a `RangeError` from the engine's stack). An exception must not
    /// cross the core: its borrows would stay held and every later call would panic.
    fn call(slot: u32, args: u32, result: u32) -> i32;
}

/// What the page's `call` returns when the compiled code threw; no wrapper returns it.
const THREW: i32 = -1;

/// A list of chunks with no borrow flag. A `RefCell`'s flag would stay set when compiled code
/// throws (a stack `RangeError` surfaces at any function entry, and a throw runs no destructors),
/// and every later access would panic; here there is nothing to leave set.
struct Chunks(UnsafeCell<Vec<Chunk>>);

impl Chunks {
    const fn new() -> Chunks {
        Chunks(UnsafeCell::new(Vec::new()))
    }

    #[allow(unsafe_code)]
    fn borrow(&self) -> &Vec<Chunk> {
        // SAFETY: the core is single-threaded, and every access is a short closure of this module
        // that calls nothing that reaches a chunk list again, so no `&mut` is live beside this.
        unsafe { &*self.0.get() }
    }

    #[allow(unsafe_code, clippy::mut_from_ref)]
    fn borrow_mut(&self) -> &mut Vec<Chunk> {
        // SAFETY: as `borrow`; the one `&mut` is used and dropped inside its closure.
        unsafe { &mut *self.0.get() }
    }
}

/// A block of the core's memory the compiled code reads and writes: owned here so its addresses
/// stay valid, found again by address so every access is bounds-checked in safe code.
struct Chunk {
    mem: Box<[u8]>,
    /// The 16-aligned start inside `mem`.
    skip: usize,
    len: usize,
}

impl Chunk {
    fn new(len: usize) -> Option<Chunk> {
        let total = len.checked_add(16)?;
        let mut v: Vec<u8> = Vec::new();
        v.try_reserve_exact(total).ok()?;
        v.resize(total, 0);
        let mem = v.into_boxed_slice();
        let skip = (16 - (mem.as_ptr() as usize % 16)) % 16;
        Some(Chunk { mem, skip, len })
    }
    fn addr(&self) -> u32 {
        (self.mem.as_ptr() as usize + self.skip) as u32
    }
    fn slice(&self, addr: u32, len: u32) -> Option<std::ops::Range<usize>> {
        let off = (addr as usize).checked_sub(self.addr() as usize)?;
        let end = off.checked_add(len as usize)?;
        (end <= self.len).then(|| self.skip + off..self.skip + end)
    }
}

thread_local! {
    /// The run's chunks: what `rt_chunk` handed the module and the host's own.
    static RUN: Chunks = const { Chunks::new() };
    /// A module's state (run block and constants image), until it is evicted.
    static STATE: Chunks = const { Chunks::new() };
}

fn zero_chunk(list: &'static std::thread::LocalKey<Chunks>, bytes: u32) -> Option<u32> {
    let c = Chunk::new(bytes as usize)?;
    let addr = c.addr();
    list.with(|l| l.borrow_mut().push(c));
    Some(addr)
}

/// The module's `rt_chunk(min) -> address` (0 when out of memory).
#[unsafe(no_mangle)]
pub extern "C" fn rt_chunk(min: u32) -> u32 {
    zero_chunk(&RUN, min.max(bench_lir::region::MIN_CHUNK)).unwrap_or(0)
}

/// The module's `rt_prim(prim, site, args, result) -> status`: the primitive bridge (bench-lir's
/// one implementation, through bench-wasm's engine) over this core's memory and table, for a
/// bench-rt primitive compiled code does not lower natively. It reaches the running module only
/// through the context the engine publishes for the call, so no borrow is held across it.
#[unsafe(no_mangle)]
pub extern "C" fn rt_prim(prim: u32, site: u32, args: u32, result: u32) -> i32 {
    bench_wasm::engine::bridge_call(&mut WasmBackend, prim, site, args, result)
}

macro_rules! math1 {
    ($($export:ident => $f:path),* $(,)?) => {$(
        #[allow(non_snake_case, reason = "the export is named by the Bench function")]
        #[unsafe(no_mangle)]
        pub extern "C" fn $export(x: f64) -> f64 { $f(x) }
    )*};
}
macro_rules! math2 {
    ($($export:ident => $f:path),* $(,)?) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $export(x: f64, y: f64) -> f64 { $f(x, y) }
    )*};
}
math1! {
    bench_math_exp => bench_math::exp, bench_math_log => bench_math::log,
    bench_math_sin => bench_math::sin, bench_math_cos => bench_math::cos,
    bench_math_tan => bench_math::tan, bench_math_sign => bench_math::sign,
    bench_math_roundHalfUp => bench_math::round_half_up,
    bench_math_roundHalfAway => bench_math::round_half_away,
    bench_math_roundHalfEven => bench_math::round_half_even,
}
math2! {
    bench_math_atan2 => bench_math::atan2, bench_math_pow => bench_math::pow,
    bench_math_hypot => bench_math::hypot, bench_math_fmod => fmod,
}

fn fmod(x: f64, y: f64) -> f64 {
    x % y
}

#[unsafe(no_mangle)]
pub extern "C" fn bench_math_hypot3(x: f64, y: f64, z: f64) -> f64 {
    bench_math::hypot3(x, y, z)
}

/// A table slot as the function pointer type `F` (a wasm function pointer is its table index).
///
/// # Safety
/// The slot must hold an export whose wasm signature is `F`'s: a mismatch traps in `call_indirect`
/// (an exception out of the core, which the page counts as a panic), it is not silent.
unsafe fn at<F: Copy>(slot: u32) -> F {
    assert_eq!(std::mem::size_of::<F>(), std::mem::size_of::<usize>());
    // SAFETY: a function pointer on wasm32 is a table index of the pointer's size; the caller
    // vouches for the signature.
    unsafe { std::mem::transmute_copy::<usize, F>(&(slot as usize)) }
}

/// The core's side of a compiled run, over the page's `instantiate` and `release`.
pub struct WasmBackend;

impl WasmBackend {
    /// A compiler over this backend. Instantiate only where the page provides the two imports.
    pub fn compiler() -> Compiler {
        Compiler::new(Box::new(WasmBackend))
    }
}

thread_local! {
    /// Which list and chunk the last access found: the next one is usually in it too (an args
    /// area, a string and the run block all live in a module's state), so it is tried first. A
    /// stale index only misses: every hit is checked against the chunk's own bounds.
    static LAST: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

const LISTS: [&std::thread::LocalKey<Chunks>; 2] = [&RUN, &STATE];

fn find<R>(addr: u32, len: u32, f: impl Fn(&Chunk, std::ops::Range<usize>) -> R) -> Option<R> {
    let (k, i) = LAST.with(std::cell::Cell::get);
    let hit = LISTS[k].with(|l| l.borrow().get(i).and_then(|c| c.slice(addr, len).map(|r| f(c, r))));
    if hit.is_some() {
        return hit;
    }
    for (k, list) in LISTS.iter().enumerate() {
        let hit = list.with(|l| {
            l.borrow()
                .iter()
                .enumerate()
                .find_map(|(i, c)| c.slice(addr, len).map(|r| (i, f(c, r))))
        });
        if let Some((i, r)) = hit {
            LAST.with(|h| h.set((k, i)));
            return Some(r);
        }
    }
    None
}

fn find_mut<R>(addr: u32, len: u32, f: impl FnOnce(&mut [u8]) -> R) -> Option<R> {
    let mut f = Some(f);
    let (k, i) = LAST.with(std::cell::Cell::get);
    let hit = LISTS[k].with(|l| {
        l.borrow_mut()
            .get_mut(i)
            .and_then(|c| c.slice(addr, len).map(|r| (f.take().expect("once"))(&mut c.mem[r])))
    });
    if hit.is_some() {
        return hit;
    }
    for (k, list) in LISTS.iter().enumerate() {
        let hit = list.with(|l| {
            l.borrow_mut().iter_mut().enumerate().find_map(|(i, c)| {
                c.slice(addr, len)
                    .map(|r| (i, (f.take().expect("once"))(&mut c.mem[r])))
            })
        });
        if let Some((i, r)) = hit {
            LAST.with(|h| h.set((k, i)));
            return Some(r);
        }
    }
    None
}

impl Backend for WasmBackend {
    fn instantiate(&mut self, bytes: &[u8], block: u32) -> Result<u32, i32> {
        // SAFETY: the page's import reads `len` bytes at `bytes` before it returns and keeps none.
        let r = unsafe { instantiate(bytes.as_ptr(), bytes.len(), block) };
        if r < 0 { Err(r) } else { Ok(r as u32) }
    }
    fn release(&mut self, first: u32, n: u32) {
        // SAFETY: an import of plain integers.
        unsafe { release(first, n) }
    }
    fn state_alloc(&mut self, bytes: u32) -> Option<u32> {
        zero_chunk(&STATE, bytes)
    }
    fn state_free(&mut self, addr: u32) {
        STATE.with(|l| l.borrow_mut().retain(|c| c.addr() != addr));
    }
    fn run_free(&mut self) {
        RUN.with(|l| l.borrow_mut().clear());
    }
    fn run_chunk(&mut self, min: u32) -> Option<u32> {
        zero_chunk(&RUN, min)
    }
    fn call_entry(&mut self, slot: u32, args: u32, result: u32) -> Option<i32> {
        // SAFETY: an import of plain integers; the page's `call` runs slot 0 of a module's
        // exports, its entry wrapper `(i32, i32) -> i32`, and catches a throw.
        let status = unsafe { call(slot, args, result) };
        (status != THREW).then_some(status)
    }
    fn call_alloc(&mut self, slot: u32, size: u32) -> u32 {
        // SAFETY: slot 1 of a module's exports is the prelude's `rt_alloc`, `(i32) -> i32`.
        let f: extern "C" fn(u32) -> u32 = unsafe { at(slot) };
        f(size)
    }
    fn call_drop(&mut self, slot: u32, address: u32, heap: u32) {
        // SAFETY: slot 2 of a module's exports is the prelude's `rt_drop`, `(i32, i32) -> ()`.
        let f: extern "C" fn(u32, u32) = unsafe { at(slot) };
        f(address, heap)
    }
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        find(addr, mem.bytes(), |c, r| {
            let b = &c.mem[r];
            let mut raw = [0u8; 8];
            raw[..b.len()].copy_from_slice(b);
            let v = u64::from_le_bytes(raw);
            match mem {
                Mem::I8S => v as u8 as i8 as i32 as u32 as u64,
                Mem::I16S => v as u16 as i16 as i32 as u32 as u64,
                _ => v,
            }
        })
    }
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        find_mut(addr, mem.bytes(), |s| {
            s.copy_from_slice(&bits.to_le_bytes()[..mem.bytes() as usize])
        })
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        find(addr, len, |c, r| c.mem[r].to_vec())
    }
    fn read_block(&self, at: u32, items_at: u32, unit: u32) -> Option<(u32, Vec<u8>)> {
        // The header, then the items, from the one chunk the block lies in: one search.
        let header = at.checked_add(4)?;
        find(at, items_at, |c, _| {
            let r = c.slice(header, 4)?;
            let n = u32::from_le_bytes(c.mem[r].try_into().ok()?);
            let r = c.slice(at.checked_add(items_at)?, n.checked_mul(unit)?)?;
            Some((n, c.mem[r].to_vec()))
        })?
    }
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        find_mut(addr, bytes.len() as u32, |s| s.copy_from_slice(bytes))
    }
}
