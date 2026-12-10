//! The named run-time operations (`tick`, `enter`, `charge` and the rest) as inline code over the
//! run block, the trap record and the early return. The run block's fields and the meaning of each
//! statement are bench-lir's (its README: "The run block", "The status protocol").

use bench_lir::run_block as rb;
use bench_lir::{Operand, SiteId};
use bench_rt::TrapKind;

use crate::EncodeError;
use crate::code::{Body, malformed};
use crate::opcodes::*;

const ALIGN_I32: u8 = 2;
const ALIGN_I64: u8 = 3;
const I32_LOAD: u8 = 0x28;
const I32_STORE: u8 = 0x36;
const I64_LOAD: u8 = 0x29;
const I64_STORE: u8 = 0x37;
const I64_CONST_MAX: i64 = i32::MAX as i64;

impl Body<'_> {
    fn load32(&mut self, field: u32) {
        self.block_addr();
        self.memarg(I32_LOAD, ALIGN_I32, field);
    }

    fn load64(&mut self, field: u32) {
        self.block_addr();
        self.memarg(I64_LOAD, ALIGN_I64, field);
    }

    /// Stores `i32` constant `v` to a run block field.
    fn store32_const(&mut self, field: u32, v: i32) {
        self.block_addr();
        self.i32_const(v);
        self.memarg(I32_STORE, ALIGN_I32, field);
    }

    /// Records the trap and returns status 2: kind and site into the run block.
    fn trap(&mut self, kind: TrapKind, site: SiteId) {
        self.store32_const(rb::TRAP_KIND, rb::trap_code(kind) as i32);
        self.store32_const(rb::TRAP_SITE, site.0 as i32);
        self.return_trapped();
    }

    /// Wasm needs the status to be part of the signature: only a status function may trap.
    fn status_only(&self, what: &str) -> Result<(), EncodeError> {
        if self.func.status {
            Ok(())
        } else {
            malformed(format!("{what} in {}, which has no status", self.func.name))
        }
    }

    pub fn tick(&mut self, site: SiteId) -> Result<(), EncodeError> {
        self.status_only("a tick")?;
        let a = self.scratch.a;
        self.load64(rb::STEPS_LEFT);
        self.local_set(a);
        // steps left = a - 1, whether or not it traps (the trapping step is counted).
        self.block_addr();
        self.local_get(a);
        self.i64_const(1);
        self.op(I64_SUB);
        self.memarg(I64_STORE, ALIGN_I64, rb::STEPS_LEFT);
        self.local_get(a);
        self.op(I64_EQZ);
        self.if_unlabeled(|b| {
            b.trap(TrapKind::Steps, site);
            Ok(())
        })?;
        // the heartbeat, when the steps left were a multiple of `BEAT_STEPS` (bench-lir's machine beats on the same count)
        self.local_get(a);
        self.i64_const((bench_rt::BEAT_STEPS - 1) as i64);
        self.op(I64_AND);
        self.op(I64_EQZ);
        let beat = self.ctx.beat;
        self.if_unlabeled(|b| {
            b.op(CALL);
            b.u(u64::from(beat));
            Ok(())
        })
    }

    pub fn enter(&mut self, site: SiteId) -> Result<(), EncodeError> {
        self.status_only("an enter")?;
        let c = self.scratch.c;
        self.load32(rb::DEPTH);
        self.local_set(c);
        // Past the limit when depth + 1 > limit, that is, depth >= limit.
        self.local_get(c);
        self.load32(rb::DEPTH_LIMIT);
        self.op(I32_GE_U);
        self.if_unlabeled(|b| {
            b.trap(TrapKind::Depth, site);
            Ok(())
        })?;
        self.block_addr();
        self.local_get(c);
        self.i32_const(1);
        self.op(I32_ADD);
        self.memarg(I32_STORE, ALIGN_I32, rb::DEPTH);
        self.local_get(c);
        self.i32_const(1);
        self.op(I32_ADD);
        self.load32(rb::PEAK);
        self.op(I32_GT_U);
        self.if_unlabeled(|b| {
            b.block_addr();
            b.local_get(c);
            b.i32_const(1);
            b.op(I32_ADD);
            b.memarg(I32_STORE, ALIGN_I32, rb::PEAK);
            Ok(())
        })
    }

    pub fn leave(&mut self) {
        self.block_addr();
        self.load32(rb::DEPTH);
        self.i32_const(1);
        self.op(I32_SUB);
        self.memarg(I32_STORE, ALIGN_I32, rb::DEPTH);
    }

    /// Counts the cells in scratch `b` (an `i64`): cells left drops by it, and it traps when it
    /// was more than what was left.
    fn charge_now(&mut self, site: SiteId) -> Result<(), EncodeError> {
        let (a, b) = (self.scratch.a, self.scratch.b);
        self.load64(rb::CELLS_LEFT);
        self.local_set(a);
        self.block_addr();
        self.local_get(a);
        self.local_get(b);
        self.op(I64_SUB);
        self.memarg(I64_STORE, ALIGN_I64, rb::CELLS_LEFT);
        self.local_get(b);
        self.local_get(a);
        self.op(I64_GT_U);
        self.if_unlabeled(|bd| {
            bd.trap(TrapKind::Cells, site);
            Ok(())
        })
    }

    /// `n` (an `i32` read unsigned) as an `i64`.
    fn unsigned(&mut self, n: &Operand) -> Result<(), EncodeError> {
        self.operand(n)?;
        self.op(I64_EXTEND_I32_U);
        Ok(())
    }

    pub fn charge(&mut self, n: &Operand, site: SiteId) -> Result<(), EncodeError> {
        self.status_only("a charge")?;
        let (a, b, c) = (self.scratch.a, self.scratch.b, self.scratch.c);
        self.load32(rb::HELD);
        self.local_set(c);
        self.local_get(c);
        self.i32_const(0);
        self.op(I32_GE_S);
        self.op(IF);
        self.op(VOID);
        // A hold is open: held = min(held + n, i32::MAX).
        self.block_addr();
        self.local_get(c);
        self.op(I64_EXTEND_I32_U);
        self.unsigned(n)?;
        self.op(I64_ADD);
        self.local_set(a);
        self.i64_const(I64_CONST_MAX);
        self.local_get(a);
        self.local_get(a);
        self.i64_const(I64_CONST_MAX);
        self.op(I64_GT_U);
        self.op(SELECT);
        self.op(I32_WRAP_I64);
        self.memarg(I32_STORE, ALIGN_I32, rb::HELD);
        self.op(ELSE);
        self.unsigned(n)?;
        self.local_set(b);
        self.charge_now(site)?;
        self.op(END);
        Ok(())
    }

    pub fn reserve(&mut self, n: &Operand, site: SiteId) -> Result<(), EncodeError> {
        self.status_only("a reserve")?;
        let a = self.scratch.a;
        self.load64(rb::CELLS_LEFT);
        self.local_set(a);
        self.unsigned(n)?;
        self.local_get(a);
        self.op(I64_GT_U);
        self.if_unlabeled(|b| {
            b.trap(TrapKind::Cells, site);
            Ok(())
        })
    }

    /// The LIR's `Site`: the site a `memory` trap of the next allocation is reported at, plus one.
    pub fn alloc_site(&mut self, site: SiteId) {
        self.store32_const(rb::ALLOC_SITE, site.0.wrapping_add(1) as i32);
    }

    pub fn hold(&mut self) {
        self.store32_const(rb::HELD, 0);
    }

    pub fn settle(&mut self, site: SiteId) -> Result<(), EncodeError> {
        self.status_only("a settle")?;
        let (b, c) = (self.scratch.b, self.scratch.c);
        self.load32(rb::HELD);
        self.local_set(c);
        self.store32_const(rb::HELD, -1);
        // b = max(held, 0), unsigned.
        self.local_get(c);
        self.i32_const(0);
        self.local_get(c);
        self.i32_const(0);
        self.op(I32_GT_S);
        self.op(SELECT);
        self.op(I64_EXTEND_I32_U);
        self.local_set(b);
        self.charge_now(site)
    }

    pub fn trap_if(&mut self, cond: &Operand, kind: TrapKind, site: SiteId) -> Result<(), EncodeError> {
        self.status_only("a trap")?;
        self.operand(cond)?;
        self.if_unlabeled(|b| {
            b.trap(kind, site);
            Ok(())
        })
    }
}
