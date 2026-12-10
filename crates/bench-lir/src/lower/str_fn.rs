//! The string functions the lowering writes in LIR once per program and calls (like `helpers.rs`):
//! prefix test, non-overlapping match count and replacement, UTF-16 units and decimal text of an
//! integer. A string block is `[count, byte length, code point count, bytes...]`, UTF-8 inside.
//! None has a status: what traps (the cells a result costs) is charged by the caller, before the
//! function that allocates it runs.

use super::Lowerer;
use super::dec;
use super::fmt;
use super::spec;
use super::str_more as more;
use crate::lir::{BinKind, Const, FuncBuilder, FuncId, LocalId, Mem, Op, Operand, ScalarTy, Stmt};

const I32: ScalarTy = ScalarTy::I32;

/// The functions of this file, by what they do.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum StrFn {
    Starts,
    MatchAt,
    Count,
    Replace,
    UnitsCount,
    UnitsFill,
    IntShow,
    IntShow64,
    CharStr,
    IsSpace,
    Cp,
    Put,
    Sub,
    ByteAt,
    CpIndex,
    Find,
    Ends,
    CharsFill,
    FromChars,
    FromUnits,
    Trim,
    SplitFill,
    Words,
    Repeat,
    ToInt,
    DecTrim,
    DecShr,
    DecShl,
    DecShift,
    DecPow,
    DecRound,
    ToF64,
    FromUtf8,
    DecAssign,
    DecRoundDown,
    DecRoundUp,
    DecShouldUp,
    DecRoundNear,
    DecShortest,
    Layout,
    ShowFloat,
    Hex,
    Zeros,
    Commas,
    ToFixed,
}

fn c(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

fn bin(b: &mut FuncBuilder, k: BinKind, x: impl Into<Operand>, y: impl Into<Operand>) -> LocalId {
    b.let_(I32, Op::Bin(k, I32, x.into(), y.into()))
}

fn load(b: &mut FuncBuilder, mem: Mem, addr: impl Into<Operand>, offset: u32) -> LocalId {
    b.let_(
        I32,
        Op::Load {
            mem,
            addr: addr.into(),
            offset,
        },
    )
}

fn store(b: &mut FuncBuilder, mem: Mem, addr: impl Into<Operand>, offset: u32, value: impl Into<Operand>) {
    b.emit(Stmt::Store {
        mem,
        addr: addr.into(),
        offset,
        value: value.into(),
    });
}

fn call(b: &mut FuncBuilder, f: FuncId, args: Vec<Operand>) -> LocalId {
    let d = b.local(I32);
    b.emit(Stmt::Call {
        dsts: vec![d],
        callee: crate::lir::Callee::Func(f),
        args,
    });
    d
}

impl Lowerer<'_> {
    /// The function `f`, written the first time it is asked for.
    pub(super) fn str_fn(&mut self, f: StrFn) -> FuncId {
        if let Some(id) = self.str_fns.get(&f) {
            return *id;
        }
        let func = match f {
            StrFn::Starts => starts(),
            StrFn::MatchAt => match_at(),
            StrFn::Count => {
                let m = self.str_fn(StrFn::MatchAt);
                count(m)
            }
            StrFn::Replace => {
                let m = self.str_fn(StrFn::MatchAt);
                replace(m)
            }
            StrFn::UnitsCount => units_count(),
            StrFn::UnitsFill => units_fill(),
            StrFn::IntShow => int_show(),
            StrFn::IntShow64 => int_show64(),
            StrFn::CharStr => char_str(),
            StrFn::IsSpace => more::is_space(),
            StrFn::Cp => more::cp_at(),
            StrFn::Put => more::put(),
            StrFn::Sub => more::sub(),
            StrFn::ByteAt => more::byte_at(),
            StrFn::CpIndex => more::cp_index(),
            StrFn::Find => {
                let m = self.str_fn(StrFn::MatchAt);
                more::find(m)
            }
            StrFn::Ends => {
                let m = self.str_fn(StrFn::MatchAt);
                more::ends(m)
            }
            StrFn::CharsFill => {
                let cp = self.str_fn(StrFn::Cp);
                more::chars_fill(cp)
            }
            StrFn::FromChars => {
                let put = self.str_fn(StrFn::Put);
                more::from_chars(put)
            }
            StrFn::FromUnits => {
                let put = self.str_fn(StrFn::Put);
                more::from_units(put)
            }
            StrFn::Trim => {
                let (sp, cp) = (self.str_fn(StrFn::IsSpace), self.str_fn(StrFn::Cp));
                more::trim_range(sp, cp)
            }
            StrFn::SplitFill => {
                let (m, cp, sub) = (
                    self.str_fn(StrFn::MatchAt),
                    self.str_fn(StrFn::Cp),
                    self.str_fn(StrFn::Sub),
                );
                more::split_fill(m, cp, sub)
            }
            StrFn::Words => {
                let (sp, cp, sub) = (
                    self.str_fn(StrFn::IsSpace),
                    self.str_fn(StrFn::Cp),
                    self.str_fn(StrFn::Sub),
                );
                more::words(sp, cp, sub)
            }
            StrFn::Repeat => more::repeat(),
            StrFn::ToInt => more::to_int(),
            StrFn::FromUtf8 => more::from_utf8(),
            StrFn::DecAssign => {
                let t = self.str_fn(StrFn::DecTrim);
                fmt::assign(t)
            }
            StrFn::DecRoundDown => {
                let t = self.str_fn(StrFn::DecTrim);
                fmt::round_down(t)
            }
            StrFn::DecRoundUp => fmt::round_up(),
            StrFn::DecShouldUp => fmt::should_up(),
            StrFn::DecRoundNear => {
                let (u, d, s) = (
                    self.str_fn(StrFn::DecRoundUp),
                    self.str_fn(StrFn::DecRoundDown),
                    self.str_fn(StrFn::DecShouldUp),
                );
                fmt::round(u, d, s)
            }
            StrFn::DecShortest => {
                let (a, sh, r, d, u) = (
                    self.str_fn(StrFn::DecAssign),
                    self.str_fn(StrFn::DecShift),
                    self.str_fn(StrFn::DecRoundNear),
                    self.str_fn(StrFn::DecRoundDown),
                    self.str_fn(StrFn::DecRoundUp),
                );
                fmt::shortest(a, sh, r, d, u)
            }
            StrFn::Layout => fmt::layout(),
            StrFn::ShowFloat => {
                let (a, sh, s, l) = (
                    self.str_fn(StrFn::DecAssign),
                    self.str_fn(StrFn::DecShift),
                    self.str_fn(StrFn::DecShortest),
                    self.str_fn(StrFn::Layout),
                );
                fmt::show_float(a, sh, s, l, dec::SCRATCH_BYTES as i32)
            }
            StrFn::Hex => spec::hex(),
            StrFn::Zeros => spec::zeros(),
            StrFn::Commas => spec::commas(),
            StrFn::ToFixed => {
                let (a, sh, r, s) = (
                    self.str_fn(StrFn::DecAssign),
                    self.str_fn(StrFn::DecShift),
                    self.str_fn(StrFn::DecRoundNear),
                    self.str_fn(StrFn::ShowFloat),
                );
                spec::to_fixed(a, sh, r, s)
            }
            StrFn::DecTrim => dec::trim(),
            StrFn::DecShr => {
                let t = self.str_fn(StrFn::DecTrim);
                dec::shr(t)
            }
            StrFn::DecShl => {
                let t = self.str_fn(StrFn::DecTrim);
                dec::shl(t)
            }
            StrFn::DecShift => {
                let (l, r) = (self.str_fn(StrFn::DecShl), self.str_fn(StrFn::DecShr));
                dec::shift(l, r)
            }
            StrFn::DecPow => dec::powtab(),
            StrFn::DecRound => dec::round_int(),
            StrFn::ToF64 => {
                let (sh, p, r) = (
                    self.str_fn(StrFn::DecShift),
                    self.str_fn(StrFn::DecPow),
                    self.str_fn(StrFn::DecRound),
                );
                dec::to_f64(sh, p, r)
            }
        };
        let id = self.out.add_func(func);
        self.str_fns.insert(f, id);
        id
    }
}

/// `str_starts(s, p) -> i32`: whether `s` begins with `p`'s bytes.
fn starts() -> crate::lir::Func {
    let mut b = FuncBuilder::new("str_starts", &[I32, I32], &[I32], false);
    let (s, p) = (b.param(0), b.param(1));
    let (ls, lp) = (load(&mut b, Mem::I32, s, 4), load(&mut b, Mem::I32, p, 4));
    let longer = bin(&mut b, BinKind::GtU, lp, ls);
    b.if_(longer, |b| b.emit(Stmt::Return(vec![c(0)])));
    let i = b.local(I32);
    b.loop_(|b, top| {
        let done = bin(b, BinKind::GeU, i, lp);
        b.if_(done, |b| b.emit(Stmt::Return(vec![c(1)])));
        let (a, q) = (bin(b, BinKind::Add, s, i), bin(b, BinKind::Add, p, i));
        let (x, y) = (load(b, Mem::I8U, a, 12), load(b, Mem::I8U, q, 12));
        let ne = bin(b, BinKind::Ne, x, y);
        b.if_(ne, |b| b.emit(Stmt::Return(vec![c(0)])));
        b.set(i, Op::Bin(BinKind::Add, I32, i.into(), c(1)));
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![c(1)]));
    b.finish()
}

/// `str_match_at(s, i, old) -> i32`: whether `old` (not empty) is at byte `i` of `s`, `i` within
/// `s` (so a match past the end is a mismatch).
fn match_at() -> crate::lir::Func {
    let mut b = FuncBuilder::new("str_match_at", &[I32, I32, I32], &[I32], false);
    let (s, at, old) = (b.param(0), b.param(1), b.param(2));
    let (ls, lo) = (load(&mut b, Mem::I32, s, 4), load(&mut b, Mem::I32, old, 4));
    let end = bin(&mut b, BinKind::Add, at, lo);
    let past = bin(&mut b, BinKind::GtU, end, ls);
    b.if_(past, |b| b.emit(Stmt::Return(vec![c(0)])));
    let base = bin(&mut b, BinKind::Add, s, at);
    let j = b.local(I32);
    b.loop_(|b, top| {
        let done = bin(b, BinKind::GeU, j, lo);
        b.if_(done, |b| b.emit(Stmt::Return(vec![c(1)])));
        let (a, q) = (bin(b, BinKind::Add, base, j), bin(b, BinKind::Add, old, j));
        let (x, y) = (load(b, Mem::I8U, a, 12), load(b, Mem::I8U, q, 12));
        let ne = bin(b, BinKind::Ne, x, y);
        b.if_(ne, |b| b.emit(Stmt::Return(vec![c(0)])));
        b.set(j, Op::Bin(BinKind::Add, I32, j.into(), c(1)));
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![c(1)]));
    b.finish()
}

/// `str_count(s, old) -> i32`: the matches of `old` in `s`, left to right and not overlapping
/// (0 for an empty `old`).
fn count(m: FuncId) -> crate::lir::Func {
    let mut b = FuncBuilder::new("str_count", &[I32, I32], &[I32], false);
    let (s, old) = (b.param(0), b.param(1));
    let (ls, lo) = (load(&mut b, Mem::I32, s, 4), load(&mut b, Mem::I32, old, 4));
    let (i, hits) = (b.local(I32), b.local(I32));
    let empty = bin(&mut b, BinKind::Eq, lo, c(0));
    b.if_(empty, |b| b.emit(Stmt::Return(vec![c(0)])));
    b.loop_(|b, top| {
        let done = bin(b, BinKind::GeU, i, ls);
        b.if_(done, |b| b.emit(Stmt::Return(vec![hits.into()])));
        let hit = call(b, m, vec![s.into(), i.into(), old.into()]);
        b.if_else(
            hit,
            |b| {
                b.set(hits, Op::Bin(BinKind::Add, I32, hits.into(), c(1)));
                b.set(i, Op::Bin(BinKind::Add, I32, i.into(), lo.into()));
            },
            |b| b.set(i, Op::Bin(BinKind::Add, I32, i.into(), c(1))),
        );
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![hits.into()]));
    b.finish()
}

/// `str_replace(s, old, new, hits, chars) -> s'`: a new string of `s` with each of the `hits`
/// matches of `old` (not empty, or `hits` is 0) replaced by `new`, whose code point count is
/// `chars`.
fn replace(m: FuncId) -> crate::lir::Func {
    let mut b = FuncBuilder::new("str_replace", &[I32; 5], &[I32], false);
    let (s, old, new, hits, chars) = (b.param(0), b.param(1), b.param(2), b.param(3), b.param(4));
    let (ls, lo, ln) = (
        load(&mut b, Mem::I32, s, 4),
        load(&mut b, Mem::I32, old, 4),
        load(&mut b, Mem::I32, new, 4),
    );
    let delta = bin(&mut b, BinKind::Sub, ln, lo);
    let grow = bin(&mut b, BinKind::Mul, hits, delta);
    let len = bin(&mut b, BinKind::Add, ls, grow);
    let size = bin(&mut b, BinKind::Add, len, c(12));
    let p = b.local(I32);
    b.emit(Stmt::Alloc {
        dst: p,
        size: size.into(),
    });
    store(&mut b, Mem::I32, p, 4, len);
    store(&mut b, Mem::I32, p, 8, chars);
    let (i, w) = (b.local(I32), b.local(I32));
    let some = bin(&mut b, BinKind::Ne, lo, c(0));
    b.loop_(|b, top| {
        let done = bin(b, BinKind::GeU, i, ls);
        b.if_(done, |b| b.emit(Stmt::Return(vec![p.into()])));
        let hit = call(b, m, vec![s.into(), i.into(), old.into()]);
        let hit = bin(b, BinKind::And, hit, some);
        b.if_else(
            hit,
            |b| {
                let to = bin(b, BinKind::Add, p, w);
                let to = bin(b, BinKind::Add, to, c(12));
                let from = bin(b, BinKind::Add, new, c(12));
                b.emit(Stmt::Copy {
                    dst: to.into(),
                    src: from.into(),
                    len: ln.into(),
                });
                b.set(w, Op::Bin(BinKind::Add, I32, w.into(), ln.into()));
                b.set(i, Op::Bin(BinKind::Add, I32, i.into(), lo.into()));
            },
            |b| {
                let from = bin(b, BinKind::Add, s, i);
                let byte = load(b, Mem::I8U, from, 12);
                let to = bin(b, BinKind::Add, p, w);
                store(b, Mem::I8U, to, 12, byte);
                b.set(w, Op::Bin(BinKind::Add, I32, w.into(), c(1)));
                b.set(i, Op::Bin(BinKind::Add, I32, i.into(), c(1)));
            },
        );
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![p.into()]));
    b.finish()
}

/// `str_units_count(s) -> i32`: the UTF-16 code units of `s`: one per byte that starts a code
/// point, and one more for a four-byte one (a surrogate pair).
fn units_count() -> crate::lir::Func {
    let mut b = FuncBuilder::new("str_units_count", &[I32], &[I32], false);
    let s = b.param(0);
    let ls = load(&mut b, Mem::I32, s, 4);
    let (i, n) = (b.local(I32), b.local(I32));
    b.loop_(|b, top| {
        let done = bin(b, BinKind::GeU, i, ls);
        b.if_(done, |b| b.emit(Stmt::Return(vec![n.into()])));
        let a = bin(b, BinKind::Add, s, i);
        let byte = load(b, Mem::I8U, a, 12);
        let tag = bin(b, BinKind::And, byte, c(0xC0));
        let starts = bin(b, BinKind::Ne, tag, c(0x80));
        let wide = bin(b, BinKind::GeU, byte, c(0xF0));
        let add = bin(b, BinKind::Add, starts, wide);
        b.set(n, Op::Bin(BinKind::Add, I32, n.into(), add.into()));
        b.set(i, Op::Bin(BinKind::Add, I32, i.into(), c(1)));
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![n.into()]));
    b.finish()
}

/// `str_units_fill(s, out) -> i32`: writes `s`'s UTF-16 code units as 16-bit items from `out`.
fn units_fill() -> crate::lir::Func {
    let mut b = FuncBuilder::new("str_units_fill", &[I32, I32], &[I32], false);
    let (s, out) = (b.param(0), b.param(1));
    let ls = load(&mut b, Mem::I32, s, 4);
    let (i, w) = (b.local(I32), b.local(I32));
    b.loop_(|b, top| {
        let done = bin(b, BinKind::GeU, i, ls);
        b.if_(done, |b| b.emit(Stmt::Return(vec![c(0)])));
        let a = bin(b, BinKind::Add, s, i);
        let b0 = load(b, Mem::I8U, a, 12);
        // The continuation bytes are read only where the lead byte says they exist: a read past the
        // last byte of the string's block can leave the region.
        // The payload bits of a continuation byte, shifted into place.
        let cont = |b: &mut FuncBuilder, byte: LocalId, shift: i32| {
            let m = bin(b, BinKind::And, byte, c(0x3F));
            bin(b, BinKind::Shl, m, c(shift))
        };
        let ascii = bin(b, BinKind::LtU, b0, c(0x80));
        let two = bin(b, BinKind::LtU, b0, c(0xE0));
        let three = bin(b, BinKind::LtU, b0, c(0xF0));
        let cp = b.local(I32);
        let step = b.local(I32);
        b.if_else(
            ascii,
            |b| {
                b.set(cp, Op::Move(b0.into()));
                b.set(step, Op::Move(c(1)));
            },
            |b| {
                b.if_else(
                    two,
                    |b| {
                        let hi = bin(b, BinKind::And, b0, c(0x1F));
                        let hi = bin(b, BinKind::Shl, hi, c(6));
                        let b1 = load(b, Mem::I8U, a, 13);
                        let lo = bin(b, BinKind::And, b1, c(0x3F));
                        let v = bin(b, BinKind::Or, hi, lo);
                        b.set(cp, Op::Move(v.into()));
                        b.set(step, Op::Move(c(2)));
                    },
                    |b| {
                        b.if_else(
                            three,
                            |b| {
                                let hi = bin(b, BinKind::And, b0, c(0x0F));
                                let hi = bin(b, BinKind::Shl, hi, c(12));
                                let (b1, b2) = (load(b, Mem::I8U, a, 13), load(b, Mem::I8U, a, 14));
                                let mid = cont(b, b1, 6);
                                let lo = bin(b, BinKind::And, b2, c(0x3F));
                                let v = bin(b, BinKind::Or, hi, mid);
                                let v = bin(b, BinKind::Or, v, lo);
                                b.set(cp, Op::Move(v.into()));
                                b.set(step, Op::Move(c(3)));
                            },
                            |b| {
                                let hi = bin(b, BinKind::And, b0, c(0x07));
                                let hi = bin(b, BinKind::Shl, hi, c(18));
                                let (b1, b2, b3) = (
                                    load(b, Mem::I8U, a, 13),
                                    load(b, Mem::I8U, a, 14),
                                    load(b, Mem::I8U, a, 15),
                                );
                                let m1 = cont(b, b1, 12);
                                let m2 = cont(b, b2, 6);
                                let lo = bin(b, BinKind::And, b3, c(0x3F));
                                let v = bin(b, BinKind::Or, hi, m1);
                                let v = bin(b, BinKind::Or, v, m2);
                                let v = bin(b, BinKind::Or, v, lo);
                                b.set(cp, Op::Move(v.into()));
                                b.set(step, Op::Move(c(4)));
                            },
                        );
                    },
                );
            },
        );
        let at = bin(b, BinKind::Shl, w, c(1));
        let at = bin(b, BinKind::Add, out, at);
        let pair = bin(b, BinKind::GeU, cp, c(0x10000));
        b.if_else(
            pair,
            |b| {
                let x = bin(b, BinKind::Sub, cp, c(0x10000));
                let hi = bin(b, BinKind::ShrU, x, c(10));
                let hi = bin(b, BinKind::Add, hi, c(0xD800));
                let lo = bin(b, BinKind::And, x, c(0x3FF));
                let lo = bin(b, BinKind::Add, lo, c(0xDC00));
                store(b, Mem::I16U, at, 0, hi);
                store(b, Mem::I16U, at, 2, lo);
                b.set(w, Op::Bin(BinKind::Add, I32, w.into(), c(2)));
            },
            |b| {
                store(b, Mem::I16U, at, 0, cp);
                b.set(w, Op::Bin(BinKind::Add, I32, w.into(), c(1)));
            },
        );
        b.set(i, Op::Bin(BinKind::Add, I32, i.into(), step.into()));
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![c(0)]));
    b.finish()
}

/// `int_show(v, signed) -> s`: the decimal text of `v`, read as an `i32` when `signed` is not 0,
/// else as a `u32`.
fn int_show() -> crate::lir::Func {
    let mut b = FuncBuilder::new("int_show", &[I32, I32], &[I32], false);
    let (v, signed) = (b.param(0), b.param(1));
    let below = bin(&mut b, BinKind::LtS, v, c(0));
    let neg = bin(&mut b, BinKind::And, below, signed);
    let flipped = bin(&mut b, BinKind::Sub, c(0), v);
    let mag = b.let_(
        I32,
        Op::Select {
            cond: neg.into(),
            a: flipped.into(),
            b: v.into(),
        },
    );
    // Digits: one, and one more for each power of ten the magnitude reaches.
    let mut digits = b.let_(I32, Op::Move(c(1)));
    let mut power: u32 = 10;
    for _ in 0..9 {
        let reach = bin(&mut b, BinKind::GeU, mag, c(power as i32));
        digits = bin(&mut b, BinKind::Add, digits, reach);
        power = power.wrapping_mul(10);
    }
    let len = bin(&mut b, BinKind::Add, digits, neg);
    let size = bin(&mut b, BinKind::Add, len, c(12));
    let p = b.local(I32);
    b.emit(Stmt::Alloc {
        dst: p,
        size: size.into(),
    });
    store(&mut b, Mem::I32, p, 4, len);
    store(&mut b, Mem::I32, p, 8, len);
    b.if_(neg, |b| store(b, Mem::I8U, p, 12, c(45)));
    let (rest, at) = (b.let_(I32, Op::Move(mag.into())), b.local(I32));
    b.set(at, Op::Move(len.into()));
    b.loop_(|b, top| {
        b.set(at, Op::Bin(BinKind::Sub, I32, at.into(), c(1)));
        let d = bin(b, BinKind::RemU, rest, c(10));
        let ch = bin(b, BinKind::Add, d, c(48));
        let to = bin(b, BinKind::Add, p, at);
        store(b, Mem::I8U, to, 12, ch);
        b.set(rest, Op::Bin(BinKind::DivU, I32, rest.into(), c(10)));
        let more = bin(b, BinKind::Ne, rest, c(0));
        b.if_(more, |b| b.emit(Stmt::Br(top)));
        b.emit(Stmt::Return(vec![p.into()]));
    });
    b.emit(Stmt::Return(vec![p.into()]));
    b.finish()
}

/// `int_show64(v, signed) -> s`: the decimal text of the `i64` `v`, read as a `u64` when `signed` is 0.
fn int_show64() -> crate::lir::Func {
    const I64: ScalarTy = ScalarTy::I64;
    let c64 = |n: i64| Operand::Const(Const::I64(n));
    let mut b = FuncBuilder::new("int_show64", &[I64, I32], &[I32], false);
    let (v, signed) = (b.param(0), b.param(1));
    let below = b.let_(I32, Op::Bin(BinKind::LtS, I64, v.into(), c64(0)));
    let neg = bin(&mut b, BinKind::And, below, signed);
    let flipped = b.let_(I64, Op::Bin(BinKind::Sub, I64, c64(0), v.into()));
    let mag = b.let_(
        I64,
        Op::Select {
            cond: neg.into(),
            a: flipped.into(),
            b: v.into(),
        },
    );
    // Digits: one, and one more for each power of ten the magnitude reaches (up to 10^19).
    let mut digits = b.let_(I32, Op::Move(c(1)));
    let mut power: u64 = 10;
    for _ in 0..19 {
        let reach = b.let_(I32, Op::Bin(BinKind::GeU, I64, mag.into(), c64(power as i64)));
        digits = bin(&mut b, BinKind::Add, digits, reach);
        power = power.wrapping_mul(10);
    }
    let len = bin(&mut b, BinKind::Add, digits, neg);
    let size = bin(&mut b, BinKind::Add, len, c(12));
    let p = b.local(I32);
    b.emit(Stmt::Alloc {
        dst: p,
        size: size.into(),
    });
    store(&mut b, Mem::I32, p, 4, len);
    store(&mut b, Mem::I32, p, 8, len);
    b.if_(neg, |b| store(b, Mem::I8U, p, 12, c(45)));
    let (rest, at) = (b.let_(I64, Op::Move(mag.into())), b.local(I32));
    b.set(at, Op::Move(len.into()));
    b.loop_(|b, top| {
        b.set(at, Op::Bin(BinKind::Sub, I32, at.into(), c(1)));
        let d = b.let_(I64, Op::Bin(BinKind::RemU, I64, rest.into(), c64(10)));
        let d = b.let_(
            I32,
            Op::Convert {
                from: I64,
                to: I32,
                signed: false,
                a: d.into(),
            },
        );
        let ch = bin(b, BinKind::Add, d, c(48));
        let to = bin(b, BinKind::Add, p, at);
        store(b, Mem::I8U, to, 12, ch);
        b.set(rest, Op::Bin(BinKind::DivU, I64, rest.into(), c64(10)));
        let more = b.let_(I32, Op::Bin(BinKind::Ne, I64, rest.into(), c64(0)));
        b.if_(more, |b| b.emit(Stmt::Br(top)));
        b.emit(Stmt::Return(vec![p.into()]));
    });
    b.emit(Stmt::Return(vec![p.into()]));
    b.finish()
}

/// `char_str(cp) -> s`: the one-character string of code point `cp`.
fn char_str() -> crate::lir::Func {
    let mut b = FuncBuilder::new("char_str", &[I32], &[I32], false);
    let cp = b.param(0);
    let (ge2, ge3, ge4) = (
        bin(&mut b, BinKind::GeU, cp, c(0x80)),
        bin(&mut b, BinKind::GeU, cp, c(0x800)),
        bin(&mut b, BinKind::GeU, cp, c(0x10000)),
    );
    let len = bin(&mut b, BinKind::Add, ge2, ge3);
    let len = bin(&mut b, BinKind::Add, len, ge4);
    let len = bin(&mut b, BinKind::Add, len, c(1));
    let size = bin(&mut b, BinKind::Add, len, c(12));
    let p = b.local(I32);
    b.emit(Stmt::Alloc {
        dst: p,
        size: size.into(),
    });
    store(&mut b, Mem::I32, p, 4, len);
    store(&mut b, Mem::I32, p, 8, c(1));
    // `lead | (cp >> shift) & mask` and `0x80 | (cp >> shift) & 0x3F`.
    let part = |b: &mut FuncBuilder, shift: i32, mask: i32, tag: i32| {
        let x = bin(b, BinKind::ShrU, cp, c(shift));
        let x = bin(b, BinKind::And, x, c(mask));
        bin(b, BinKind::Or, x, c(tag))
    };
    b.if_else(
        ge2,
        |b| {
            b.if_else(
                ge3,
                |b| {
                    b.if_else(
                        ge4,
                        |b| {
                            let (b0, b1) = (part(b, 18, 0x07, 0xF0), part(b, 12, 0x3F, 0x80));
                            let (b2, b3) = (part(b, 6, 0x3F, 0x80), part(b, 0, 0x3F, 0x80));
                            for (k, v) in [b0, b1, b2, b3].into_iter().enumerate() {
                                store(b, Mem::I8U, p, 12 + k as u32, v);
                            }
                        },
                        |b| {
                            let (b0, b1, b2) =
                                (part(b, 12, 0x0F, 0xE0), part(b, 6, 0x3F, 0x80), part(b, 0, 0x3F, 0x80));
                            for (k, v) in [b0, b1, b2].into_iter().enumerate() {
                                store(b, Mem::I8U, p, 12 + k as u32, v);
                            }
                        },
                    );
                },
                |b| {
                    let (b0, b1) = (part(b, 6, 0x1F, 0xC0), part(b, 0, 0x3F, 0x80));
                    store(b, Mem::I8U, p, 12, b0);
                    store(b, Mem::I8U, p, 13, b1);
                },
            );
        },
        |b| store(b, Mem::I8U, p, 12, cp),
    );
    b.emit(Stmt::Return(vec![p.into()]));
    b.finish()
}
