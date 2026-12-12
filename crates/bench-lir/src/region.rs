//! The interpreter's linear memory: a null guard, the run block, then the region's chunks. A chunk
//! never moves (its address is fixed once handed out) and all of them are freed together when the
//! next run begins, as the core frees a run's chunks when it ends or traps. Every access is
//! bounds-checked and gives `None` outside the memory, never a panic.

use bench_rt::{Budget, Counts, TrapKind};

use crate::lir::{Mem, SiteId};
use crate::run_block as rb;

/// Addresses below this are the null guard: an access there is a bug.
pub const NULL_GUARD: u32 = 16;
/// The run block's address in the interpreter's memory.
pub const RUN_BLOCK_AT: u32 = NULL_GUARD;
/// Where a program's constant image sits: just past the run block.
pub const DATA_BASE: u32 = (RUN_BLOCK_AT + rb::SIZE).next_multiple_of(16);
/// The fewest bytes a chunk has, on every engine (the interpreter, wasm, wasmi and C agree on it, so
/// their memory hashes do). Small, so a small Program fits a small device: at 64 KB every Program
/// needed 131 KB of an ESP32-C3's 155 KB (project/2026-12-10-esp32-c3-spike-findings.md).
pub const MIN_CHUNK: u32 = 4 << 10;
/// The default limit on the memory's size.
pub const DEFAULT_LIMIT: u32 = 1 << 30;

#[derive(Clone, Debug)]
pub struct Region {
    mem: Vec<u8>,
    chunks: Vec<(u32, u32)>,
    limit: u32,
    budget: Budget,
}

impl Default for Region {
    fn default() -> Self {
        Region::new(Budget::default())
    }
}

impl Region {
    /// A fresh memory with the run block set for `budget` and no chunks.
    pub fn new(budget: Budget) -> Region {
        let start = crate::align_up(RUN_BLOCK_AT + rb::SIZE, 16);
        let mut r = Region {
            mem: vec![0; start as usize],
            chunks: Vec::new(),
            limit: DEFAULT_LIMIT,
            budget,
        };
        let b = RUN_BLOCK_AT;
        r.write_u64(b + rb::STEPS_LEFT, budget.steps);
        r.write_u64(b + rb::CELLS_LEFT, budget.cells);
        r.write_u32(b + rb::DEPTH_LIMIT, budget.depth);
        r.write_u32(b + rb::HELD, u32::MAX);
        r
    }

    /// Places a program's constant image at [`DATA_BASE`] (before any chunk).
    pub fn place_data(&mut self, image: &[u8]) {
        let end = (DATA_BASE as usize + image.len()).next_multiple_of(16);
        if self.mem.len() < end {
            self.mem.resize(end, 0);
        }
        self.mem[DATA_BASE as usize..DATA_BASE as usize + image.len()].copy_from_slice(image);
    }

    /// Caps the memory at `bytes`; a chunk past it is refused.
    pub fn with_limit(mut self, bytes: u32) -> Region {
        self.limit = bytes;
        self
    }

    pub fn run_block(&self) -> u32 {
        RUN_BLOCK_AT
    }

    /// The bytes of memory in use: the null guard, the run block, the constants and every chunk.
    pub fn size(&self) -> u32 {
        self.mem.len() as u32
    }

    /// The chunks handed out, as (address, length), in order.
    pub fn chunks(&self) -> &[(u32, u32)] {
        &self.chunks
    }

    /// A new chunk of at least `min` bytes (at least [`MIN_CHUNK`]), zeroed and 16-aligned: the
    /// core's `rt_chunk`. `None` past the limit.
    pub fn chunk(&mut self, min: u32) -> Option<u32> {
        let len = min.max(MIN_CHUNK).checked_next_multiple_of(16)?;
        let at = (self.mem.len() as u32).checked_next_multiple_of(16)?;
        let end = at.checked_add(len)?;
        if end > self.limit {
            return None;
        }
        self.mem.resize(end as usize, 0);
        self.chunks.push((at, len));
        Some(at)
    }

    fn range(&self, addr: u32, len: u32) -> Option<std::ops::Range<usize>> {
        let end = addr.checked_add(len)?;
        (addr >= NULL_GUARD && end as usize <= self.mem.len()).then_some(addr as usize..end as usize)
    }

    /// The whole memory from address 0, as a host that reads it in place (a C walker) sees it.
    pub fn as_bytes(&self) -> &[u8] {
        &self.mem
    }

    pub fn bytes(&self, addr: u32, len: u32) -> Option<&[u8]> {
        self.range(addr, len).map(|r| &self.mem[r])
    }

    pub fn bytes_mut(&mut self, addr: u32, len: u32) -> Option<&mut [u8]> {
        self.range(addr, len).map(|r| &mut self.mem[r])
    }

    /// Reads `mem` at `addr` as the bits of its scalar (an `i32` sign- or zero-extended to 32
    /// bits, then held in the low half).
    pub fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        Some(mem.decode(self.bytes(addr, mem.bytes())?))
    }

    /// Writes the low `mem.bytes()` bytes of `bits` at `addr`.
    pub fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        mem.encode(bits, self.bytes_mut(addr, mem.bytes())?);
        Some(())
    }

    pub fn read_u32(&self, addr: u32) -> u32 {
        self.load(Mem::I32, addr).unwrap_or(0) as u32
    }
    pub fn write_u32(&mut self, addr: u32, v: u32) {
        let _ = self.store(Mem::I32, addr, u64::from(v));
    }
    pub fn read_u64(&self, addr: u32) -> u64 {
        self.load(Mem::I64, addr).unwrap_or(0)
    }
    pub fn write_u64(&mut self, addr: u32, v: u64) {
        let _ = self.store(Mem::I64, addr, v);
    }

    /// `memory.copy`: overlapping ranges copy as if through a buffer.
    pub fn copy(&mut self, dst: u32, src: u32, len: u32) -> Option<()> {
        let s = self.range(src, len)?;
        let d = self.range(dst, len)?;
        self.mem.copy_within(s, d.start);
        Some(())
    }

    pub fn fill(&mut self, dst: u32, byte: u8, len: u32) -> Option<()> {
        self.bytes_mut(dst, len)?.fill(byte);
        Some(())
    }

    fn field(&self, off: u32) -> u32 {
        self.read_u32(RUN_BLOCK_AT + off)
    }

    /// What the run counted: steps and cells from what is left of the budget, the peak depth.
    pub fn counts(&self) -> Counts {
        let b = RUN_BLOCK_AT;
        Counts {
            steps: self.budget.steps.wrapping_sub(self.read_u64(b + rb::STEPS_LEFT)),
            depth: self.field(rb::PEAK),
            cells: self.budget.cells.wrapping_sub(self.read_u64(b + rb::CELLS_LEFT)),
        }
    }

    /// The trap the run block records, if any: its kind and site.
    pub fn trap(&self) -> Option<(TrapKind, SiteId)> {
        rb::trap_kind(self.field(rb::TRAP_KIND)).map(|k| (k, SiteId(self.field(rb::TRAP_SITE))))
    }

    /// Value blocks allocated and not freed.
    pub fn live_blocks(&self) -> u32 {
        self.field(rb::LIVE)
    }

    /// Copies `Unique` made.
    pub fn copies(&self) -> u32 {
        self.field(rb::COPIES)
    }
}

/// A session reads its state from a region at rest, with no machine around it.
impl crate::codec::ReadMem for Region {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        Region::load(self, mem, addr)
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.bytes(addr, len).map(<[u8]>::to_vec)
    }
    fn read_block(&self, at: u32, items_at: u32, unit: u32) -> Option<(u32, Vec<u8>)> {
        let n = self.load(Mem::I32, at.checked_add(4)?)? as u32;
        let bytes = self.bytes(at.checked_add(items_at)?, n.checked_mul(unit)?)?;
        Some((n, bytes.to_vec()))
    }
    fn with_block(&self, at: u32, items_at: u32, unit: u32, f: &mut dyn FnMut(u32, &[u8])) -> Option<()> {
        let n = self.load(Mem::I32, at.checked_add(4)?)? as u32;
        f(n, self.bytes(at.checked_add(items_at)?, n.checked_mul(unit)?)?);
        Some(())
    }
}
