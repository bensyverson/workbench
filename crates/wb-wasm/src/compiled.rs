//! The compiled engine's host in the core's own wasm: the two imports the thin layer provides
//! (`instantiate`, `release`), the table calls (the one `unsafe`), the chunks of core memory the
//! module reads and writes, and the exports the module imports (`rt_chunk` and bench-math's
//! functions as `bench_math_<name>`). All of it is the page's wasm only: natively there is no
//! table to call through, and `wb bench run --engine lir` is the native compiled-code engine.

use crate::chunk_index::AddrIndex;
use bench_lir::Mem;
use bench_wasm::engine::{Backend, Compiler};
use bench_wasm::meter::MemMeter;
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
struct Chunks(UnsafeCell<Vec<Chunk>>, UnsafeCell<AddrIndex>);

impl Chunks {
    const fn new() -> Chunks {
        Chunks(UnsafeCell::new(Vec::new()), UnsafeCell::new(AddrIndex::new()))
    }

    /// Adds a chunk, and indexes it by address.
    fn push(&self, c: Chunk) {
        let list = self.borrow_mut();
        // SAFETY: as `borrow`; the index is touched only inside these short methods.
        #[allow(unsafe_code)]
        unsafe { &mut *self.1.get() }.insert(c.addr(), list.len() as u32);
        list.push(c);
    }

    fn clear(&self) {
        self.borrow_mut().clear();
        // SAFETY: as `push`.
        #[allow(unsafe_code)]
        unsafe { &mut *self.1.get() }.clear();
    }

    /// Keeps the chunks `keep` says, and indexes the rest again (their places moved).
    fn retain(&self, keep: impl FnMut(&Chunk) -> bool) {
        let list = self.borrow_mut();
        list.retain(keep);
        // SAFETY: as `push`.
        #[allow(unsafe_code)]
        let ix = unsafe { &mut *self.1.get() };
        ix.rebuild(list.iter().enumerate().map(|(i, c)| (c.addr(), i as u32)));
    }

    /// The place of the one chunk that can hold `addr` (its end is the caller's to check).
    fn locate(&self, addr: u32) -> Option<usize> {
        // SAFETY: as `push`.
        #[allow(unsafe_code)]
        unsafe { &*self.1.get() }.at(addr).map(|i| i as usize)
    }

    #[allow(unsafe_code)]
    fn borrow(&self) -> &Vec<Chunk> {
        // SAFETY: the core is single-threaded, and every access is a short closure of this module
        // that calls nothing that reaches a chunk list again, so no `&mut` is live beside this.
        // That includes the closures a caller lends to `with_block`: the trait
        // makes them copy from the slice they are handed and gives them no way to the memory.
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
    /// The session region the chunk belongs to (`KEEP` only); 0 for the run's and a state's.
    owner: u32,
}

impl Chunk {
    fn new(len: usize) -> Option<Chunk> {
        let total = len.checked_add(16)?;
        let mut v: Vec<u8> = Vec::new();
        v.try_reserve_exact(total).ok()?;
        v.resize(total, 0);
        let mem = v.into_boxed_slice();
        let skip = (16 - (mem.as_ptr() as usize % 16)) % 16;
        Some(Chunk {
            mem,
            skip,
            len,
            owner: 0,
        })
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
    /// The chunks of session regions: they survive every run's `run_free`, each until its
    /// region is freed (`Backend::region_free`).
    static KEEP: Chunks = const { Chunks::new() };
    /// The region `rt_chunk` and `run_chunk` serve now: 0 is the run's own list.
    static OWNER: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static REGIONS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// The running run's memory meter, when its compiler holds a memory limit.
    static METER: std::cell::Cell<Option<MemMeter>> = const { std::cell::Cell::new(None) };
}

/// Whether the run's meter has room for a chunk of `min` bytes (always, with no meter). A chunk
/// counted and then not allocated needs no giving back: the refusal ends the run.
fn metered(min: u32) -> bool {
    METER.with(|m| {
        let Some(mut meter) = m.get() else {
            return true;
        };
        let fits = meter.chunk(min).is_some();
        m.set(Some(meter));
        fits
    })
}

fn zero_chunk(list: &'static std::thread::LocalKey<Chunks>, bytes: u32) -> Option<u32> {
    let c = Chunk::new(bytes as usize)?;
    let addr = c.addr();
    list.with(|l| l.push(c));
    Some(addr)
}

/// A chunk of the selected region, or of the run's when none is.
fn region_chunk(bytes: u32) -> Option<u32> {
    match OWNER.with(std::cell::Cell::get) {
        0 => metered(bytes).then(|| zero_chunk(&RUN, bytes)).flatten(),
        owner => {
            let mut c = Chunk::new(bytes as usize)?;
            c.owner = owner;
            let addr = c.addr();
            KEEP.with(|l| l.push(c));
            Some(addr)
        }
    }
}

/// The module's `rt_chunk(min) -> address` (0 when out of memory).
#[unsafe(no_mangle)]
pub extern "C" fn rt_chunk(min: u32) -> u32 {
    region_chunk(min.max(bench_lir::region::MIN_CHUNK)).unwrap_or(0)
}

/// The module's `rt_beat()`: a compiled tick's heartbeat, the same as an interpreter's (`bench_rt::beat`, which the
/// page's hook turns into a word to the page; project/2026-12-07-slow-workbench-design.md).
#[unsafe(no_mangle)]
pub extern "C" fn rt_beat() {
    bench_rt::beat();
}

/// The module's `rt_blob_size(hash, len)`: the blob reads' platform function (bench-wasm's
/// `blob_size` over this core's memory).
#[unsafe(no_mangle)]
pub extern "C" fn rt_blob_size(hash: u32, len: u32) -> i32 {
    bench_wasm::engine::blob_size(&WasmBackend, hash, len)
}

/// The module's `rt_blob_copy(hash, len, from, dst, n)`: `blob_copy` over this core's memory.
#[unsafe(no_mangle)]
pub extern "C" fn rt_blob_copy(hash: u32, len: u32, from: u32, dst: u32, n: u32) {
    bench_wasm::engine::blob_copy(&mut WasmBackend, hash, len, from, dst, n);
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
    bench_math_asin => bench_math::asin, bench_math_acos => bench_math::acos,
    bench_math_cbrt => bench_math::cbrt,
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

/// The access table's entry packs the list into its top two bits.
const LIST_SHIFT: u32 = 30;
/// How many pages (of [`PAGE`] bytes) the access table tells apart, a power of two.
const PAGES: usize = 256;
const PAGE: u32 = 4096;

thread_local! {
    /// Where the chunk of each page of the address space was last found: the list in the top bits,
    /// the chunk's place in it, plus one (0: unknown). An access reads its page's entry and goes
    /// straight to the chunk, with no search; a chunk is at least `MIN_CHUNK` (4 KiB, one page), so
    /// a page holds at most two chunks' ends and a page a chunk covers whole stays the same entry for
    /// every access inside it. A stale or shared entry only misses (the page's
    /// chunk is searched for and the entry rewritten): every hit is checked against the chunk's own
    /// bounds, so the table is a hint and cannot make an access wrong.
    static WHERE: [std::cell::Cell<u32>; PAGES] = const { [const { std::cell::Cell::new(0) }; PAGES] };
}

const LISTS: [&std::thread::LocalKey<Chunks>; 3] = [&RUN, &STATE, &KEEP];

/// The entry of `addr`'s page, as (list, place) when it holds one.
fn hint(addr: u32) -> (usize, usize, usize) {
    let page = (addr / PAGE) as usize % PAGES;
    let e = WHERE.with(|w| w[page].get());
    ((e >> LIST_SHIFT) as usize, (e & ((1 << LIST_SHIFT) - 1)) as usize, page)
}

fn remember(page: usize, k: usize, i: usize) {
    WHERE.with(|w| w[page].set(((k as u32) << LIST_SHIFT) | (i as u32 + 1)));
}

fn find<R>(addr: u32, len: u32, mut f: impl FnMut(&Chunk, std::ops::Range<usize>) -> R) -> Option<R> {
    let (k, place, page) = hint(addr);
    if let Some(i) = place.checked_sub(1) {
        let hit = LISTS[k].with(|l| l.borrow().get(i).and_then(|c| c.slice(addr, len).map(|r| f(c, r))));
        if hit.is_some() {
            return hit;
        }
    }
    for (k, list) in LISTS.iter().enumerate() {
        let hit = list.with(|l| {
            let i = l.locate(addr)?;
            let c = l.borrow().get(i)?;
            c.slice(addr, len).map(|r| (i, f(c, r)))
        });
        if let Some((i, r)) = hit {
            remember(page, k, i);
            return Some(r);
        }
    }
    None
}

fn find_mut<R>(addr: u32, len: u32, f: impl FnOnce(&mut [u8]) -> R) -> Option<R> {
    let mut f = Some(f);
    let (k, place, page) = hint(addr);
    if let Some(i) = place.checked_sub(1) {
        let hit = LISTS[k].with(|l| {
            l.borrow_mut()
                .get_mut(i)
                .and_then(|c| c.slice(addr, len).map(|r| (f.take().expect("once"))(&mut c.mem[r])))
        });
        if hit.is_some() {
            return hit;
        }
    }
    for (k, list) in LISTS.iter().enumerate() {
        let hit = list.with(|l| {
            let i = l.locate(addr)?;
            let c = l.borrow_mut().get_mut(i)?;
            c.slice(addr, len)
                .map(|r| (i, (f.take().expect("once"))(&mut c.mem[r])))
        });
        if let Some((i, r)) = hit {
            remember(page, k, i);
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
        STATE.with(|l| l.retain(|c| c.addr() != addr));
    }
    fn run_free(&mut self) {
        RUN.with(|l| l.clear());
        METER.with(|m| m.set(None));
    }
    fn run_chunk(&mut self, min: u32) -> Option<u32> {
        region_chunk(min)
    }
    fn set_run_memory(&mut self, data_end: u32, limit: u32) {
        METER.with(|m| m.set(Some(MemMeter::new(data_end, limit))));
    }
    fn region_open(&mut self) -> u32 {
        REGIONS.with(|r| {
            r.set(r.get() + 1);
            r.get()
        })
    }
    fn region_select(&mut self, id: u32) {
        OWNER.with(|o| o.set(id));
    }
    fn region_free(&mut self, id: u32) {
        KEEP.with(|l| l.retain(|c| c.owner != id));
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
        find(addr, mem.bytes(), |c, r| mem.decode(&c.mem[r]))
    }
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        find_mut(addr, mem.bytes(), |s| mem.encode(bits, s))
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
    fn with_block(&self, at: u32, items_at: u32, unit: u32, f: &mut dyn FnMut(u32, &[u8])) -> Option<()> {
        let header = at.checked_add(4)?;
        find(at, items_at, |c, _| {
            let r = c.slice(header, 4)?;
            let n = u32::from_le_bytes(c.mem[r].try_into().ok()?);
            let r = c.slice(at.checked_add(items_at)?, n.checked_mul(unit)?)?;
            f(n, &c.mem[r]);
            Some(())
        })?
    }
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        find_mut(addr, bytes.len() as u32, |s| s.copy_from_slice(bytes))
    }
}
