//! More string functions the lowering writes in LIR once per program (the others are in
//! `str_fn.rs`): UTF-8 decode and encode, the whitespace set, the substring copy, the search
//! `contains`, `indexOf` and `endsWith` share, and the loops under `chars`, `String(chars:)`,
//! `String(units:)`, `trim`, `split`, `words`, `repeat` and `toInt`. A string block is `[count,
//! byte length, code point count, bytes...]`; a list of strings or characters holds 32-bit items
//! from byte 12. None has a status: what traps is charged by the caller (`str_port.rs`).

use crate::lir::{BinKind, Callee, Const, Func, FuncBuilder, FuncId, LocalId, Mem, Op, Operand, ScalarTy, Stmt};

const I32: ScalarTy = ScalarTy::I32;

fn c(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

fn bin(b: &mut FuncBuilder, k: BinKind, x: impl Into<Operand>, y: impl Into<Operand>) -> LocalId {
    b.let_(I32, Op::Bin(k, I32, x.into(), y.into()))
}

fn ld(b: &mut FuncBuilder, mem: Mem, addr: impl Into<Operand>, offset: u32) -> LocalId {
    b.let_(
        I32,
        Op::Load {
            mem,
            addr: addr.into(),
            offset,
        },
    )
}

fn st(b: &mut FuncBuilder, mem: Mem, addr: impl Into<Operand>, offset: u32, value: impl Into<Operand>) {
    b.emit(Stmt::Store {
        mem,
        addr: addr.into(),
        offset,
        value: value.into(),
    });
}

fn inc(b: &mut FuncBuilder, x: LocalId, by: impl Into<Operand>) {
    b.set(x, Op::Bin(BinKind::Add, I32, x.into(), by.into()));
}

fn call(b: &mut FuncBuilder, f: FuncId, args: Vec<Operand>) -> LocalId {
    let d = b.local(I32);
    b.emit(Stmt::Call {
        dsts: vec![d],
        callee: Callee::Func(f),
        args,
    });
    d
}

fn call2(b: &mut FuncBuilder, f: FuncId, args: Vec<Operand>) -> (LocalId, LocalId) {
    let (d, e) = (b.local(I32), b.local(I32));
    b.emit(Stmt::Call {
        dsts: vec![d, e],
        callee: Callee::Func(f),
        args,
    });
    (d, e)
}

/// `str_is_space(cp) -> i32`: JavaScript's `trim` set (`[decide.whitespace]`).
pub(super) fn is_space() -> Func {
    let mut b = FuncBuilder::new("str_is_space", &[I32], &[I32], false);
    let cp = b.param(0);
    let range = |b: &mut FuncBuilder, lo: i32, hi: i32| {
        let d = bin(b, BinKind::Sub, cp, c(lo));
        bin(b, BinKind::LeU, d, c(hi - lo))
    };
    let mut any = range(&mut b, 0x09, 0x0d);
    let r = range(&mut b, 0x2000, 0x200a);
    any = bin(&mut b, BinKind::Or, any, r);
    for one in [0x20, 0xa0, 0x1680, 0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff] {
        let e = bin(&mut b, BinKind::Eq, cp, c(one));
        any = bin(&mut b, BinKind::Or, any, e);
    }
    b.emit(Stmt::Return(vec![any.into()]));
    b.finish()
}

/// `str_cp(s, i) -> (code point, byte length)` of the code point starting at byte `i` (valid text).
pub(super) fn cp_at() -> Func {
    let mut b = FuncBuilder::new("str_cp", &[I32, I32], &[I32, I32], false);
    let (s, i) = (b.param(0), b.param(1));
    let a = bin(&mut b, BinKind::Add, s, i);
    let b0 = ld(&mut b, Mem::I8U, a, 12);
    let cont = |b: &mut FuncBuilder, at: u32, shift: i32| {
        let x = ld(b, Mem::I8U, a, 12 + at);
        let m = bin(b, BinKind::And, x, c(0x3F));
        bin(b, BinKind::Shl, m, c(shift))
    };
    let ascii = bin(&mut b, BinKind::LtU, b0, c(0x80));
    b.if_(ascii, |b| b.emit(Stmt::Return(vec![b0.into(), c(1)])));
    let two = bin(&mut b, BinKind::LtU, b0, c(0xE0));
    b.if_(two, |b| {
        let hi = bin(b, BinKind::And, b0, c(0x1F));
        let hi = bin(b, BinKind::Shl, hi, c(6));
        let lo = cont(b, 1, 0);
        let v = bin(b, BinKind::Or, hi, lo);
        b.emit(Stmt::Return(vec![v.into(), c(2)]));
    });
    let three = bin(&mut b, BinKind::LtU, b0, c(0xF0));
    b.if_(three, |b| {
        let hi = bin(b, BinKind::And, b0, c(0x0F));
        let hi = bin(b, BinKind::Shl, hi, c(12));
        let (m, lo) = (cont(b, 1, 6), cont(b, 2, 0));
        let v = bin(b, BinKind::Or, hi, m);
        let v = bin(b, BinKind::Or, v, lo);
        b.emit(Stmt::Return(vec![v.into(), c(3)]));
    });
    let hi = bin(&mut b, BinKind::And, b0, c(0x07));
    let hi = bin(&mut b, BinKind::Shl, hi, c(18));
    let (m1, m2, lo) = (cont(&mut b, 1, 12), cont(&mut b, 2, 6), cont(&mut b, 3, 0));
    let v = bin(&mut b, BinKind::Or, hi, m1);
    let v = bin(&mut b, BinKind::Or, v, m2);
    let v = bin(&mut b, BinKind::Or, v, lo);
    b.emit(Stmt::Return(vec![v.into(), c(4)]));
    b.finish()
}

/// `str_put(p, w, cp) -> w'`: writes `cp` as UTF-8 at byte `w` of the string block `p`.
pub(super) fn put() -> Func {
    let mut b = FuncBuilder::new("str_put", &[I32, I32, I32], &[I32], false);
    let (p, w, cp) = (b.param(0), b.param(1), b.param(2));
    let a = bin(&mut b, BinKind::Add, p, w);
    let byte = |b: &mut FuncBuilder, at: u32, lead: i32, shift: i32, mask: i32| {
        let x = bin(b, BinKind::ShrU, cp, c(shift));
        let x = bin(b, BinKind::And, x, c(mask));
        let x = bin(b, BinKind::Or, x, c(lead));
        st(b, Mem::I8U, a, 12 + at, x);
    };
    let ascii = bin(&mut b, BinKind::LtU, cp, c(0x80));
    b.if_(ascii, |b| {
        st(b, Mem::I8U, a, 12, cp);
        let n = bin(b, BinKind::Add, w, c(1));
        b.emit(Stmt::Return(vec![n.into()]));
    });
    let two = bin(&mut b, BinKind::LtU, cp, c(0x800));
    b.if_(two, |b| {
        byte(b, 0, 0xC0, 6, 0x1F);
        byte(b, 1, 0x80, 0, 0x3F);
        let n = bin(b, BinKind::Add, w, c(2));
        b.emit(Stmt::Return(vec![n.into()]));
    });
    let three = bin(&mut b, BinKind::LtU, cp, c(0x10000));
    b.if_(three, |b| {
        byte(b, 0, 0xE0, 12, 0x0F);
        byte(b, 1, 0x80, 6, 0x3F);
        byte(b, 2, 0x80, 0, 0x3F);
        let n = bin(b, BinKind::Add, w, c(3));
        b.emit(Stmt::Return(vec![n.into()]));
    });
    byte(&mut b, 0, 0xF0, 18, 0x07);
    byte(&mut b, 1, 0x80, 12, 0x3F);
    byte(&mut b, 2, 0x80, 6, 0x3F);
    byte(&mut b, 3, 0x80, 0, 0x3F);
    let n = bin(&mut b, BinKind::Add, w, c(4));
    b.emit(Stmt::Return(vec![n.into()]));
    b.finish()
}

/// `str_sub(s, lo, hi) -> s'`: a new string of the bytes `lo..hi` of `s` (on code point
/// boundaries), its code point count the lead bytes among them.
pub(super) fn sub() -> Func {
    let mut b = FuncBuilder::new("str_sub", &[I32; 3], &[I32], false);
    let (s, lo, hi) = (b.param(0), b.param(1), b.param(2));
    let len = bin(&mut b, BinKind::Sub, hi, lo);
    let size = bin(&mut b, BinKind::Add, len, c(12));
    let p = b.local(I32);
    b.emit(Stmt::Alloc {
        dst: p,
        size: size.into(),
    });
    let from = bin(&mut b, BinKind::Add, s, lo);
    let from = bin(&mut b, BinKind::Add, from, c(12));
    let to = bin(&mut b, BinKind::Add, p, c(12));
    b.emit(Stmt::Copy {
        dst: to.into(),
        src: from.into(),
        len: len.into(),
    });
    let (i, n) = (b.local(I32), b.local(I32));
    b.loop_(|b, top| {
        let done = bin(b, BinKind::GeU, i, len);
        b.if_(done, |b| {
            st(b, Mem::I32, p, 4, len);
            st(b, Mem::I32, p, 8, n);
            b.emit(Stmt::Return(vec![p.into()]));
        });
        let a = bin(b, BinKind::Add, from, i);
        let x = ld(b, Mem::I8U, a, 0);
        let tag = bin(b, BinKind::And, x, c(0xC0));
        let lead = bin(b, BinKind::Ne, tag, c(0x80));
        inc(b, n, lead);
        inc(b, i, c(1));
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![p.into()]));
    b.finish()
}

/// `str_byte_at(s, k) -> i32`: the byte offset of code point `k` of `s` (its length at or past
/// the end).
pub(super) fn byte_at() -> Func {
    let mut b = FuncBuilder::new("str_byte_at", &[I32, I32], &[I32], false);
    let (s, k) = (b.param(0), b.param(1));
    let ls = ld(&mut b, Mem::I32, s, 4);
    let n = ld(&mut b, Mem::I32, s, 8);
    let ascii = bin(&mut b, BinKind::Eq, ls, n);
    b.if_(ascii, |b| {
        let at = bin(b, BinKind::LtU, k, ls);
        let r = b.let_(
            I32,
            Op::Select {
                cond: at.into(),
                a: k.into(),
                b: ls.into(),
            },
        );
        b.emit(Stmt::Return(vec![r.into()]));
    });
    let (i, seen) = (b.local(I32), b.local(I32));
    b.loop_(|b, top| {
        let end = bin(b, BinKind::GeU, i, ls);
        b.if_(end, |b| b.emit(Stmt::Return(vec![ls.into()])));
        let a = bin(b, BinKind::Add, s, i);
        let x = ld(b, Mem::I8U, a, 12);
        let tag = bin(b, BinKind::And, x, c(0xC0));
        let lead = bin(b, BinKind::Ne, tag, c(0x80));
        let at = bin_eq(b, seen, k);
        let hit = bin(b, BinKind::And, lead, at);
        b.if_(hit, |b| b.emit(Stmt::Return(vec![i.into()])));
        inc(b, seen, lead);
        inc(b, i, c(1));
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![ls.into()]));
    b.finish()
}

fn bin_eq(b: &mut FuncBuilder, x: LocalId, y: LocalId) -> LocalId {
    bin(b, BinKind::Eq, x, y)
}

/// `str_cp_index(s, byte) -> i32`: the code points before byte `byte` of `s`.
pub(super) fn cp_index() -> Func {
    let mut b = FuncBuilder::new("str_cp_index", &[I32, I32], &[I32], false);
    let (s, at) = (b.param(0), b.param(1));
    let (i, n) = (b.local(I32), b.local(I32));
    b.loop_(|b, top| {
        let end = bin(b, BinKind::GeU, i, at);
        b.if_(end, |b| b.emit(Stmt::Return(vec![n.into()])));
        let a = bin(b, BinKind::Add, s, i);
        let x = ld(b, Mem::I8U, a, 12);
        let tag = bin(b, BinKind::And, x, c(0xC0));
        let lead = bin(b, BinKind::Ne, tag, c(0x80));
        inc(b, n, lead);
        inc(b, i, c(1));
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![n.into()]));
    b.finish()
}

/// `str_find(s, p) -> i32`: the byte offset of the first match of `p` in `s`, or -1 (0 for an
/// empty `p`). `m` is `str_match_at`.
pub(super) fn find(m: FuncId) -> Func {
    let mut b = FuncBuilder::new("str_find", &[I32, I32], &[I32], false);
    let (s, p) = (b.param(0), b.param(1));
    let (ls, lp) = (ld(&mut b, Mem::I32, s, 4), ld(&mut b, Mem::I32, p, 4));
    let empty = bin(&mut b, BinKind::Eq, lp, c(0));
    b.if_(empty, |b| b.emit(Stmt::Return(vec![c(0)])));
    let i = b.local(I32);
    b.loop_(|b, top| {
        let end = bin(b, BinKind::Add, i, lp);
        let past = bin(b, BinKind::GtU, end, ls);
        b.if_(past, |b| b.emit(Stmt::Return(vec![c(-1)])));
        let hit = call(b, m, vec![s.into(), i.into(), p.into()]);
        b.if_(hit, |b| b.emit(Stmt::Return(vec![i.into()])));
        inc(b, i, c(1));
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![c(-1)]));
    b.finish()
}

/// `str_ends(s, p) -> i32`: whether `s` ends with `p`.
pub(super) fn ends(m: FuncId) -> Func {
    let mut b = FuncBuilder::new("str_ends", &[I32, I32], &[I32], false);
    let (s, p) = (b.param(0), b.param(1));
    let (ls, lp) = (ld(&mut b, Mem::I32, s, 4), ld(&mut b, Mem::I32, p, 4));
    let longer = bin(&mut b, BinKind::GtU, lp, ls);
    b.if_(longer, |b| b.emit(Stmt::Return(vec![c(0)])));
    let at = bin(&mut b, BinKind::Sub, ls, lp);
    let r = call(&mut b, m, vec![s.into(), at.into(), p.into()]);
    b.emit(Stmt::Return(vec![r.into()]));
    b.finish()
}

/// `str_chars_fill(s, out)`: `s`'s code points as 32-bit items from `out`.
pub(super) fn chars_fill(cp: FuncId) -> Func {
    let mut b = FuncBuilder::new("str_chars_fill", &[I32, I32], &[], false);
    let (s, out) = (b.param(0), b.param(1));
    let ls = ld(&mut b, Mem::I32, s, 4);
    let (i, w) = (b.local(I32), b.local(I32));
    b.loop_(|b, top| {
        let done = bin(b, BinKind::GeU, i, ls);
        b.if_(done, |b| b.emit(Stmt::Return(vec![])));
        let (v, len) = call2(b, cp, vec![s.into(), i.into()]);
        let at = bin(b, BinKind::Shl, w, c(2));
        let at = bin(b, BinKind::Add, out, at);
        st(b, Mem::I32, at, 0, v);
        inc(b, i, len);
        inc(b, w, c(1));
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![]));
    b.finish()
}

/// The UTF-8 length of code point `cp`.
fn utf8_len(b: &mut FuncBuilder, cp: LocalId) -> LocalId {
    let two = bin(b, BinKind::GeU, cp, c(0x80));
    let three = bin(b, BinKind::GeU, cp, c(0x800));
    let four = bin(b, BinKind::GeU, cp, c(0x10000));
    let n = bin(b, BinKind::Add, two, three);
    let n = bin(b, BinKind::Add, n, four);
    bin(b, BinKind::Add, n, c(1))
}

/// `str_from_chars(list) -> s`: the string of a list of characters (32-bit items).
pub(super) fn from_chars(put: FuncId) -> Func {
    let mut b = FuncBuilder::new("str_from_chars", &[I32; 3], &[I32], false);
    let (list, from, to) = (b.param(0), b.param(1), b.param(2));
    let n = bin(&mut b, BinKind::Sub, to, from);
    let (i, bytes) = (b.local(I32), b.local(I32));
    // The first item of the run: its characters start at byte `12` of `list`.
    let skip = bin(&mut b, BinKind::Shl, from, c(2));
    let list = bin(&mut b, BinKind::Add, list, skip);
    b.loop_(|b, top| {
        let done = bin(b, BinKind::GeU, i, n);
        b.if_(done, |b| {
            let size = bin(b, BinKind::Add, bytes, c(12));
            let p = b.local(I32);
            b.emit(Stmt::Alloc {
                dst: p,
                size: size.into(),
            });
            st(b, Mem::I32, p, 4, bytes);
            st(b, Mem::I32, p, 8, n);
            let (j, w) = (b.local(I32), b.local(I32));
            b.loop_(|b, top2| {
                let done = bin(b, BinKind::GeU, j, n);
                b.if_(done, |b| b.emit(Stmt::Return(vec![p.into()])));
                let at = bin(b, BinKind::Shl, j, c(2));
                let at = bin(b, BinKind::Add, list, at);
                let cp = ld(b, Mem::I32, at, 12);
                let w2 = call(b, put, vec![p.into(), w.into(), cp.into()]);
                b.set(w, Op::Move(w2.into()));
                inc(b, j, c(1));
                b.emit(Stmt::Br(top2));
            });
        });
        let at = bin(b, BinKind::Shl, i, c(2));
        let at = bin(b, BinKind::Add, list, at);
        let cp = ld(b, Mem::I32, at, 12);
        let l = utf8_len(b, cp);
        inc(b, bytes, l);
        inc(b, i, c(1));
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![c(0)]));
    b.finish()
}

/// `str_from_units(list) -> s or 0`: the string of a list of UTF-16 units (16-bit items), or 0
/// for a lone surrogate.
pub(super) fn from_units(put: FuncId) -> Func {
    let mut b = FuncBuilder::new("str_from_units", &[I32], &[I32], false);
    let list = b.param(0);
    let n = ld(&mut b, Mem::I32, list, 4);
    let (i, bytes, cps) = (b.local(I32), b.local(I32), b.local(I32));
    // The code point starting at unit `at` and the units it takes (0 in the second for a lone
    // surrogate), as `(cp, take)`.
    let unit = |b: &mut FuncBuilder, at: LocalId| {
        let a = bin(b, BinKind::Shl, at, c(1));
        let a = bin(b, BinKind::Add, list, a);
        ld(b, Mem::I16U, a, 12)
    };
    let decode = |b: &mut FuncBuilder, at: LocalId, fail: &dyn Fn(&mut FuncBuilder)| -> (LocalId, LocalId) {
        let u = unit(b, at);
        let (cp, take) = (b.local(I32), b.local(I32));
        b.set(cp, Op::Move(u.into()));
        b.set(take, Op::Move(c(1)));
        let d = bin(b, BinKind::Sub, u, c(0xD800));
        let sur = bin(b, BinKind::LtU, d, c(0x800));
        b.if_(sur, |b| {
            let high = bin(b, BinKind::LtU, u, c(0xDC00));
            let next = bin(b, BinKind::Add, at, c(1));
            let has = bin(b, BinKind::LtU, next, n);
            let ok = bin(b, BinKind::And, high, has);
            let bad = bin(b, BinKind::Eq, ok, c(0));
            b.if_(bad, |b| fail(b));
            let v = unit(b, next);
            let d = bin(b, BinKind::Sub, v, c(0xDC00));
            let low = bin(b, BinKind::LtU, d, c(0x400));
            let bad = bin(b, BinKind::Eq, low, c(0));
            b.if_(bad, |b| fail(b));
            let hi = bin(b, BinKind::Sub, u, c(0xD800));
            let hi = bin(b, BinKind::Shl, hi, c(10));
            let x = bin(b, BinKind::Add, hi, d);
            let x = bin(b, BinKind::Add, x, c(0x10000));
            b.set(cp, Op::Move(x.into()));
            b.set(take, Op::Move(c(2)));
        });
        (cp, take)
    };
    let fail = |b: &mut FuncBuilder| b.emit(Stmt::Return(vec![c(0)]));
    b.loop_(|b, top| {
        let done = bin(b, BinKind::GeU, i, n);
        b.if_(done, |b| {
            let size = bin(b, BinKind::Add, bytes, c(12));
            let p = b.local(I32);
            b.emit(Stmt::Alloc {
                dst: p,
                size: size.into(),
            });
            st(b, Mem::I32, p, 4, bytes);
            st(b, Mem::I32, p, 8, cps);
            let (j, w) = (b.local(I32), b.local(I32));
            b.loop_(|b, top2| {
                let done = bin(b, BinKind::GeU, j, n);
                b.if_(done, |b| b.emit(Stmt::Return(vec![p.into()])));
                let (cp, take) = decode(b, j, &fail);
                let w2 = call(b, put, vec![p.into(), w.into(), cp.into()]);
                b.set(w, Op::Move(w2.into()));
                inc(b, j, take);
                b.emit(Stmt::Br(top2));
            });
        });
        let (cp, take) = decode(b, i, &fail);
        let l = utf8_len(b, cp);
        inc(b, bytes, l);
        inc(b, cps, c(1));
        inc(b, i, take);
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![c(0)]));
    b.finish()
}

/// `str_trim(s, mode) -> (lo, hi)`: the byte range left after dropping the whitespace at the
/// start (`mode` bit 1) and at the end (bit 2). `space` is `str_is_space`, `cp` is `str_cp`.
pub(super) fn trim_range(space: FuncId, cp: FuncId) -> Func {
    let mut b = FuncBuilder::new("str_trim", &[I32, I32], &[I32, I32], false);
    let (s, mode) = (b.param(0), b.param(1));
    let ls = ld(&mut b, Mem::I32, s, 4);
    let (lo, hi) = (b.local(I32), b.local(I32));
    b.set(hi, Op::Move(ls.into()));
    let front = bin(&mut b, BinKind::And, mode, c(1));
    b.if_(front, |b| {
        b.block(|b, brk| {
            b.loop_(|b, top| {
                let end = bin(b, BinKind::GeU, lo, ls);
                b.emit(Stmt::BrIf {
                    cond: end.into(),
                    label: brk,
                });
                let (v, len) = call2(b, cp, vec![s.into(), lo.into()]);
                let sp = call(b, space, vec![v.into()]);
                let stop = bin(b, BinKind::Eq, sp, c(0));
                b.emit(Stmt::BrIf {
                    cond: stop.into(),
                    label: brk,
                });
                inc(b, lo, len);
                b.emit(Stmt::Br(top));
            });
        });
    });
    let back = bin(&mut b, BinKind::And, mode, c(2));
    b.if_(back, |b| {
        b.block(|b, brk| {
            b.loop_(|b, top| {
                let end = bin(b, BinKind::LeU, hi, lo);
                b.emit(Stmt::BrIf {
                    cond: end.into(),
                    label: brk,
                });
                let k = b.let_(I32, Op::Bin(BinKind::Sub, I32, hi.into(), c(1)));
                b.block(|b, found| {
                    b.loop_(|b, again| {
                        let at = bin(b, BinKind::LeU, k, lo);
                        b.emit(Stmt::BrIf {
                            cond: at.into(),
                            label: found,
                        });
                        let a = bin(b, BinKind::Add, s, k);
                        let x = ld(b, Mem::I8U, a, 12);
                        let tag = bin(b, BinKind::And, x, c(0xC0));
                        let lead = bin(b, BinKind::Ne, tag, c(0x80));
                        b.emit(Stmt::BrIf {
                            cond: lead.into(),
                            label: found,
                        });
                        b.set(k, Op::Bin(BinKind::Sub, I32, k.into(), c(1)));
                        b.emit(Stmt::Br(again));
                    });
                });
                let (v, _) = call2(b, cp, vec![s.into(), k.into()]);
                let sp = call(b, space, vec![v.into()]);
                let stop = bin(b, BinKind::Eq, sp, c(0));
                b.emit(Stmt::BrIf {
                    cond: stop.into(),
                    label: brk,
                });
                b.set(hi, Op::Move(k.into()));
                b.emit(Stmt::Br(top));
            });
        });
    });
    b.emit(Stmt::Return(vec![lo.into(), hi.into()]));
    b.finish()
}

/// `str_split_fill(s, sep, out)`: the pieces of `s` between non-overlapping matches of `sep` (each
/// code point when `sep` is empty), as strings, in the 32-bit items from `out`.
pub(super) fn split_fill(m: FuncId, cp: FuncId, sub: FuncId) -> Func {
    let mut b = FuncBuilder::new("str_split_fill", &[I32; 3], &[], false);
    let (s, sep, out) = (b.param(0), b.param(1), b.param(2));
    let (ls, lo) = (ld(&mut b, Mem::I32, s, 4), ld(&mut b, Mem::I32, sep, 4));
    let (i, w, start) = (b.local(I32), b.local(I32), b.local(I32));
    let put = |b: &mut FuncBuilder, from: LocalId, to: Operand| {
        let piece = call(b, sub, vec![s.into(), from.into(), to]);
        let at = bin(b, BinKind::Shl, w, c(2));
        let at = bin(b, BinKind::Add, out, at);
        st(b, Mem::I32, at, 0, piece);
        inc(b, w, c(1));
    };
    let empty = bin(&mut b, BinKind::Eq, lo, c(0));
    b.if_(empty, |b| {
        b.loop_(|b, top| {
            let done = bin(b, BinKind::GeU, i, ls);
            b.if_(done, |b| b.emit(Stmt::Return(vec![])));
            let (_, len) = call2(b, cp, vec![s.into(), i.into()]);
            let to = bin(b, BinKind::Add, i, len);
            put(b, i, to.into());
            inc(b, i, len);
            b.emit(Stmt::Br(top));
        });
    });
    b.loop_(|b, top| {
        let done = bin(b, BinKind::GeU, i, ls);
        b.if_(done, |b| {
            put(b, start, ls.into());
            b.emit(Stmt::Return(vec![]));
        });
        let hit = call(b, m, vec![s.into(), i.into(), sep.into()]);
        b.if_else(
            hit,
            |b| {
                put(b, start, i.into());
                inc(b, i, lo);
                b.set(start, Op::Move(i.into()));
            },
            |b| inc(b, i, c(1)),
        );
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![]));
    b.finish()
}

/// `str_words(s, out) -> (words, code points in them)`: the runs of non-whitespace of `s`; each
/// is made as a string into the 32-bit items from `out` when `out` is not 0.
pub(super) fn words(space: FuncId, cp: FuncId, sub: FuncId) -> Func {
    let mut b = FuncBuilder::new("str_words", &[I32, I32], &[I32, I32], false);
    let (s, out) = (b.param(0), b.param(1));
    let ls = ld(&mut b, Mem::I32, s, 4);
    let (i, n, cps, start, inside) = (b.local(I32), b.local(I32), b.local(I32), b.local(I32), b.local(I32));
    let emit = |b: &mut FuncBuilder, to: Operand| {
        b.if_(out, |b| {
            let piece = call(b, sub, vec![s.into(), start.into(), to]);
            let at = bin(b, BinKind::Shl, n, c(2));
            let at = bin(b, BinKind::Add, out, at);
            st(b, Mem::I32, at, 0, piece);
        });
        inc(b, n, c(1));
    };
    b.loop_(|b, top| {
        let done = bin(b, BinKind::GeU, i, ls);
        b.if_(done, |b| {
            b.if_(inside, |b| emit(b, ls.into()));
            b.emit(Stmt::Return(vec![n.into(), cps.into()]));
        });
        let (v, len) = call2(b, cp, vec![s.into(), i.into()]);
        let sp = call(b, space, vec![v.into()]);
        b.if_else(
            sp,
            |b| {
                b.if_(inside, |b| {
                    emit(b, i.into());
                    b.set(inside, Op::Move(c(0)));
                });
            },
            |b| {
                let fresh = bin(b, BinKind::Eq, inside, c(0));
                b.if_(fresh, |b| {
                    b.set(inside, Op::Move(c(1)));
                    b.set(start, Op::Move(i.into()));
                });
                inc(b, cps, c(1));
            },
        );
        inc(b, i, len);
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![n.into(), cps.into()]));
    b.finish()
}

/// `str_repeat(s, k) -> s'`: `s` written `k` times. The caller (`str_port.rs`'s `str_repeat`)
/// traps `memory` when the bytes would not fit the 32-bit multiply below plus the 12-byte header,
/// so it cannot wrap (leaf `yrNq1i`).
pub(super) fn repeat() -> Func {
    let mut b = FuncBuilder::new("str_repeat", &[I32, I32], &[I32], false);
    let (s, k) = (b.param(0), b.param(1));
    let (ls, n) = (ld(&mut b, Mem::I32, s, 4), ld(&mut b, Mem::I32, s, 8));
    let bytes = bin(&mut b, BinKind::Mul, ls, k);
    let cps = bin(&mut b, BinKind::Mul, n, k);
    let size = bin(&mut b, BinKind::Add, bytes, c(12));
    let p = b.local(I32);
    b.emit(Stmt::Alloc {
        dst: p,
        size: size.into(),
    });
    st(&mut b, Mem::I32, p, 4, bytes);
    st(&mut b, Mem::I32, p, 8, cps);
    let (j, w) = (b.local(I32), b.local(I32));
    b.loop_(|b, top| {
        let done = bin(b, BinKind::GeU, j, k);
        b.if_(done, |b| b.emit(Stmt::Return(vec![p.into()])));
        let to = bin(b, BinKind::Add, p, w);
        let to = bin(b, BinKind::Add, to, c(12));
        let from = bin(b, BinKind::Add, s, c(12));
        b.emit(Stmt::Copy {
            dst: to.into(),
            src: from.into(),
            len: ls.into(),
        });
        inc(b, w, ls);
        inc(b, j, c(1));
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![p.into()]));
    b.finish()
}

/// `str_to_int(s) -> (found, value)`: an optional `-` and decimal digits that fit an `i32`.
pub(super) fn to_int() -> Func {
    let mut b = FuncBuilder::new("str_to_int", &[I32], &[I32, I32], false);
    let s = b.param(0);
    let ls = ld(&mut b, Mem::I32, s, 4);
    let (i, neg, acc) = (b.local(I32), b.local(I32), b.local(I32));
    let none = |b: &mut FuncBuilder| b.emit(Stmt::Return(vec![c(0), c(0)]));
    let some = bin(&mut b, BinKind::GtU, ls, c(0));
    b.if_(some, |b| {
        let x = ld(b, Mem::I8U, s, 12);
        let minus = bin(b, BinKind::Eq, x, c(45));
        b.set(neg, Op::Move(minus.into()));
        b.set(i, Op::Move(minus.into()));
    });
    let empty = bin(&mut b, BinKind::GeU, i, ls);
    b.if_(empty, |b| none(b));
    b.loop_(|b, top| {
        let done = bin(b, BinKind::GeU, i, ls);
        b.if_(done, |b| {
            let limit = bin(b, BinKind::Add, neg, c(0x7fff_ffff));
            let big = bin(b, BinKind::GtU, acc, limit);
            b.if_(big, |b| none(b));
            let signed = bin(b, BinKind::Sub, c(0), acc);
            let v = b.let_(
                I32,
                Op::Select {
                    cond: neg.into(),
                    a: signed.into(),
                    b: acc.into(),
                },
            );
            b.emit(Stmt::Return(vec![c(1), v.into()]));
        });
        let a = bin(b, BinKind::Add, s, i);
        let x = ld(b, Mem::I8U, a, 12);
        let d = bin(b, BinKind::Sub, x, c(48));
        let bad = bin(b, BinKind::GtU, d, c(9));
        b.if_(bad, |b| none(b));
        let wide = bin(b, BinKind::GtU, acc, c(214_748_364));
        b.if_(wide, |b| none(b));
        let t = bin(b, BinKind::Mul, acc, c(10));
        let t = bin(b, BinKind::Add, t, d);
        b.set(acc, Op::Move(t.into()));
        inc(b, i, c(1));
        b.emit(Stmt::Br(top));
    });
    none(&mut b);
    b.finish()
}

/// `str_from_utf8(bytes) -> s or 0`: the string of a `Bytes` block, or 0 when the bytes are not
/// valid UTF-8 (as Rust's `String::from_utf8` decides: no overlong form, surrogate or code point
/// past U+10FFFF).
pub(super) fn from_utf8() -> Func {
    let mut b = FuncBuilder::new("str_from_utf8", &[I32], &[I32], false);
    let p = b.param(0);
    let n = ld(&mut b, Mem::I32, p, 4);
    let (i, cps) = (b.local(I32), b.local(I32));
    // `byte(k)` at `i + k`, and whether it is a continuation byte within `lo..=hi`.
    let at = |b: &mut FuncBuilder, i: LocalId, k: u32| {
        let a = bin(b, BinKind::Add, p, i);
        ld(b, Mem::I8U, a, 12 + k)
    };
    let within = |b: &mut FuncBuilder, x: LocalId, lo: i32, hi: i32| {
        let d = bin(b, BinKind::Sub, x, c(lo));
        bin(b, BinKind::LeU, d, c(hi - lo))
    };
    let bad = |b: &mut FuncBuilder| b.emit(Stmt::Return(vec![c(0)]));
    b.loop_(|b, top| {
        let done = bin(b, BinKind::GeU, i, n);
        b.if_(done, |b| {
            let size = bin(b, BinKind::Add, n, c(12));
            let s = b.local(I32);
            b.emit(Stmt::Alloc {
                dst: s,
                size: size.into(),
            });
            st(b, Mem::I32, s, 4, n);
            st(b, Mem::I32, s, 8, cps);
            let to = bin(b, BinKind::Add, s, c(12));
            let from = bin(b, BinKind::Add, p, c(12));
            b.emit(Stmt::Copy {
                dst: to.into(),
                src: from.into(),
                len: n.into(),
            });
            b.emit(Stmt::Return(vec![s.into()]));
        });
        let b0 = at(b, i, 0);
        // The length of the sequence and the range its second byte must be in.
        let (len, lo, hi) = (b.local(I32), b.local(I32), b.local(I32));
        b.set(lo, Op::Move(c(0x80)));
        b.set(hi, Op::Move(c(0xBF)));
        b.set(len, Op::Move(c(0)));
        let ascii = bin(b, BinKind::LtU, b0, c(0x80));
        b.if_(ascii, |b| b.set(len, Op::Move(c(1))));
        let two = within(b, b0, 0xC2, 0xDF);
        b.if_(two, |b| b.set(len, Op::Move(c(2))));
        let three = within(b, b0, 0xE0, 0xEF);
        b.if_(three, |b| {
            b.set(len, Op::Move(c(3)));
            let e0 = bin(b, BinKind::Eq, b0, c(0xE0));
            b.if_(e0, |b| b.set(lo, Op::Move(c(0xA0))));
            let ed = bin(b, BinKind::Eq, b0, c(0xED));
            b.if_(ed, |b| b.set(hi, Op::Move(c(0x9F))));
        });
        let four = within(b, b0, 0xF0, 0xF4);
        b.if_(four, |b| {
            b.set(len, Op::Move(c(4)));
            let f0 = bin(b, BinKind::Eq, b0, c(0xF0));
            b.if_(f0, |b| b.set(lo, Op::Move(c(0x90))));
            let f4 = bin(b, BinKind::Eq, b0, c(0xF4));
            b.if_(f4, |b| b.set(hi, Op::Move(c(0x8F))));
        });
        let none = bin(b, BinKind::Eq, len, c(0));
        b.if_(none, |b| bad(b));
        let end = bin(b, BinKind::Add, i, len);
        let past = bin(b, BinKind::GtU, end, n);
        b.if_(past, |b| bad(b));
        let multi = bin(b, BinKind::GtU, len, c(1));
        b.if_(multi, |b| {
            let b1 = at(b, i, 1);
            let d = bin(b, BinKind::Sub, b1, lo);
            let span = bin(b, BinKind::Sub, hi, lo);
            let ok = bin(b, BinKind::LeU, d, span);
            let not = bin(b, BinKind::Eq, ok, c(0));
            b.if_(not, |b| bad(b));
            for k in 2..4u32 {
                let has = bin(b, BinKind::GtU, len, c(k as i32));
                b.if_(has, |b| {
                    let x = at(b, i, k);
                    let ok = within(b, x, 0x80, 0xBF);
                    let not = bin(b, BinKind::Eq, ok, c(0));
                    b.if_(not, |b| bad(b));
                });
            }
        });
        inc(b, i, len);
        inc(b, cps, c(1));
        b.emit(Stmt::Br(top));
    });
    b.emit(Stmt::Return(vec![c(0)]));
    b.finish()
}
