//! `show` of a float in LIR: the shortest decimal that reads back as the same number, laid out as
//! ECMAScript's `Number::toString` (`[str.shortest]`, bench-rt's `fmt::js_f64` and `js_f32`). The
//! digits come from `dec.rs`'s exact decimal and Go's `roundShortest` (the digits where the
//! decimal of the number, of its upper and of its lower neighbor-midpoint first part, the nearest
//! choice a tie going to the even digit), the layout from the point's place. Three scratch
//! decimals (`dec::SCRATCH_BYTES` each) hold the number and its two bounds.

use super::dec::{
    DIG, DP, MAX_DIGITS, ND, TIES_UP, TRUNC, big, bin, c, c64, call, call0, dig_at, inc, ld, narrow, st, until, wide,
};
use crate::lir::{BinKind, Callee, Func, FuncBuilder, FuncId, LocalId, Mem, Op, Operand, ScalarTy, Stmt};

const I32: ScalarTy = ScalarTy::I32;
const I64: ScalarTy = ScalarTy::I64;

/// `dec_assign(d, v)`: the decimal of the integer `v` (unsigned 64-bit).
pub(super) fn assign(trim_fn: FuncId) -> Func {
    let mut b = FuncBuilder::new("dec_assign", &[I32, I64], &[], false);
    let (d, v) = (b.param(0), b.param(1));
    let (count, t, i) = (b.local(I32), b.local(I64), b.local(I32));
    b.set(t, Op::Move(v.into()));
    until(
        &mut b,
        |b| big(b, BinKind::Eq, t, c64(0)),
        |b, _| {
            let q = big(b, BinKind::DivU, t, c64(10));
            b.set(t, Op::Move(q.into()));
            inc(b, count, c(1));
        },
    );
    b.set(t, Op::Move(v.into()));
    b.set(i, Op::Move(count.into()));
    until(
        &mut b,
        |b| big(b, BinKind::Eq, t, c64(0)),
        |b, _| {
            b.set(i, Op::Bin(BinKind::Sub, I32, i.into(), c(1)));
            let q = big(b, BinKind::DivU, t, c64(10));
            let q10 = big(b, BinKind::Mul, q, c64(10));
            let digit = big(b, BinKind::Sub, t, q10);
            let digit = narrow(b, digit);
            let ch = bin(b, BinKind::Add, digit, c(48));
            let at = dig_at(b, d, i);
            st(b, Mem::I8U, at, 0, ch);
            b.set(t, Op::Move(q.into()));
        },
    );
    st(&mut b, Mem::I32, d, ND, count);
    st(&mut b, Mem::I32, d, DP, count);
    st(&mut b, Mem::I32, d, TRUNC, c(0));
    call0(&mut b, trim_fn, vec![d.into()]);
    b.emit(Stmt::Return(vec![]));
    b.finish()
}

/// Whether `nd` is a digit position of `d` (`0 <= nd < d.nd`).
fn in_range(b: &mut FuncBuilder, d: LocalId, nd: LocalId) -> LocalId {
    let n = ld(b, Mem::I32, d, ND);
    let neg = bin(b, BinKind::LtS, nd, c(0));
    let past = bin(b, BinKind::GeS, nd, n);
    let out = bin(b, BinKind::Or, neg, past);
    bin(b, BinKind::Eq, out, c(0))
}

/// `dec_round_down(d, nd)`: keeps `nd` digits.
pub(super) fn round_down(trim_fn: FuncId) -> Func {
    let mut b = FuncBuilder::new("dec_round_down", &[I32, I32], &[], false);
    let (d, nd) = (b.param(0), b.param(1));
    let ok = in_range(&mut b, d, nd);
    b.if_(ok, |b| {
        st(b, Mem::I32, d, ND, nd);
        call0(b, trim_fn, vec![d.into()]);
    });
    b.emit(Stmt::Return(vec![]));
    b.finish()
}

/// `dec_round_up(d, nd)`: keeps `nd` digits, the last one raised (a carry through nines).
pub(super) fn round_up() -> Func {
    let mut b = FuncBuilder::new("dec_round_up", &[I32, I32], &[], false);
    let (d, nd) = (b.param(0), b.param(1));
    let ok = in_range(&mut b, d, nd);
    b.if_(ok, |b| {
        let i = b.let_(I32, Op::Bin(BinKind::Sub, I32, nd.into(), c(1)));
        until(
            b,
            |b| bin(b, BinKind::LtS, i, c(0)),
            |b, _| {
                let at = dig_at(b, d, i);
                let x = ld(b, Mem::I8U, at, 0);
                let low = bin(b, BinKind::LtU, x, c(57));
                b.if_(low, |b| {
                    let up = bin(b, BinKind::Add, x, c(1));
                    st(b, Mem::I8U, at, 0, up);
                    let n = bin(b, BinKind::Add, i, c(1));
                    st(b, Mem::I32, d, ND, n);
                    b.emit(Stmt::Return(vec![]));
                });
                b.set(i, Op::Bin(BinKind::Sub, I32, i.into(), c(1)));
            },
        );
        // All nines: one, and the point moves up.
        st(b, Mem::I8U, d, DIG, c(49));
        st(b, Mem::I32, d, ND, c(1));
        let dp = ld(b, Mem::I32, d, DP);
        let dp = bin(b, BinKind::Add, dp, c(1));
        st(b, Mem::I32, d, DP, dp);
    });
    b.emit(Stmt::Return(vec![]));
    b.finish()
}

/// `dec_should_up(d, nd) -> i32`: whether rounding to `nd` digits goes up (a tie to the even one).
pub(super) fn should_up() -> Func {
    let mut b = FuncBuilder::new("dec_should_up", &[I32, I32], &[I32], false);
    let (d, nd) = (b.param(0), b.param(1));
    let ok = in_range(&mut b, d, nd);
    let no = bin(&mut b, BinKind::Eq, ok, c(0));
    b.if_(no, |b| b.emit(Stmt::Return(vec![c(0)])));
    let n = ld(&mut b, Mem::I32, d, ND);
    let at = dig_at(&mut b, d, nd);
    let x = ld(&mut b, Mem::I8U, at, 0);
    let five = bin(&mut b, BinKind::Eq, x, c(53));
    let next = bin(&mut b, BinKind::Add, nd, c(1));
    let last = bin(&mut b, BinKind::Eq, next, n);
    let tie = bin(&mut b, BinKind::And, five, last);
    b.if_(tie, |b| {
        let trunc = ld(b, Mem::I32, d, TRUNC);
        b.if_(trunc, |b| b.emit(Stmt::Return(vec![c(1)])));
        // An `f32`'s tie goes up, as Rust's shortest digits do (an `f64`'s goes to the even digit).
        let up = ld(b, Mem::I32, d, TIES_UP);
        b.if_(up, |b| b.emit(Stmt::Return(vec![c(1)])));
        let has_prev = bin(b, BinKind::GtS, nd, c(0));
        let prev = bin(b, BinKind::Sub, nd, c(1));
        let at = dig_at(b, d, prev);
        let y = ld(b, Mem::I8U, at, 0);
        let odd = bin(b, BinKind::And, y, c(1));
        let r = bin(b, BinKind::And, has_prev, odd);
        b.emit(Stmt::Return(vec![r.into()]));
    });
    let ge = bin(&mut b, BinKind::GeU, x, c(53));
    b.emit(Stmt::Return(vec![ge.into()]));
    b.finish()
}

/// `dec_round(d, nd)`: rounds to `nd` digits, to nearest, a tie to even.
pub(super) fn round(up: FuncId, down: FuncId, should: FuncId) -> Func {
    let mut b = FuncBuilder::new("dec_round", &[I32, I32], &[], false);
    let (d, nd) = (b.param(0), b.param(1));
    let ok = in_range(&mut b, d, nd);
    b.if_(ok, |b| {
        let u = call(b, should, vec![d.into(), nd.into()]);
        b.if_else(
            u,
            |b| call0(b, up, vec![d.into(), nd.into()]),
            |b| call0(b, down, vec![d.into(), nd.into()]),
        );
    });
    b.emit(Stmt::Return(vec![]));
    b.finish()
}

/// The digit of `d` at `i`, or `0` (an ASCII zero) outside `0..nd`.
pub(super) fn digit_or_zero(b: &mut FuncBuilder, d: LocalId, i: LocalId, nd: LocalId) -> LocalId {
    let r = b.local(I32);
    b.set(r, Op::Move(c(48)));
    let nonneg = bin(b, BinKind::GeS, i, c(0));
    let inside = bin(b, BinKind::LtS, i, nd);
    let ok = bin(b, BinKind::And, nonneg, inside);
    b.if_(ok, |b| {
        let at = dig_at(b, d, i);
        let x = ld(b, Mem::I8U, at, 0);
        b.set(r, Op::Move(x.into()));
    });
    r
}

/// `dec_shortest(d, upper, lower, mant, exp, mantbits, bias, assign, shift, round, down, up)`:
/// Go's `roundShortest`: `d` (the exact decimal of `mant * 2^(exp - mantbits)`) rounded to the
/// fewest digits that still read back as the number.
#[allow(clippy::too_many_arguments)]
pub(super) fn shortest(assign_fn: FuncId, shift_fn: FuncId, round_fn: FuncId, down_fn: FuncId, up_fn: FuncId) -> Func {
    let mut b = FuncBuilder::new("dec_shortest", &[I32, I32, I32, I64, I32, I32, I32], &[], false);
    let (d, upper, lower, mant) = (b.param(0), b.param(1), b.param(2), b.param(3));
    let (exp, mantbits, bias) = (b.param(4), b.param(5), b.param(6));
    let zero = big(&mut b, BinKind::Eq, mant, c64(0));
    b.if_(zero, |b| {
        st(b, Mem::I32, d, ND, c(0));
        b.emit(Stmt::Return(vec![]));
    });
    let minexp = bin(&mut b, BinKind::Add, bias, c(1));
    // Already shortest: `332 * (dp - nd) >= 100 * (exp - mantbits)`.
    let above = bin(&mut b, BinKind::GtS, exp, minexp);
    let (dnd, ddp) = (ld(&mut b, Mem::I32, d, ND), ld(&mut b, Mem::I32, d, DP));
    let gap = bin(&mut b, BinKind::Sub, ddp, dnd);
    let gap = bin(&mut b, BinKind::Mul, gap, c(332));
    let scale = bin(&mut b, BinKind::Sub, exp, mantbits);
    let scale = bin(&mut b, BinKind::Mul, scale, c(100));
    let wide_enough = bin(&mut b, BinKind::GeS, gap, scale);
    let done = bin(&mut b, BinKind::And, above, wide_enough);
    b.if_(done, |b| b.emit(Stmt::Return(vec![])));
    // upper = (2 mant + 1) * 2^(exp - mantbits - 1)
    let m2 = big(&mut b, BinKind::Shl, mant, c64(1));
    let up_m = big(&mut b, BinKind::Add, m2, c64(1));
    call0(&mut b, assign_fn, vec![upper.into(), up_m.into()]);
    let sc = scale_of(&mut b, exp, mantbits);
    let sh = bin(&mut b, BinKind::Sub, sc, c(1));
    call0(&mut b, shift_fn, vec![upper.into(), sh.into()]);
    // lower: half the gap to the number below (a quarter at a power of two).
    let (mantlo, explo) = (b.local(I64), b.local(I32));
    let mb64 = wide(&mut b, mantbits);
    let lim = big(&mut b, BinKind::Shl, c64(1), mb64);
    let big_m = big(&mut b, BinKind::GtU, mant, lim);
    let at_min = bin(&mut b, BinKind::Eq, exp, minexp);
    let plain = bin(&mut b, BinKind::Or, big_m, at_min);
    b.if_else(
        plain,
        |b| {
            let m = big(b, BinKind::Sub, mant, c64(1));
            b.set(mantlo, Op::Move(m.into()));
            b.set(explo, Op::Move(exp.into()));
        },
        |b| {
            let m = big(b, BinKind::Shl, mant, c64(1));
            let m = big(b, BinKind::Sub, m, c64(1));
            b.set(mantlo, Op::Move(m.into()));
            let e = bin(b, BinKind::Sub, exp, c(1));
            b.set(explo, Op::Move(e.into()));
        },
    );
    let lo2 = big(&mut b, BinKind::Shl, mantlo, c64(1));
    let lo_m = big(&mut b, BinKind::Add, lo2, c64(1));
    call0(&mut b, assign_fn, vec![lower.into(), lo_m.into()]);
    let sc = scale_of(&mut b, explo, mantbits);
    let sh = bin(&mut b, BinKind::Sub, sc, c(1));
    call0(&mut b, shift_fn, vec![lower.into(), sh.into()]);
    let low_bit = big(&mut b, BinKind::And, mant, c64(1));
    let inclusive = big(&mut b, BinKind::Eq, low_bit, c64(0));
    let (ui, delta) = (b.local(I32), b.local(I32));
    let (und, lnd) = (ld(&mut b, Mem::I32, upper, ND), ld(&mut b, Mem::I32, lower, ND));
    let (udp, ldp) = (ld(&mut b, Mem::I32, upper, DP), ld(&mut b, Mem::I32, lower, DP));
    until(
        &mut b,
        |b| {
            let t = bin(b, BinKind::Sub, ui, udp);
            let mi = bin(b, BinKind::Add, t, ddp);
            bin(b, BinKind::GeS, mi, dnd)
        },
        |b, _| {
            let t = bin(b, BinKind::Sub, ui, udp);
            let mi = bin(b, BinKind::Add, t, ddp);
            let li = bin(b, BinKind::Add, t, ldp);
            let l = digit_or_zero(b, lower, li, lnd);
            let m = digit_or_zero(b, d, mi, dnd);
            let u = digit_or_zero(b, upper, ui, und);
            // Down is fine where the lower bound's digit differs, or the bound is inclusive and ends here.
            let differs = bin(b, BinKind::Ne, l, m);
            let li1 = bin(b, BinKind::Add, li, c(1));
            let ends = bin(b, BinKind::Eq, li1, lnd);
            let ends = bin(b, BinKind::And, inclusive, ends);
            let okdown = bin(b, BinKind::Or, differs, ends);
            // How far above the digit the upper bound's is, as Go tracks it.
            let was = b.let_(I32, Op::Move(delta.into()));
            let was0 = bin(b, BinKind::Eq, was, c(0));
            let m1 = bin(b, BinKind::Add, m, c(1));
            let two_up = bin(b, BinKind::LtS, m1, u);
            let c1 = bin(b, BinKind::And, was0, two_up);
            let one_up = bin(b, BinKind::Ne, m, u);
            let c2 = bin(b, BinKind::And, was0, one_up);
            let not_nine = bin(b, BinKind::Ne, m, c(57));
            let not_zero = bin(b, BinKind::Ne, u, c(48));
            let carries = bin(b, BinKind::Or, not_nine, not_zero);
            let was1 = bin(b, BinKind::Eq, was, c(1));
            let c3 = bin(b, BinKind::And, was1, carries);
            b.if_else(
                c1,
                |b| b.set(delta, Op::Move(c(2))),
                |b| {
                    b.if_else(
                        c2,
                        |b| b.set(delta, Op::Move(c(1))),
                        |b| b.if_(c3, |b| b.set(delta, Op::Move(c(2)))),
                    );
                },
            );
            let some = bin(b, BinKind::GtS, delta, c(0));
            let far = bin(b, BinKind::GtS, delta, c(1));
            let ui1 = bin(b, BinKind::Add, ui, c(1));
            let room = bin(b, BinKind::LtS, ui1, und);
            let any = bin(b, BinKind::Or, far, room);
            let any = bin(b, BinKind::Or, any, inclusive);
            let okup = bin(b, BinKind::And, some, any);
            let at = bin(b, BinKind::Add, mi, c(1));
            let both = bin(b, BinKind::And, okdown, okup);
            b.if_(both, |b| {
                call0(b, round_fn, vec![d.into(), at.into()]);
                b.emit(Stmt::Return(vec![]));
            });
            b.if_(okdown, |b| {
                call0(b, down_fn, vec![d.into(), at.into()]);
                b.emit(Stmt::Return(vec![]));
            });
            b.if_(okup, |b| {
                call0(b, up_fn, vec![d.into(), at.into()]);
                b.emit(Stmt::Return(vec![]));
            });
            inc(b, ui, c(1));
        },
    );
    b.emit(Stmt::Return(vec![]));
    b.finish()
}

/// `exp - mantbits`.
fn scale_of(b: &mut FuncBuilder, exp: LocalId, mantbits: LocalId) -> LocalId {
    bin(b, BinKind::Sub, exp, mantbits)
}

/// A new string of `len` bytes, its code point count `len` (ASCII), `(block)`.
fn new_string(b: &mut FuncBuilder, len: impl Into<Operand>) -> LocalId {
    let len = len.into();
    let size = bin(b, BinKind::Add, len, c(12));
    let p = b.local(I32);
    b.emit(Stmt::Alloc {
        dst: p,
        size: size.into(),
    });
    st(b, Mem::I32, p, 4, len);
    st(b, Mem::I32, p, 8, len);
    p
}

/// A string of the ASCII `text`.
fn literal(b: &mut FuncBuilder, text: &str) {
    let p = new_string(b, c(text.len() as i32));
    for (i, ch) in text.bytes().enumerate() {
        st(b, Mem::I8U, p, 12 + i as u32, c(i32::from(ch)));
    }
    b.emit(Stmt::Return(vec![p.into()]));
}

/// `str_layout(neg, d) -> s`: ECMAScript's `Number::toString` layout of the digits of `d` (at
/// least one), `n = d.dp` the point's place: whole, point inside, leading zeros, or `e` form.
pub(super) fn layout() -> Func {
    let mut b = FuncBuilder::new("str_layout", &[I32, I32], &[I32], false);
    let (neg, d) = (b.param(0), b.param(1));
    let (k, n) = (ld(&mut b, Mem::I32, d, ND), ld(&mut b, Mem::I32, d, DP));
    // Which layout: 0 whole number, 1 point inside the digits, 2 leading zeros, 3 exponent.
    let kind = b.local(I32);
    let k_le_n = bin(&mut b, BinKind::LeS, k, n);
    let n_le_21 = bin(&mut b, BinKind::LeS, n, c(21));
    let n_pos = bin(&mut b, BinKind::GtS, n, c(0));
    let n_gt_m6 = bin(&mut b, BinKind::GtS, n, c(-6));
    let whole = bin(&mut b, BinKind::And, k_le_n, n_le_21);
    let inside = bin(&mut b, BinKind::And, n_pos, n_le_21);
    let n_np = bin(&mut b, BinKind::LeS, n, c(0));
    let zeros = bin(&mut b, BinKind::And, n_gt_m6, n_np);
    b.set(kind, Op::Move(c(3)));
    b.if_(zeros, |b| b.set(kind, Op::Move(c(2))));
    b.if_(inside, |b| b.set(kind, Op::Move(c(1))));
    b.if_(whole, |b| b.set(kind, Op::Move(c(0))));
    // The exponent of the `e` form and the digits it takes.
    let e = bin(&mut b, BinKind::Sub, n, c(1));
    let neg_e = bin(&mut b, BinKind::LtS, e, c(0));
    let abs_e = bin(&mut b, BinKind::Sub, c(0), e);
    let ae = b.let_(
        I32,
        Op::Select {
            cond: neg_e.into(),
            a: abs_e.into(),
            b: e.into(),
        },
    );
    let ge10 = bin(&mut b, BinKind::GeU, ae, c(10));
    let ge100 = bin(&mut b, BinKind::GeU, ae, c(100));
    let elen = bin(&mut b, BinKind::Add, ge10, ge100);
    let elen = bin(&mut b, BinKind::Add, elen, c(1));
    // The length.
    let len = b.local(I32);
    b.set(len, Op::Move(neg.into()));
    let pick = |b: &mut FuncBuilder, which: i32, v: LocalId| {
        let hit = bin(b, BinKind::Eq, kind, c(which));
        b.if_(hit, |b| b.set(len, Op::Bin(BinKind::Add, I32, len.into(), v.into())));
    };
    let k1 = bin(&mut b, BinKind::Add, k, c(1));
    let m = bin(&mut b, BinKind::Sub, c(2), n);
    let lead = bin(&mut b, BinKind::Add, m, k);
    let many = bin(&mut b, BinKind::GtU, k, c(1));
    let tail = bin(&mut b, BinKind::Mul, many, k);
    let sci = bin(&mut b, BinKind::Add, tail, c(3));
    let sci = bin(&mut b, BinKind::Add, sci, elen);
    pick(&mut b, 0, n);
    pick(&mut b, 1, k1);
    pick(&mut b, 2, lead);
    pick(&mut b, 3, sci);
    let p = new_string(&mut b, len);
    let w = b.local(I32);
    let put = |b: &mut FuncBuilder, byte: Operand| {
        let at = bin(b, BinKind::Add, p, w);
        st(b, Mem::I8U, at, 12, byte);
        inc(b, w, c(1));
    };
    b.if_(neg, |b| put(b, c(45)));
    // Digits `from..to` of the number.
    let digits = |b: &mut FuncBuilder, from: Operand, to: Operand| {
        let i = b.let_(I32, Op::Move(from));
        until(
            b,
            |b| bin(b, BinKind::GeS, i, to),
            |b, _| {
                let at = dig_at(b, d, i);
                let x = ld(b, Mem::I8U, at, 0);
                put(b, x.into());
                inc(b, i, c(1));
            },
        );
    };
    let zero_run = |b: &mut FuncBuilder, count: Operand| {
        let i = b.local(I32);
        until(
            b,
            |b| bin(b, BinKind::GeS, i, count),
            |b, _| {
                put(b, c(48));
                inc(b, i, c(1));
            },
        );
    };
    let is = |b: &mut FuncBuilder, which: i32| bin(b, BinKind::Eq, kind, c(which));
    let w0 = is(&mut b, 0);
    b.if_(w0, |b| {
        digits(b, c(0), k.into());
        let rest = bin(b, BinKind::Sub, n, k);
        zero_run(b, rest.into());
    });
    let w1 = is(&mut b, 1);
    b.if_(w1, |b| {
        digits(b, c(0), n.into());
        put(b, c(46));
        digits(b, n.into(), k.into());
    });
    let w2 = is(&mut b, 2);
    b.if_(w2, |b| {
        put(b, c(48));
        put(b, c(46));
        let z = bin(b, BinKind::Sub, c(0), n);
        zero_run(b, z.into());
        digits(b, c(0), k.into());
    });
    let w3 = is(&mut b, 3);
    b.if_(w3, |b| {
        digits(b, c(0), c(1));
        b.if_(many, |b| {
            put(b, c(46));
            digits(b, c(1), k.into());
        });
        put(b, c(101));
        let sign = b.let_(
            I32,
            Op::Select {
                cond: neg_e.into(),
                a: c(45),
                b: c(43),
            },
        );
        put(b, sign.into());
        let hundreds = bin(b, BinKind::DivU, ae, c(100));
        let rest = bin(b, BinKind::RemU, ae, c(100));
        b.if_(ge100, |b| {
            let ch = bin(b, BinKind::Add, hundreds, c(48));
            put(b, ch.into());
        });
        let tens = bin(b, BinKind::DivU, rest, c(10));
        let ones = bin(b, BinKind::RemU, rest, c(10));
        // Tens are written for a two-digit exponent, and a zero ten of a three-digit one.
        b.if_(ge10, |b| {
            let ch = bin(b, BinKind::Add, tens, c(48));
            put(b, ch.into());
        });
        let ch = bin(b, BinKind::Add, ones, c(48));
        put(b, ch.into());
    });
    b.emit(Stmt::Return(vec![p.into()]));
    b.finish()
}

/// `str_show_float(bits, f32, scratch) -> s`: `show` of a float: `bits` are the number's own
/// (an `f32`'s in the low 32 of `bits`), `f32` 1 for an `f32`, `scratch` three decimals.
pub(super) fn show_float(
    assign_fn: FuncId,
    shift_fn: FuncId,
    shortest_fn: FuncId,
    layout_fn: FuncId,
    scratch_bytes: i32,
) -> Func {
    let mut b = FuncBuilder::new("str_show_float", &[I64, I32, I32], &[I32], false);
    let (bits, single, scratch) = (b.param(0), b.param(1), b.param(2));
    let (mantbits, expbits, bias) = (b.local(I32), b.local(I32), b.local(I32));
    b.set(mantbits, Op::Move(c(52)));
    b.set(expbits, Op::Move(c(11)));
    b.set(bias, Op::Move(c(-1023)));
    b.if_(single, |b| {
        b.set(mantbits, Op::Move(c(23)));
        b.set(expbits, Op::Move(c(8)));
        b.set(bias, Op::Move(c(-127)));
    });
    let mb = wide(&mut b, mantbits);
    let top = bin(&mut b, BinKind::Add, mantbits, expbits);
    let top = wide(&mut b, top);
    let sign = big(&mut b, BinKind::ShrU, bits, top);
    let neg = narrow(&mut b, sign);
    let eb = wide(&mut b, expbits);
    let one = big(&mut b, BinKind::Shl, c64(1), eb);
    let emax = big(&mut b, BinKind::Sub, one, c64(1));
    let e = big(&mut b, BinKind::ShrU, bits, mb);
    let e = big(&mut b, BinKind::And, e, emax);
    let hidden = big(&mut b, BinKind::Shl, c64(1), mb);
    let frac_mask = big(&mut b, BinKind::Sub, hidden, c64(1));
    let mant = big(&mut b, BinKind::And, bits, frac_mask);
    let special = big(&mut b, BinKind::Eq, e, emax);
    b.if_(special, |b| {
        let nan = big(b, BinKind::Ne, mant, c64(0));
        b.if_(nan, |b| literal(b, "nan"));
        b.if_else(neg, |b| literal(b, "-inf"), |b| literal(b, "inf"));
    });
    let e0 = big(&mut b, BinKind::Eq, e, c64(0));
    let m0 = big(&mut b, BinKind::Eq, mant, c64(0));
    let zero = bin(&mut b, BinKind::And, e0, m0);
    b.if_(zero, |b| literal(b, "0"));
    // A denormal's exponent is the least one; the others have the hidden bit.
    let (exp, m) = (b.local(I32), b.local(I64));
    let e32 = narrow(&mut b, e);
    b.set(exp, Op::Move(e32.into()));
    b.set(m, Op::Move(mant.into()));
    b.if_else(
        e0,
        |b| b.set(exp, Op::Move(c(1))),
        |b| {
            let full = big(b, BinKind::Or, mant, hidden);
            b.set(m, Op::Move(full.into()));
        },
    );
    b.set(exp, Op::Bin(BinKind::Add, I32, exp.into(), bias.into()));
    let upper = bin(&mut b, BinKind::Add, scratch, c(scratch_bytes));
    let lower = bin(&mut b, BinKind::Add, upper, c(scratch_bytes));
    st(&mut b, Mem::I32, scratch, TIES_UP, single);
    call0(&mut b, assign_fn, vec![scratch.into(), m.into()]);
    let by = bin(&mut b, BinKind::Sub, exp, mantbits);
    call0(&mut b, shift_fn, vec![scratch.into(), by.into()]);
    b.emit(Stmt::Call {
        dsts: Vec::new(),
        callee: Callee::Func(shortest_fn),
        args: vec![
            scratch.into(),
            upper.into(),
            lower.into(),
            m.into(),
            exp.into(),
            mantbits.into(),
            bias.into(),
        ],
    });
    let r = call(&mut b, layout_fn, vec![neg.into(), scratch.into()]);
    b.emit(Stmt::Return(vec![r.into()]));
    let _ = (MAX_DIGITS, DIG);
    b.finish()
}
