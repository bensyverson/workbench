//! `next()` on the kit's `Rng` (`[decide.rng]`): mulberry32 over the record's one `u32` field, as
//! `wb_base::Rng::next_f64` (the stream bench-rt's `core_call_named("next")` draws). The state
//! moves on in the place and the draw, `u32 / 2^32`, goes to `dst`. It allocates and charges nothing.

use super::R;
use super::equal::c32;
use super::fx::Fx;
use crate::lir::{BinKind, Const, Op, Operand, ScalarTy};
use bench_ir::{LocalId, Place, SrcSpan};

const I32: ScalarTy = ScalarTy::I32;

impl Fx<'_, '_> {
    pub fn rng_next(&mut self, place: &Place, dst: Option<LocalId>, span: SrcSpan) -> R<()> {
        let t = self.walk(place, span, true)?;
        let old = self.target_read(&t);
        let [state] = old[..] else {
            return self.err("change next", span);
        };
        let s = self.bin32(BinKind::Add, state, c32(0x6d2b_79f5_u32 as i32));
        // t = (s ^ (s >> 15)) * (s | 1)
        let a = self.bin32(BinKind::ShrU, s, c32(15));
        let a = self.bin32(BinKind::Xor, s, a);
        let b = self.bin32(BinKind::Or, s, c32(1));
        let t1 = self.bin32(BinKind::Mul, a, b);
        // t ^= t + ((t ^ (t >> 7)) * (t | 61))
        let c = self.bin32(BinKind::ShrU, t1, c32(7));
        let c = self.bin32(BinKind::Xor, t1, c);
        let d = self.bin32(BinKind::Or, t1, c32(61));
        let e = self.bin32(BinKind::Mul, c, d);
        let f = self.bin32(BinKind::Add, t1, e);
        let t2 = self.bin32(BinKind::Xor, t1, f);
        // t ^ (t >> 14)
        let g = self.bin32(BinKind::ShrU, t2, c32(14));
        let out = self.bin32(BinKind::Xor, t2, g);
        self.target_write(&t, &[s], span);
        if let Some(d) = dst {
            let unit = self.em.tmp(
                ScalarTy::F64,
                Op::Convert {
                    from: I32,
                    to: ScalarTy::F64,
                    signed: false,
                    a: out,
                },
            );
            let x = self.em.tmp(
                ScalarTy::F64,
                Op::Bin(
                    BinKind::Div,
                    ScalarTy::F64,
                    unit,
                    Operand::Const(Const::F64(4_294_967_296.0)),
                ),
            );
            self.bind(d, span)?;
            let target = self.local_slots(d, span)?;
            self.assign(&target, &[x]);
        }
        Ok(())
    }
}
