//! The run block: the budgets' counters, the trap record and the heap's state, at one address in
//! the shared memory (an imported global in wasm, `#[repr(C)]` in the core), so compiled code, the
//! prelude and the core's bridge charge in one place. Every field is little-endian at the offset
//! named here; the table is in the README.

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
/// The free-list heads, one `u32` per size class ([`CLASSES`] of them).
pub const FREE: u32 = 72;
/// Size classes: class `c` holds blocks of `16 << c` bytes, so the largest is 2 GiB.
pub const CLASSES: u32 = 28;
/// The run block's size in bytes.
pub const SIZE: u32 = FREE + 4 * CLASSES;

/// A function's status: its first result when it has one.
pub const STATUS_OK: i32 = 0;
pub const STATUS_FAILED: i32 = 1;
pub const STATUS_TRAPPED: i32 = 2;

const KINDS: [TrapKind; 11] = [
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
];

/// A trap kind's number in the run block: 1 and up, in bench-rt's declaration order (0 is none).
pub fn trap_code(kind: TrapKind) -> u32 {
    KINDS.iter().position(|k| *k == kind).map_or(0, |i| i as u32 + 1)
}

/// The kind a number names; `None` for 0 or a number past the last kind.
pub fn trap_kind(code: u32) -> Option<TrapKind> {
    code.checked_sub(1).and_then(|i| KINDS.get(i as usize).copied())
}
