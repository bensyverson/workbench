//! Exact decimal conversion in LIR, for `toF64` and float printing: a decimal number as digits in
//! a scratch block, shifted by powers of two until it holds the `f64`'s mantissa (the method of
//! Go's `strconv` decimal type, which is exact for any length of input). The scratch block is
//! allocated by the caller as a block shaped like a string (`SCRATCH_BYTES` long, byte length set
//! to its payload) so a drop of the string type frees it.
//!
//! Scratch layout, from the block's start: `nd` at 12 (the digits held), `dp` at 16 (the decimal
//! point's place among them), `trunc` at 20 (a nonzero digit was dropped), the digits as ASCII at
//! `DIG` (`MAX_DIGITS` of them), and a work area at `TMP`.

use crate::lir::{BinKind, Callee, Const, Func, FuncBuilder, FuncId, Label, LocalId, Mem, Op, Operand, ScalarTy, Stmt};

const I32: ScalarTy = ScalarTy::I32;
const I64: ScalarTy = ScalarTy::I64;

pub(super) const MAX_DIGITS: i32 = 800;
pub(super) const ND: u32 = 12;
pub(super) const DP: u32 = 16;
pub(super) const TRUNC: u32 = 20;
/// Nonzero: a tie rounds up, not to the even digit (an `f32`'s shortest text).
pub(super) const TIES_UP: u32 = 24;
pub(super) const DIG: u32 = 32;
const TMP: i32 = 32 + MAX_DIGITS;
/// The scratch block's size: header, digits and the work area (room for 19 more digits).
pub(super) const SCRATCH_BYTES: u32 = TMP as u32 + MAX_DIGITS as u32 + 32;

pub(super) fn c(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

pub(super) fn c64(n: i64) -> Operand {
    Operand::Const(Const::I64(n))
}

pub(super) fn bin(b: &mut FuncBuilder, k: BinKind, x: impl Into<Operand>, y: impl Into<Operand>) -> LocalId {
    b.let_(I32, Op::Bin(k, I32, x.into(), y.into()))
}

/// An `i64` operation (an `i32` result for a comparison).
pub(super) fn big(b: &mut FuncBuilder, k: BinKind, x: impl Into<Operand>, y: impl Into<Operand>) -> LocalId {
    let ty = match k {
        BinKind::Eq
        | BinKind::Ne
        | BinKind::LtS
        | BinKind::LtU
        | BinKind::GtS
        | BinKind::GtU
        | BinKind::LeS
        | BinKind::LeU
        | BinKind::GeS
        | BinKind::GeU => I32,
        _ => I64,
    };
    b.let_(ty, Op::Bin(k, I64, x.into(), y.into()))
}

pub(super) fn ld(b: &mut FuncBuilder, mem: Mem, addr: impl Into<Operand>, offset: u32) -> LocalId {
    b.let_(
        I32,
        Op::Load {
            mem,
            addr: addr.into(),
            offset,
        },
    )
}

pub(super) fn st(b: &mut FuncBuilder, mem: Mem, addr: impl Into<Operand>, offset: u32, value: impl Into<Operand>) {
    b.emit(Stmt::Store {
        mem,
        addr: addr.into(),
        offset,
        value: value.into(),
    });
}

pub(super) fn inc(b: &mut FuncBuilder, x: LocalId, by: impl Into<Operand>) {
    b.set(x, Op::Bin(BinKind::Add, I32, x.into(), by.into()));
}

pub(super) fn wide(b: &mut FuncBuilder, x: impl Into<Operand>) -> LocalId {
    b.let_(
        I64,
        Op::Convert {
            from: I32,
            to: I64,
            signed: false,
            a: x.into(),
        },
    )
}

pub(super) fn narrow(b: &mut FuncBuilder, x: impl Into<Operand>) -> LocalId {
    b.let_(
        I32,
        Op::Convert {
            from: I64,
            to: I32,
            signed: false,
            a: x.into(),
        },
    )
}

pub(super) fn call(b: &mut FuncBuilder, f: FuncId, args: Vec<Operand>) -> LocalId {
    let d = b.local(I32);
    b.emit(Stmt::Call {
        dsts: vec![d],
        callee: Callee::Func(f),
        args,
    });
    d
}

pub(super) fn call0(b: &mut FuncBuilder, f: FuncId, args: Vec<Operand>) {
    b.emit(Stmt::Call {
        dsts: Vec::new(),
        callee: Callee::Func(f),
        args,
    });
}

/// `while !stop() { body() }`: `stop` gives an `i32` that is nonzero to leave.
pub(super) fn until(
    b: &mut FuncBuilder,
    mut stop: impl FnMut(&mut FuncBuilder) -> LocalId,
    mut body: impl FnMut(&mut FuncBuilder, Label),
) {
    b.block(|b, out| {
        b.loop_(|b, top| {
            let done = stop(b);
            b.emit(Stmt::BrIf {
                cond: done.into(),
                label: out,
            });
            body(b, out);
            b.emit(Stmt::Br(top));
        });
    });
}

/// The address of digit `i` of scratch `d`.
pub(super) fn dig_at(b: &mut FuncBuilder, d: LocalId, i: impl Into<Operand>) -> LocalId {
    let a = bin(b, BinKind::Add, d, i);
    bin(b, BinKind::Add, a, c(DIG as i32))
}

pub(super) fn work_at(b: &mut FuncBuilder, d: LocalId, i: impl Into<Operand>) -> LocalId {
    let a = bin(b, BinKind::Add, d, i);
    bin(b, BinKind::Add, a, c(TMP))
}

/// `dec_trim(d)`: drops trailing zeros; no digits left puts the point at 0.
pub(super) fn trim() -> Func {
    let mut b = FuncBuilder::new("dec_trim", &[I32], &[], false);
    let d = b.param(0);
    let nd = ld(&mut b, Mem::I32, d, ND);
    until(
        &mut b,
        |b| {
            let none = bin(b, BinKind::Eq, nd, c(0));
            let last = bin(b, BinKind::Sub, nd, c(1));
            let at = dig_at(b, d, last);
            let x = ld(b, Mem::I8U, at, 0);
            let nz = bin(b, BinKind::Ne, x, c(48));
            // With no digits left the load above is of the byte before the digits: harmless.
            bin(b, BinKind::Or, none, nz)
        },
        |b, _| {
            b.set(nd, Op::Bin(BinKind::Sub, I32, nd.into(), c(1)));
        },
    );
    st(&mut b, Mem::I32, d, ND, nd);
    let none = bin(&mut b, BinKind::Eq, nd, c(0));
    b.if_(none, |b| st(b, Mem::I32, d, DP, c(0)));
    b.emit(Stmt::Return(vec![]));
    b.finish()
}

/// `dec_shr(d, k)`: divides by `2^k` (`k` in 1..=60), exactly.
pub(super) fn shr(trim_fn: FuncId) -> Func {
    let mut b = FuncBuilder::new("dec_shr", &[I32, I32], &[], false);
    let (d, k) = (b.param(0), b.param(1));
    let nd = ld(&mut b, Mem::I32, d, ND);
    let k64 = wide(&mut b, k);
    let (r, w) = (b.local(I32), b.local(I32));
    let n = b.local(I64);
    // Read digits (zeros past the end) until the number holds `k` bits.
    until(
        &mut b,
        |b| {
            let q = big(b, BinKind::ShrU, n, k64);
            big(b, BinKind::Ne, q, c64(0))
        },
        |b, _| {
            let end = bin(b, BinKind::GeU, r, nd);
            b.if_else(
                end,
                |b| {
                    let zero = big(b, BinKind::Eq, n, c64(0));
                    b.if_(zero, |b| {
                        st(b, Mem::I32, d, ND, c(0));
                        b.emit(Stmt::Return(vec![]));
                    });
                    b.set(n, Op::Bin(BinKind::Mul, I64, n.into(), c64(10)));
                },
                |b| {
                    let at = dig_at(b, d, r);
                    let x = ld(b, Mem::I8U, at, 0);
                    let x = wide(b, x);
                    let t = big(b, BinKind::Mul, n, c64(10));
                    let t = big(b, BinKind::Add, t, x);
                    let t = big(b, BinKind::Sub, t, c64(48));
                    b.set(n, Op::Move(t.into()));
                },
            );
            inc(b, r, c(1));
        },
    );
    let dp = ld(&mut b, Mem::I32, d, DP);
    let moved = bin(&mut b, BinKind::Sub, r, c(1));
    let dp = bin(&mut b, BinKind::Sub, dp, moved);
    st(&mut b, Mem::I32, d, DP, dp);
    let bit = big(&mut b, BinKind::Shl, c64(1), k64);
    let mask = big(&mut b, BinKind::Sub, bit, c64(1));
    // Each digit brings out a quotient digit; past the last, zeros bring out what is left.
    until(
        &mut b,
        |b| {
            let end = bin(b, BinKind::GeU, r, nd);
            let zero = big(b, BinKind::Eq, n, c64(0));
            bin(b, BinKind::And, end, zero)
        },
        |b, _| {
            let q = big(b, BinKind::ShrU, n, k64);
            let rem = big(b, BinKind::And, n, mask);
            let q32 = narrow(b, q);
            let room = bin(b, BinKind::LtS, w, c(MAX_DIGITS));
            b.if_else(
                room,
                |b| {
                    let at = dig_at(b, d, w);
                    let ch = bin(b, BinKind::Add, q32, c(48));
                    st(b, Mem::I8U, at, 0, ch);
                    inc(b, w, c(1));
                },
                |b| {
                    let nz = bin(b, BinKind::Ne, q32, c(0));
                    b.if_(nz, |b| st(b, Mem::I32, d, TRUNC, c(1)));
                },
            );
            let end = bin(b, BinKind::GeU, r, nd);
            let next = b.local(I64);
            b.set(next, Op::Move(c64(0)));
            let more = bin(b, BinKind::Eq, end, c(0));
            b.if_(more, |b| {
                let at = dig_at(b, d, r);
                let x = ld(b, Mem::I8U, at, 0);
                let x = wide(b, x);
                let t = big(b, BinKind::Sub, x, c64(48));
                b.set(next, Op::Move(t.into()));
            });
            let t = big(b, BinKind::Mul, rem, c64(10));
            let t = big(b, BinKind::Add, t, next);
            b.set(n, Op::Move(t.into()));
            inc(b, r, c(1));
        },
    );
    st(&mut b, Mem::I32, d, ND, w);
    call0(&mut b, trim_fn, vec![d.into()]);
    b.emit(Stmt::Return(vec![]));
    b.finish()
}

/// `dec_shl(d, k)`: multiplies by `2^k` (`k` in 1..=60), exactly (digits past `MAX_DIGITS` are
/// dropped, with `trunc` set when one is not zero).
pub(super) fn shl(trim_fn: FuncId) -> Func {
    let mut b = FuncBuilder::new("dec_shl", &[I32, I32], &[], false);
    let (d, k) = (b.param(0), b.param(1));
    let nd = ld(&mut b, Mem::I32, d, ND);
    let k64 = wide(&mut b, k);
    let (r, cnt) = (b.local(I32), b.local(I32));
    let carry = b.local(I64);
    b.set(r, Op::Move(nd.into()));
    // From the last digit up: the digit times `2^k` and the carry, least significant first.
    until(
        &mut b,
        |b| bin(b, BinKind::Eq, r, c(0)),
        |b, _| {
            b.set(r, Op::Bin(BinKind::Sub, I32, r.into(), c(1)));
            let at = dig_at(b, d, r);
            let x = ld(b, Mem::I8U, at, 0);
            let x = wide(b, x);
            let x = big(b, BinKind::Sub, x, c64(48));
            let v = big(b, BinKind::Shl, x, k64);
            let v = big(b, BinKind::Add, v, carry);
            let q = big(b, BinKind::DivU, v, c64(10));
            let q10 = big(b, BinKind::Mul, q, c64(10));
            let digit = big(b, BinKind::Sub, v, q10);
            let digit = narrow(b, digit);
            let ch = bin(b, BinKind::Add, digit, c(48));
            let to = work_at(b, d, cnt);
            st(b, Mem::I8U, to, 0, ch);
            inc(b, cnt, c(1));
            b.set(carry, Op::Move(q.into()));
        },
    );
    until(
        &mut b,
        |b| big(b, BinKind::Eq, carry, c64(0)),
        |b, _| {
            let q = big(b, BinKind::DivU, carry, c64(10));
            let q10 = big(b, BinKind::Mul, q, c64(10));
            let digit = big(b, BinKind::Sub, carry, q10);
            let digit = narrow(b, digit);
            let ch = bin(b, BinKind::Add, digit, c(48));
            let to = work_at(b, d, cnt);
            st(b, Mem::I8U, to, 0, ch);
            inc(b, cnt, c(1));
            b.set(carry, Op::Move(q.into()));
        },
    );
    // The most significant `MAX_DIGITS` go back, most significant first.
    let over = bin(&mut b, BinKind::GtS, cnt, c(MAX_DIGITS));
    let keep = b.let_(
        I32,
        Op::Select {
            cond: over.into(),
            a: c(MAX_DIGITS),
            b: cnt.into(),
        },
    );
    let lost = bin(&mut b, BinKind::Sub, cnt, keep);
    let i = b.local(I32);
    until(
        &mut b,
        |b| bin(b, BinKind::GeU, i, keep),
        |b, _| {
            let from = bin(b, BinKind::Sub, cnt, i);
            let from = bin(b, BinKind::Sub, from, c(1));
            let at = work_at(b, d, from);
            let x = ld(b, Mem::I8U, at, 0);
            let to = dig_at(b, d, i);
            st(b, Mem::I8U, to, 0, x);
            inc(b, i, c(1));
        },
    );
    let j = b.local(I32);
    until(
        &mut b,
        |b| bin(b, BinKind::GeU, j, lost),
        |b, _| {
            let at = work_at(b, d, j);
            let x = ld(b, Mem::I8U, at, 0);
            let nz = bin(b, BinKind::Ne, x, c(48));
            b.if_(nz, |b| st(b, Mem::I32, d, TRUNC, c(1)));
            inc(b, j, c(1));
        },
    );
    st(&mut b, Mem::I32, d, ND, keep);
    let dp = ld(&mut b, Mem::I32, d, DP);
    let grown = bin(&mut b, BinKind::Sub, cnt, nd);
    let dp = bin(&mut b, BinKind::Add, dp, grown);
    st(&mut b, Mem::I32, d, DP, dp);
    call0(&mut b, trim_fn, vec![d.into()]);
    b.emit(Stmt::Return(vec![]));
    b.finish()
}

/// `dec_shift(d, k)`: multiplies by `2^k` (a negative `k` divides), in steps of at most 60.
pub(super) fn shift(shl_fn: FuncId, shr_fn: FuncId) -> Func {
    let mut b = FuncBuilder::new("dec_shift", &[I32, I32], &[], false);
    let (d, k) = (b.param(0), b.param(1));
    let left = bin(&mut b, BinKind::GtS, k, c(0));
    let m = b.local(I32);
    b.if_else(
        left,
        |b| b.set(m, Op::Move(k.into())),
        |b| b.set(m, Op::Bin(BinKind::Sub, I32, c(0), k.into())),
    );
    until(
        &mut b,
        |b| bin(b, BinKind::LeS, m, c(0)),
        |b, _| {
            let big_step = bin(b, BinKind::GtS, m, c(60));
            let step = b.let_(
                I32,
                Op::Select {
                    cond: big_step.into(),
                    a: c(60),
                    b: m.into(),
                },
            );
            b.if_else(
                left,
                |b| call0(b, shl_fn, vec![d.into(), step.into()]),
                |b| call0(b, shr_fn, vec![d.into(), step.into()]),
            );
            b.set(m, Op::Bin(BinKind::Sub, I32, m.into(), step.into()));
        },
    );
    b.emit(Stmt::Return(vec![]));
    b.finish()
}

/// `dec_powtab(x) -> i32`: Go's table of the shifts that bring a decimal point of `x` places to 0.
pub(super) fn powtab() -> Func {
    let mut b = FuncBuilder::new("dec_powtab", &[I32], &[I32], false);
    let x = b.param(0);
    for (i, v) in [1, 3, 6, 9, 13, 16, 19, 23, 26].into_iter().enumerate() {
        let hit = bin(&mut b, BinKind::Eq, x, c(i as i32));
        b.if_(hit, |b| b.emit(Stmt::Return(vec![c(v)])));
    }
    b.emit(Stmt::Return(vec![c(27)]));
    b.finish()
}

/// `dec_round_int(d) -> i64`: the digits before the point as an integer, rounded half to even
/// (the whole 64 bits set when there are more than 20).
pub(super) fn round_int() -> Func {
    let mut b = FuncBuilder::new("dec_round_int", &[I32], &[I64], false);
    let d = b.param(0);
    let (nd, dp) = (ld(&mut b, Mem::I32, d, ND), ld(&mut b, Mem::I32, d, DP));
    let huge = bin(&mut b, BinKind::GtS, dp, c(20));
    b.if_(huge, |b| b.emit(Stmt::Return(vec![c64(-1)])));
    let (i, n) = (b.local(I32), b.local(I64));
    until(
        &mut b,
        |b| {
            let a = bin(b, BinKind::GeS, i, dp);
            let z = bin(b, BinKind::GeS, i, nd);
            bin(b, BinKind::Or, a, z)
        },
        |b, _| {
            let at = dig_at(b, d, i);
            let x = ld(b, Mem::I8U, at, 0);
            let x = wide(b, x);
            let t = big(b, BinKind::Mul, n, c64(10));
            let t = big(b, BinKind::Add, t, x);
            let t = big(b, BinKind::Sub, t, c64(48));
            b.set(n, Op::Move(t.into()));
            inc(b, i, c(1));
        },
    );
    until(
        &mut b,
        |b| bin(b, BinKind::GeS, i, dp),
        |b, _| {
            b.set(n, Op::Bin(BinKind::Mul, I64, n.into(), c64(10)));
            inc(b, i, c(1));
        },
    );
    // Round half to even at digit `dp`.
    let inside = bin(&mut b, BinKind::LtS, dp, nd);
    let nonneg = bin(&mut b, BinKind::GeS, dp, c(0));
    let inside = bin(&mut b, BinKind::And, inside, nonneg);
    b.if_(inside, |b| {
        let at = dig_at(b, d, dp);
        let x = ld(b, Mem::I8U, at, 0);
        let five = bin(b, BinKind::Eq, x, c(53));
        let last = bin(b, BinKind::Sub, nd, c(1));
        let at_end = bin(b, BinKind::Eq, dp, last);
        let tie = bin(b, BinKind::And, five, at_end);
        b.if_else(
            tie,
            |b| {
                let trunc = ld(b, Mem::I32, d, TRUNC);
                let prev = bin(b, BinKind::Sub, dp, c(1));
                let at = dig_at(b, d, prev);
                let y = ld(b, Mem::I8U, at, 0);
                let odd = bin(b, BinKind::And, y, c(1));
                let has_prev = bin(b, BinKind::GtS, dp, c(0));
                let odd = bin(b, BinKind::And, odd, has_prev);
                let up = bin(b, BinKind::Or, trunc, odd);
                b.if_(up, |b| {
                    b.set(n, Op::Bin(BinKind::Add, I64, n.into(), c64(1)));
                });
            },
            |b| {
                let ge5 = bin(b, BinKind::GeU, x, c(53));
                b.if_(ge5, |b| {
                    b.set(n, Op::Bin(BinKind::Add, I64, n.into(), c64(1)));
                });
            },
        );
    });
    b.emit(Stmt::Return(vec![n.into()]));
    b.finish()
}

/// `str_to_f64(s, d) -> (found, value)`: `[decide.conversions]`'s decimal grammar, or `inf` or
/// `nan`, to the nearest `f64` (ties to even). `d` is a scratch block.
pub(super) fn to_f64(shift_fn: FuncId, powtab_fn: FuncId, round_fn: FuncId) -> Func {
    let mut b = FuncBuilder::new("str_to_f64", &[I32, I32], &[I32, ScalarTy::F64], false);
    let (s, d) = (b.param(0), b.param(1));
    let fbits = |bits: i64| Operand::Const(Const::F64(f64::from_bits(bits as u64)));
    let none = |b: &mut FuncBuilder| b.emit(Stmt::Return(vec![c(0), fbits(0)]));
    let ls = ld(&mut b, Mem::I32, s, 4);
    let empty = bin(&mut b, BinKind::Eq, ls, c(0));
    b.if_(empty, |b| none(b));
    let (i, neg) = (b.local(I32), b.local(I32));
    let c0 = ld(&mut b, Mem::I8U, s, 12);
    let plus = bin(&mut b, BinKind::Eq, c0, c(43));
    let minus = bin(&mut b, BinKind::Eq, c0, c(45));
    let signed = bin(&mut b, BinKind::Or, plus, minus);
    b.set(neg, Op::Move(minus.into()));
    b.set(i, Op::Move(signed.into()));
    let signbit = b.let_(
        I64,
        Op::Select {
            cond: neg.into(),
            a: c64(i64::MIN),
            b: c64(0),
        },
    );
    // `inf` and `nan`, after the sign.
    let rest = bin(&mut b, BinKind::Sub, ls, i);
    let three = bin(&mut b, BinKind::Eq, rest, c(3));
    b.if_(three, |b| {
        let at = bin(b, BinKind::Add, s, i);
        let (x0, x1, x2) = (
            ld(b, Mem::I8U, at, 12),
            ld(b, Mem::I8U, at, 13),
            ld(b, Mem::I8U, at, 14),
        );
        let word = |b: &mut FuncBuilder, w: [i32; 3]| {
            let a = bin(b, BinKind::Eq, x0, c(w[0]));
            let bb = bin(b, BinKind::Eq, x1, c(w[1]));
            let cc = bin(b, BinKind::Eq, x2, c(w[2]));
            let ab = bin(b, BinKind::And, a, bb);
            bin(b, BinKind::And, ab, cc)
        };
        let inf = word(b, [105, 110, 102]);
        b.if_(inf, |b| {
            let bits = big(b, BinKind::Or, c64(0x7ff0_0000_0000_0000), signbit);
            let f = b.let_(
                ScalarTy::F64,
                Op::Reinterpret {
                    from: I64,
                    a: bits.into(),
                },
            );
            b.emit(Stmt::Return(vec![c(1), f.into()]));
        });
        let nan = word(b, [110, 97, 110]);
        b.if_(nan, |b| b.emit(Stmt::Return(vec![c(1), fbits(0x7ff8_0000_0000_0000)])));
    });
    // The digits, the point and the exponent.
    let (nd, nall, dp, sawdot, sawdig) = (b.local(I32), b.local(I32), b.local(I32), b.local(I32), b.local(I32));
    st(&mut b, Mem::I32, d, TRUNC, c(0));
    until(
        &mut b,
        |b| bin(b, BinKind::GeU, i, ls),
        |b, out| {
            let at = bin(b, BinKind::Add, s, i);
            let x = ld(b, Mem::I8U, at, 12);
            let dot = bin(b, BinKind::Eq, x, c(46));
            b.if_(dot, |b| {
                b.if_(sawdot, |b| none(b));
                b.set(sawdot, Op::Move(c(1)));
                b.set(dp, Op::Move(nall.into()));
                inc(b, i, c(1));
                // `continue`: the loop's `Br` follows this block's end; skip the rest by returning
                // to the top through the structure below.
            });
            let digit = bin(b, BinKind::Sub, x, c(48));
            let is_digit = bin(b, BinKind::LeU, digit, c(9));
            let plain = bin(b, BinKind::Eq, dot, c(0));
            let take = bin(b, BinKind::And, is_digit, plain);
            let other = bin(b, BinKind::Or, dot, is_digit);
            let other = bin(b, BinKind::Eq, other, c(0));
            b.emit(Stmt::BrIf {
                cond: other.into(),
                label: out,
            });
            b.if_(take, |b| {
                b.set(sawdig, Op::Move(c(1)));
                let zero = bin(b, BinKind::Eq, x, c(48));
                let lead = bin(b, BinKind::Eq, nall, c(0));
                let skip = bin(b, BinKind::And, zero, lead);
                b.if_else(
                    skip,
                    |b| b.set(dp, Op::Bin(BinKind::Sub, I32, dp.into(), c(1))),
                    |b| {
                        let room = bin(b, BinKind::LtS, nd, c(MAX_DIGITS));
                        b.if_else(
                            room,
                            |b| {
                                let to = dig_at(b, d, nd);
                                st(b, Mem::I8U, to, 0, x);
                                inc(b, nd, c(1));
                            },
                            |b| {
                                let nz = bin(b, BinKind::Ne, x, c(48));
                                b.if_(nz, |b| st(b, Mem::I32, d, TRUNC, c(1)));
                            },
                        );
                        inc(b, nall, c(1));
                    },
                );
                inc(b, i, c(1));
            });
        },
    );
    let seen = bin(&mut b, BinKind::Eq, sawdig, c(0));
    b.if_(seen, |b| none(b));
    let no_dot = bin(&mut b, BinKind::Eq, sawdot, c(0));
    b.if_(no_dot, |b| b.set(dp, Op::Move(nall.into())));
    // An exponent.
    let more = bin(&mut b, BinKind::LtU, i, ls);
    b.if_(more, |b| {
        let at = bin(b, BinKind::Add, s, i);
        let x = ld(b, Mem::I8U, at, 12);
        let lower = bin(b, BinKind::Or, x, c(32));
        let is_e = bin(b, BinKind::Eq, lower, c(101));
        b.if_(is_e, |b| {
            inc(b, i, c(1));
            let end = bin(b, BinKind::GeU, i, ls);
            b.if_(end, |b| none(b));
            let at = bin(b, BinKind::Add, s, i);
            let x = ld(b, Mem::I8U, at, 12);
            let esign = b.local(I32);
            b.set(esign, Op::Move(c(1)));
            let plus = bin(b, BinKind::Eq, x, c(43));
            let minus = bin(b, BinKind::Eq, x, c(45));
            let any = bin(b, BinKind::Or, plus, minus);
            b.if_(minus, |b| b.set(esign, Op::Move(c(-1))));
            inc(b, i, any);
            let end = bin(b, BinKind::GeU, i, ls);
            b.if_(end, |b| none(b));
            let e = b.local(I32);
            let first = bin(b, BinKind::Add, s, i);
            let x = ld(b, Mem::I8U, first, 12);
            let digit = bin(b, BinKind::Sub, x, c(48));
            let bad = bin(b, BinKind::GtU, digit, c(9));
            b.if_(bad, |b| none(b));
            until(
                b,
                |b| {
                    let end = bin(b, BinKind::GeU, i, ls);
                    let at = bin(b, BinKind::Add, s, i);
                    let x = ld(b, Mem::I8U, at, 12);
                    let digit = bin(b, BinKind::Sub, x, c(48));
                    let not = bin(b, BinKind::GtU, digit, c(9));
                    bin(b, BinKind::Or, end, not)
                },
                |b, _| {
                    let at = bin(b, BinKind::Add, s, i);
                    let x = ld(b, Mem::I8U, at, 12);
                    let digit = bin(b, BinKind::Sub, x, c(48));
                    let small = bin(b, BinKind::LtS, e, c(10000));
                    b.if_(small, |b| {
                        let t = bin(b, BinKind::Mul, e, c(10));
                        let t = bin(b, BinKind::Add, t, digit);
                        b.set(e, Op::Move(t.into()));
                    });
                    inc(b, i, c(1));
                },
            );
            let scaled = bin(b, BinKind::Mul, e, esign);
            inc(b, dp, scaled);
        });
    });
    let junk = bin(&mut b, BinKind::Ne, i, ls);
    b.if_(junk, |b| none(b));
    let as_f64 = |b: &mut FuncBuilder, bits: LocalId| {
        let f = b.let_(
            ScalarTy::F64,
            Op::Reinterpret {
                from: I64,
                a: bits.into(),
            },
        );
        b.emit(Stmt::Return(vec![c(1), f.into()]));
    };
    let zero = bin(&mut b, BinKind::Eq, nd, c(0));
    b.if_(zero, |b| {
        let f = b.let_(
            ScalarTy::F64,
            Op::Reinterpret {
                from: I64,
                a: signbit.into(),
            },
        );
        b.emit(Stmt::Return(vec![c(1), f.into()]));
    });
    let inf_bits = big(&mut b, BinKind::Or, c64(0x7ff0_0000_0000_0000), signbit);
    let huge = bin(&mut b, BinKind::GtS, dp, c(310));
    b.if_(huge, |b| as_f64(b, inf_bits));
    let tiny = bin(&mut b, BinKind::LtS, dp, c(-330));
    b.if_(tiny, |b| as_f64(b, signbit));
    st(&mut b, Mem::I32, d, ND, nd);
    st(&mut b, Mem::I32, d, DP, dp);
    let exp = b.local(I32);
    // Scale by powers of two until the number is in [0.5, 1).
    until(
        &mut b,
        |b| {
            let p = ld(b, Mem::I32, d, DP);
            bin(b, BinKind::LeS, p, c(0))
        },
        |b, _| {
            let p = ld(b, Mem::I32, d, DP);
            let n = call(b, powtab_fn, vec![p.into()]);
            let neg_n = bin(b, BinKind::Sub, c(0), n);
            call0(b, shift_fn, vec![d.into(), neg_n.into()]);
            inc(b, exp, n);
        },
    );
    until(
        &mut b,
        |b| {
            let p = ld(b, Mem::I32, d, DP);
            let below = bin(b, BinKind::LtS, p, c(0));
            let at0 = bin(b, BinKind::Eq, p, c(0));
            let first = ld(b, Mem::I8U, d, DIG);
            let small = bin(b, BinKind::LtU, first, c(53));
            let edge = bin(b, BinKind::And, at0, small);
            let go = bin(b, BinKind::Or, below, edge);
            bin(b, BinKind::Eq, go, c(0))
        },
        |b, _| {
            let p = ld(b, Mem::I32, d, DP);
            let neg_p = bin(b, BinKind::Sub, c(0), p);
            let n = call(b, powtab_fn, vec![neg_p.into()]);
            call0(b, shift_fn, vec![d.into(), n.into()]);
            b.set(exp, Op::Bin(BinKind::Sub, I32, exp.into(), n.into()));
        },
    );
    // [0.5, 1) to [1, 2); a denormal's exponent is the least one.
    b.set(exp, Op::Bin(BinKind::Sub, I32, exp.into(), c(1)));
    let low = bin(&mut b, BinKind::LtS, exp, c(-1022));
    b.if_(low, |b| {
        let n = bin(b, BinKind::Sub, c(-1022), exp);
        let neg_n = bin(b, BinKind::Sub, c(0), n);
        call0(b, shift_fn, vec![d.into(), neg_n.into()]);
        inc(b, exp, n);
    });
    let biased = bin(&mut b, BinKind::Add, exp, c(1023));
    let over = bin(&mut b, BinKind::GeS, biased, c(2047));
    b.if_(over, |b| as_f64(b, inf_bits));
    call0(&mut b, shift_fn, vec![d.into(), c(53)]);
    let mant = b.local(I64);
    let m = b.local(I64);
    b.emit(Stmt::Call {
        dsts: vec![m],
        callee: Callee::Func(round_fn),
        args: vec![d.into()],
    });
    b.set(mant, Op::Move(m.into()));
    let carried = big(&mut b, BinKind::Eq, mant, c64(1 << 53));
    b.if_(carried, |b| {
        b.set(mant, Op::Bin(BinKind::ShrU, I64, mant.into(), c64(1)));
        inc(b, exp, c(1));
        let biased = bin(b, BinKind::Add, exp, c(1023));
        let over = bin(b, BinKind::GeS, biased, c(2047));
        b.if_(over, |b| as_f64(b, inf_bits));
    });
    let hidden = big(&mut b, BinKind::And, mant, c64(1 << 52));
    let denormal = big(&mut b, BinKind::Eq, hidden, c64(0));
    b.if_(denormal, |b| b.set(exp, Op::Move(c(-1023))));
    let frac = big(&mut b, BinKind::And, mant, c64((1 << 52) - 1));
    let biased = bin(&mut b, BinKind::Add, exp, c(1023));
    let biased = bin(&mut b, BinKind::And, biased, c(0x7ff));
    let biased = wide(&mut b, biased);
    let high = big(&mut b, BinKind::Shl, biased, c64(52));
    let bits = big(&mut b, BinKind::Or, frac, high);
    let bits = big(&mut b, BinKind::Or, bits, signbit);
    as_f64(&mut b, bits);
    b.finish()
}
