//! The run block: the budgets' counters, the trap record and the heap's state, at one address in
//! the shared memory (an imported global in wasm, `#[repr(C)]` in the core), so compiled code, the
//! prelude and the core's bridge charge in one place. Every field is little-endian at the offset
//! named here; the table is in the README.

use crate::lir::Mem;
use bench_rt::TrapKind;

/// Steps left before a `steps` trap (`u64`; wraps below zero on the trapping step).
pub const STEPS_LEFT: u32 = 0;
/// Cells left before a `cells` trap (`u64`; wraps like `STEPS_LEFT`).
pub const CELLS_LEFT: u32 = 8;
/// The current call depth (`u32`).
pub const DEPTH: u32 = 16;
/// The deepest the depth has been this run (`u32`).
pub const PEAK: u32 = 20;
/// The depth budget (`u32`).
pub const DEPTH_LIMIT: u32 = 24;
/// The held count of an open `Hold` (`i32`), or -1 when none is open.
pub const HELD: u32 = 28;
/// The trap's kind ([`trap_code`]; 0 while none) and its site id (`u32` each).
pub const TRAP_KIND: u32 = 32;
pub const TRAP_SITE: u32 = 36;
/// Value blocks allocated and not yet freed (`u32`): zero after a run whose values were all
/// dropped.
pub const LIVE: u32 = 40;
/// Copies `Unique` made (`u32`): copy-on-write's counter.
pub const COPIES: u32 = 44;
/// The allocator's bump pointer and the end of its current chunk (`u32` each).
pub const BUMP: u32 = 48;
pub const END: u32 = 52;
/// The drop loop's pending stack: its block, length and capacity in entries (`u32` each).
pub const PENDING: u32 = 56;
pub const PENDING_LEN: u32 = 60;
pub const PENDING_CAP: u32 = 64;
/// The site the next allocation's `memory` trap is reported at, plus one (`u32`; 0 while none):
/// `Stmt::Site` sets it before a Bench operation allocates.
pub const ALLOC_SITE: u32 = 68;
/// The free-list heads, one `u32` per size class ([`CLASSES`] of them).
pub const FREE: u32 = 72;
/// Size classes: class `c` holds blocks of `16 << c` bytes, so the largest is 2 GiB.
pub const CLASSES: u32 = 28;
/// The comparison loops' pending stack (equality and key hashing walk a value's blocks with it,
/// never by recursion): its block, length and capacity in entries of 12 bytes (`u32` each).
pub const WALK: u32 = FREE + 4 * CLASSES;
pub const WALK_LEN: u32 = WALK + 4;
pub const WALK_CAP: u32 = WALK + 8;
/// The run block's size in bytes.
pub const SIZE: u32 = WALK + 12;

/// A function's status: its first result when it has one.
pub const STATUS_OK: i32 = 0;
pub const STATUS_FAILED: i32 = 1;
pub const STATUS_TRAPPED: i32 = 2;

const KINDS: [TrapKind; 12] = [
    TrapKind::Index,
    TrapKind::Overflow,
    TrapKind::DivisionByZero,
    TrapKind::Conversion,
    TrapKind::Capacity,
    TrapKind::NegativeExponent,
    TrapKind::Steps,
    TrapKind::Depth,
    TrapKind::Cells,
    TrapKind::NameType,
    TrapKind::Unset,
    TrapKind::Memory,
];

/// A trap kind's number in the run block: 1 and up, in bench-rt's declaration order (0 is none).
pub fn trap_code(kind: TrapKind) -> u32 {
    KINDS.iter().position(|k| *k == kind).map_or(0, |i| i as u32 + 1)
}

/// The kind a number names; `None` for 0 or a number past the last kind.
pub fn trap_kind(code: u32) -> Option<TrapKind> {
    code.checked_sub(1).and_then(|i| KINDS.get(i as usize).copied())
}

/// The memory the run block's operations read and write: the interpreter's region, or the core's
/// memory under a compiled module (the primitive bridge).
pub trait BlockMem {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64>;
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()>;
}

impl BlockMem for crate::region::Region {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        crate::region::Region::load(self, mem, addr)
    }
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        crate::region::Region::store(self, mem, addr, bits)
    }
}

fn field<M: BlockMem + ?Sized>(m: &M, block: u32, off: u32, mem: Mem) -> Option<u64> {
    m.load(mem, block.checked_add(off)?)
}

fn set_field<M: BlockMem + ?Sized>(m: &mut M, block: u32, off: u32, mem: Mem, bits: u64) -> Option<()> {
    m.store(mem, block.checked_add(off)?, bits)
}

/// Writes a trap's record: its kind ([`trap_code`]; `None` writes 0, which names no trap, so the
/// engine reads it back as an internal error) and its site.
pub fn record_trap<M: BlockMem + ?Sized>(m: &mut M, block: u32, kind: Option<TrapKind>, site: u32) -> Option<()> {
    set_field(m, block, TRAP_KIND, Mem::I32, u64::from(kind.map_or(0, trap_code)))?;
    set_field(m, block, TRAP_SITE, Mem::I32, u64::from(site))
}

/// The LIR's `Site`: a `memory` trap of the next allocation is reported at `site`.
pub fn set_alloc_site<M: BlockMem + ?Sized>(m: &mut M, block: u32, site: u32) -> Option<()> {
    set_field(m, block, ALLOC_SITE, Mem::I32, u64::from(site.wrapping_add(1)))
}

/// The trap the run block records, if any.
pub fn recorded<M: BlockMem + ?Sized>(m: &M, block: u32) -> Option<TrapKind> {
    trap_kind(field(m, block, TRAP_KIND, Mem::I32)? as u32)
}

/// Charges `n` cells at once, as bench-rt's `Meter::charge`: counted, then a `cells` trap
/// (recorded at `site`) when it passed the budget.
fn charge_now<M: BlockMem + ?Sized>(m: &mut M, block: u32, n: u64, site: u32) -> Option<Result<(), TrapKind>> {
    let left = field(m, block, CELLS_LEFT, Mem::I64)?;
    set_field(m, block, CELLS_LEFT, Mem::I64, left.wrapping_sub(n))?;
    if n > left {
        record_trap(m, block, Some(TrapKind::Cells), site)?;
        return Some(Err(TrapKind::Cells));
    }
    Some(Ok(()))
}

/// The LIR's `Charge`: while a hold is open, `n` more held (saturating at `i32::MAX`); else
/// charged at once. `None` when the block is outside memory.
pub fn charge<M: BlockMem + ?Sized>(m: &mut M, block: u32, n: u64, site: u32) -> Option<Result<(), TrapKind>> {
    let held = field(m, block, HELD, Mem::I32)? as u32 as i32;
    if held >= 0 {
        let more = (held as u64).saturating_add(n).min(i32::MAX as u64);
        set_field(m, block, HELD, Mem::I32, more)?;
        return Some(Ok(()));
    }
    charge_now(m, block, n, site)
}

/// The LIR's `Settle`: closes the hold and charges what it held.
pub fn settle<M: BlockMem + ?Sized>(m: &mut M, block: u32, site: u32) -> Option<Result<(), TrapKind>> {
    let held = (field(m, block, HELD, Mem::I32)? as u32 as i32).max(0) as u64;
    set_field(m, block, HELD, Mem::I32, u64::from(u32::MAX))?;
    charge_now(m, block, held, site)
}

/// Whether `n` more cells fit the budget (bench-rt's `Meter::guard`); records nothing.
pub fn fits<M: BlockMem + ?Sized>(m: &M, block: u32, n: u64) -> Option<bool> {
    Some(n <= field(m, block, CELLS_LEFT, Mem::I64)?)
}

/// The LIR's `Reserve`: a `cells` trap (recorded at `site`) when `n` more would pass the budget,
/// counting nothing.
pub fn reserve<M: BlockMem + ?Sized>(m: &mut M, block: u32, n: u64, site: u32) -> Option<Result<(), TrapKind>> {
    if fits(m, block, n)? {
        return Some(Ok(()));
    }
    record_trap(m, block, Some(TrapKind::Cells), site)?;
    Some(Err(TrapKind::Cells))
}
