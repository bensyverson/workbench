//! The key hash: a 32-bit hash of a value that is the same for any two values SameValueZero calls
//! equal (`equal.rs`), which a map's index needs. Written once and used by maps and sets.
//!
//! **The function** is murmur3's: each 32-bit word `k` of the value is mixed into the running hash
//! `h` as `h = rotl(h ^ rotl(k * c1, 15) * c2, 13) * 5 + n`, and `fmix32` finishes it. Integers,
//! booleans, characters and enum members are one word each; a float is its 64 bits as two words,
//! after `-0` becomes `0` and every `nan` becomes one `nan` (the two things SameValueZero ignores);
//! a string is FNV-1a over its bytes, as one word. A list mixes its length, then its items; an
//! optional its flag, then its value; a union its tag, then its case's fields. A typed name's
//! `int` and `float` mix as the `float` they equal (bench-rt compares them as numbers). It uses
//! only 32-bit integer operations that are the same in wasm, C and the interpreter, and no table
//! or seed, so it is the same in every backend and every run. *Passed over*: wyhash or xxhash
//! (faster on long inputs, but 64-bit multiplies and a longer function for the keys that matter
//! here: a record of a string and an integer, a short string); a hash seeded per run (a run's maps
//! would differ from a replay's in nothing observable, since entries keep insertion order, but a
//! seed buys nothing without untrusted keys and costs a run block field).
//!
//! **Order and depth.** The walk visits what lies behind a pointer later, from the same pending
//! stack as equality (`rt_walk_push`, entries `(p, 0, h)`), so a deep value costs no stack; two
//! equal values are visited in the same order, which is what makes the hash agree. A key that holds
//! a map or a set is refused: their equality ignores order, so their hash would need an
//! order-free sum, and nothing needs one yet.

use super::emit::Emit;
use super::equal::{Ptrs, WALK_PUSH, c32};
use super::{Lowerer, NotCompiled, R};
use crate::layout::{Shape, align_up};
use crate::lir::{BinKind, Callee, Const, FuncBuilder, FuncId, HeapId, LocalId, Mem, Op, Operand, ScalarTy, Stmt};
use crate::run_block as rb;
use bench_ir::{SrcSpan, Ty, TypeId};

const I32: ScalarTy = ScalarTy::I32;
const F64: ScalarTy = ScalarTy::F64;
const I64: ScalarTy = ScalarTy::I64;

/// murmur3's constants.
const C1: u32 = 0xcc9e_2d51;
const C2: u32 = 0x1b87_3593;
const N: u32 = 0xe654_6b64;
/// The hash of nothing: where every key's hash starts.
const SEED: i32 = 0x9747_b28cu32 as i32;
/// The one `nan` every `nan` is hashed as: the canonical quiet `nan`.
const NAN_BITS: i64 = 0x7ff8_0000_0000_0000;

fn k32(n: u32) -> Operand {
    c32(n as i32)
}

fn bin(em: &mut Emit, k: BinKind, a: Operand, b: Operand) -> Operand {
    em.tmp(I32, Op::Bin(k, I32, a, b))
}

/// `acc` mixed with one word.
fn mix(em: &mut Emit, acc: LocalId, word: Operand) {
    let k = bin(em, BinKind::Mul, word, k32(C1));
    let k = bin(em, BinKind::Rotl, k, c32(15));
    let k = bin(em, BinKind::Mul, k, k32(C2));
    let h = bin(em, BinKind::Xor, Operand::Local(acc), k);
    let h = bin(em, BinKind::Rotl, h, c32(13));
    let h = bin(em, BinKind::Mul, h, c32(5));
    em.set(acc, Op::Bin(BinKind::Add, I32, h, k32(N)));
}

/// murmur3's final avalanche.
fn fmix(em: &mut Emit, h: Operand) -> Operand {
    let h = {
        let s = bin(em, BinKind::ShrU, h, c32(16));
        bin(em, BinKind::Xor, h, s)
    };
    let h = bin(em, BinKind::Mul, h, k32(0x85eb_ca6b));
    let h = {
        let s = bin(em, BinKind::ShrU, h, c32(13));
        bin(em, BinKind::Xor, h, s)
    };
    let h = bin(em, BinKind::Mul, h, k32(0xc2b2_ae35));
    let s = bin(em, BinKind::ShrU, h, c32(16));
    bin(em, BinKind::Xor, h, s)
}

/// A 64-bit integer's two words, low then high.
fn mix_i64(em: &mut Emit, acc: LocalId, x: Operand) {
    let half = |em: &mut Emit, a: Operand| {
        em.tmp(
            I32,
            Op::Convert {
                from: I64,
                to: I32,
                signed: false,
                a,
            },
        )
    };
    let lo = half(em, x);
    let high = em.tmp(I64, Op::Bin(BinKind::ShrU, I64, x, Operand::Const(Const::I64(32))));
    let hi = half(em, high);
    mix(em, acc, lo);
    mix(em, acc, hi);
}

/// A float's two words: `-0` as `0`, every `nan` as one `nan`.
fn mix_f64(em: &mut Emit, acc: LocalId, x: Operand) {
    let nan = em.tmp(I32, Op::Bin(BinKind::Ne, F64, x, x));
    let zero = em.tmp(I32, Op::Bin(BinKind::Eq, F64, x, Operand::Const(Const::F64(0.0))));
    let bits = em.tmp(I64, Op::Reinterpret { from: F64, a: x });
    let bits = em.tmp(
        I64,
        Op::Select {
            cond: zero,
            a: Operand::Const(Const::I64(0)),
            b: bits,
        },
    );
    let bits = em.tmp(
        I64,
        Op::Select {
            cond: nan,
            a: Operand::Const(Const::I64(NAN_BITS)),
            b: bits,
        },
    );
    let wrap = |em: &mut Emit, a: Operand| {
        em.tmp(
            I32,
            Op::Convert {
                from: I64,
                to: I32,
                signed: false,
                a,
            },
        )
    };
    let lo = wrap(em, bits);
    let hi_bits = em.tmp(I64, Op::Bin(BinKind::ShrU, I64, bits, Operand::Const(Const::I64(32))));
    let hi = wrap(em, hi_bits);
    mix(em, acc, lo);
    mix(em, acc, hi);
}

impl Lowerer<'_> {
    /// The key hash of a value of type `ty` (flat slots): an `i32`.
    pub fn hash_values(&mut self, em: &mut Emit, ty: TypeId, vals: &[Operand], at: SrcSpan) -> R<Operand> {
        if super::param::holds_param(&self.ir.types, ty) {
            return Err(NotCompiled::new("key of a Param", at));
        }
        let lay = self.lay(ty, at)?;
        let acc = em.local(I32);
        em.set(acc, Op::Move(c32(SEED)));
        self.hash_walk(em, ty, &lay.shape, &lay.flat, vals, acc, Ptrs::Call, at)?;
        Ok(fmix(em, Operand::Local(acc)))
    }

    #[allow(clippy::too_many_arguments)]
    fn hash_walk(
        &mut self,
        em: &mut Emit,
        ty: TypeId,
        shape: &Shape,
        flat: &[ScalarTy],
        v: &[Operand],
        acc: LocalId,
        ptrs: Ptrs,
        at: SrcSpan,
    ) -> R<()> {
        let ir = self.ir;
        match shape {
            Shape::Scalar { slot, .. } => {
                let x = v[*slot as usize];
                match flat[*slot as usize] {
                    ScalarTy::F64 => mix_f64(em, acc, x),
                    ScalarTy::I64 => mix_i64(em, acc, x),
                    ScalarTy::F32 => {
                        let wide = em.tmp(
                            F64,
                            Op::Convert {
                                from: ScalarTy::F32,
                                to: F64,
                                signed: false,
                                a: x,
                            },
                        );
                        mix_f64(em, acc, wide);
                    }
                    _ => mix(em, acc, x),
                }
            }
            Shape::Pointer { slot, ty: pty, .. } => {
                self.hash_ptr(em, *pty, v[*slot as usize], acc, ptrs, at)?;
            }
            Shape::Fields(parts) => {
                let tys: Vec<TypeId> = match ir.types.get(ty) {
                    Some(Ty::Record { fields, .. }) => fields.iter().map(|f| f.ty).collect(),
                    Some(Ty::Tuple(items)) => items.clone(),
                    _ => vec![ty; parts.len()],
                };
                for (p, t) in parts.iter().zip(tys) {
                    self.hash_walk(em, t, p, flat, v, acc, ptrs, at)?;
                }
            }
            Shape::Opt { slot, inner, .. } => {
                let Some(Ty::Opt(ity)) = ir.types.get(ty) else {
                    return Err(NotCompiled::new("optional of a non-optional", at));
                };
                mix(em, acc, v[*slot as usize]);
                em.open();
                self.hash_walk(em, *ity, inner, flat, v, acc, ptrs, at)?;
                let then = em.close();
                em.emit(Stmt::If {
                    cond: v[*slot as usize],
                    then,
                    els: None,
                });
            }
            Shape::Union { slot, cases, .. } => {
                let tag = v[*slot as usize];
                let case_tys: Vec<Vec<TypeId>> = match ir.types.get(ty) {
                    Some(Ty::Union { cases, .. } | Ty::Closures { cases, .. }) => {
                        cases.iter().map(|c| c.fields.iter().map(|f| f.ty).collect()).collect()
                    }
                    _ => Vec::new(),
                };
                let name_value = ir.types.get(ty).is_some_and(Ty::is_name_value);
                if !name_value {
                    mix(em, acc, tag);
                }
                for (k, fields) in cases.iter().enumerate() {
                    let numeric = name_value && k < 2;
                    if fields.is_empty() && !name_value {
                        continue;
                    }
                    let hit = bin(em, BinKind::Eq, tag, c32(k as i32));
                    em.open();
                    if numeric {
                        // An `int` hashes as the `float` it equals.
                        let Some(Shape::Scalar { slot, .. }) = fields.first() else {
                            return Err(NotCompiled::new("typed name value", at));
                        };
                        let x = v[*slot as usize];
                        let f = if k == 0 {
                            em.tmp(
                                F64,
                                Op::Convert {
                                    from: I32,
                                    to: F64,
                                    signed: true,
                                    a: x,
                                },
                            )
                        } else {
                            x
                        };
                        mix_f64(em, acc, f);
                    } else {
                        if name_value {
                            mix(em, acc, tag);
                        }
                        for (j, p) in fields.iter().enumerate() {
                            let t = case_tys.get(k).and_then(|c| c.get(j)).copied().unwrap_or(ty);
                            self.hash_walk(em, t, p, flat, v, acc, ptrs, at)?;
                        }
                    }
                    let then = em.close();
                    em.emit(Stmt::If {
                        cond: hit,
                        then,
                        els: None,
                    });
                }
            }
        }
        Ok(())
    }

    fn hash_ptr(&mut self, em: &mut Emit, pty: TypeId, p: Operand, acc: LocalId, ptrs: Ptrs, at: SrcSpan) -> R<()> {
        let ir = self.ir;
        let heap = match ir.types.get(pty) {
            Some(Ty::Str) => {
                let f = self.str_hash_func();
                let h = em.local(I32);
                em.emit(Stmt::Call {
                    dsts: vec![h],
                    callee: Callee::Func(f),
                    args: vec![p],
                });
                mix(em, acc, Operand::Local(h));
                return Ok(());
            }
            Some(Ty::List { .. } | Ty::Bytes) => true,
            Some(t) if t.is_nominal() && self.is_boxed_ty(pty) => true,
            _ => false,
        };
        if !heap {
            return Err(NotCompiled::new("key hash of a map or set", at));
        }
        let h = self.heap_id(pty, at)?;
        self.hash_step(pty, at)?;
        let hop = c32(h.0 as i32);
        match ptrs {
            Ptrs::Call => {
                let f = self.hash_driver_id();
                em.emit(Stmt::Call {
                    dsts: vec![acc],
                    callee: Callee::Func(f),
                    args: vec![p, hop, Operand::Local(acc)],
                });
            }
            Ptrs::Push => em.emit(Stmt::Call {
                dsts: Vec::new(),
                callee: Callee::Func(WALK_PUSH),
                args: vec![p, c32(0), hop, c32(0)],
            }),
        }
        Ok(())
    }

    /// `str_hash(s) -> i32`: FNV-1a over the string's bytes.
    fn str_hash_func(&mut self) -> FuncId {
        if let Some(f) = self.str_hash {
            return f;
        }
        let mut b = FuncBuilder::new("str_hash", &[I32], &[I32], false);
        let s = b.param(0);
        let n = b.let_(
            I32,
            Op::Load {
                mem: Mem::I32,
                addr: s.into(),
                offset: 4,
            },
        );
        let (h, i) = (b.local(I32), b.local(I32));
        b.set(h, Op::Move(k32(0x811c_9dc5)));
        b.loop_(|b, top| {
            let done = b.let_(I32, Op::Bin(BinKind::GeU, I32, i.into(), n.into()));
            b.if_(done, |b| b.emit(Stmt::Return(vec![h.into()])));
            let at = b.let_(I32, Op::Bin(BinKind::Add, I32, s.into(), i.into()));
            let byte = b.let_(
                I32,
                Op::Load {
                    mem: Mem::I8U,
                    addr: at.into(),
                    offset: 12,
                },
            );
            let x = b.let_(I32, Op::Bin(BinKind::Xor, I32, h.into(), byte.into()));
            b.set(h, Op::Bin(BinKind::Mul, I32, x.into(), k32(0x0100_0193)));
            b.set(i, Op::Bin(BinKind::Add, I32, i.into(), c32(1)));
            b.emit(Stmt::Br(top));
        });
        b.emit(Stmt::Return(vec![h.into()]));
        let id = self.out.add_func(b.finish());
        self.str_hash = Some(id);
        id
    }

    pub(super) fn hash_driver_id(&mut self) -> FuncId {
        if let Some(f) = self.hash_driver {
            return f;
        }
        let f = self
            .out
            .add_func(FuncBuilder::new("rt_hash", &[I32; 3], &[I32], false).finish());
        self.hash_driver = Some(f);
        f
    }

    /// The step of pointer type `pty`: `step(p, acc) -> acc` mixes the block's own words and
    /// pushes the blocks inside.
    fn hash_step(&mut self, pty: TypeId, at: SrcSpan) -> R<FuncId> {
        if let Some((_, f)) = self.hash_steps.get(&pty) {
            return Ok(*f);
        }
        let h = self.heap_id(pty, at)?;
        let id = self
            .out
            .add_func(FuncBuilder::new("hash_step", &[I32; 2], &[I32], false).finish());
        self.hash_steps.insert(pty, (h, id));
        let mut em = Emit::new(&format!("hash_step_{}", h.0), &[I32, I32], &[I32]);
        let p = Operand::Local(LocalId(0));
        let acc = LocalId(1);
        let ir = self.ir;
        match ir.types.get(pty) {
            Some(Ty::List { .. } | Ty::Bytes) => {
                let (elem, item) = match ir.types.get(pty) {
                    Some(Ty::List { elem, .. }) => (*elem, self.lay(*elem, at)?),
                    _ => (pty, std::rc::Rc::new(crate::layout::byte_layout())),
                };
                let (items_at, stride) = (align_up(12, item.align), item.size);
                let len = em.tmp(
                    I32,
                    Op::Load {
                        mem: Mem::I32,
                        addr: p,
                        offset: 4,
                    },
                );
                mix(&mut em, acc, len);
                let i = em.local(I32);
                let (brk, top) = (em.label(), em.label());
                em.open();
                em.open();
                let done = bin(&mut em, BinKind::GeU, Operand::Local(i), len);
                em.emit(Stmt::BrIf { cond: done, label: brk });
                let off = bin(&mut em, BinKind::Mul, Operand::Local(i), c32(stride as i32));
                let addr = bin(&mut em, BinKind::Add, p, off);
                let dst = em.locals_of(&item.flat);
                super::shape::load(&mut em, &item.shape, &dst, addr, items_at);
                let vals: Vec<Operand> = dst.iter().map(|l| Operand::Local(*l)).collect();
                self.hash_walk(&mut em, elem, &item.shape, &item.flat, &vals, acc, Ptrs::Push, at)?;
                em.set(i, Op::Bin(BinKind::Add, I32, Operand::Local(i), c32(1)));
                em.emit(Stmt::Br(top));
                let body = em.close();
                em.emit(Stmt::Loop { label: top, body });
                let outer = em.close();
                em.emit(Stmt::Block {
                    label: brk,
                    body: outer,
                });
            }
            _ => {
                let cl = self.box_layout(pty, at)?;
                let dst = em.locals_of(&cl.flat);
                super::shape::load(&mut em, &cl.shape, &dst, p, super::boxed::contents_at(&cl));
                let vals: Vec<Operand> = dst.iter().map(|l| Operand::Local(*l)).collect();
                self.hash_walk(&mut em, pty, &cl.shape, &cl.flat, &vals, acc, Ptrs::Push, at)?;
            }
        }
        em.emit(Stmt::Return(vec![Operand::Local(acc)]));
        let mut f = em.finish();
        f.status = false;
        self.out.funcs[id.0 as usize] = f;
        Ok(id)
    }

    /// The driver `rt_hash(p, h, acc) -> acc`, written once every step is known.
    pub(super) fn build_hash_driver(&mut self) {
        let Some(id) = self.hash_driver else { return };
        let mut steps: Vec<(HeapId, FuncId)> = self.hash_steps.values().copied().collect();
        steps.sort_by_key(|(h, _)| h.0);
        let mut b = FuncBuilder::new("rt_hash", &[I32, I32, I32], &[I32], false);
        let (p, h, acc) = (b.param(0), b.param(1), b.param(2));
        let rbk = b.let_(I32, Op::RunBlock);
        let ld = |b: &mut FuncBuilder, addr: LocalId, off: u32| {
            b.let_(
                I32,
                Op::Load {
                    mem: Mem::I32,
                    addr: addr.into(),
                    offset: off,
                },
            )
        };
        let base = ld(&mut b, rbk, rb::WALK_LEN);
        b.emit(Stmt::Call {
            dsts: Vec::new(),
            callee: Callee::Func(WALK_PUSH),
            args: vec![p.into(), c32(0), h.into(), c32(0)],
        });
        b.block(|b, out| {
            b.loop_(|b, top| {
                let len = ld(b, rbk, rb::WALK_LEN);
                let empty = b.let_(I32, Op::Bin(BinKind::Eq, I32, len.into(), base.into()));
                b.emit(Stmt::BrIf {
                    cond: empty.into(),
                    label: out,
                });
                let last = b.let_(I32, Op::Bin(BinKind::Sub, I32, len.into(), c32(1)));
                b.emit(Stmt::Store {
                    mem: Mem::I32,
                    addr: rbk.into(),
                    offset: rb::WALK_LEN,
                    value: last.into(),
                });
                let stack = ld(b, rbk, rb::WALK);
                let off = b.let_(I32, Op::Bin(BinKind::Mul, I32, last.into(), c32(12)));
                let e = b.let_(I32, Op::Bin(BinKind::Add, I32, stack.into(), off.into()));
                let (cp, ch) = (ld(b, e, 0), ld(b, e, 8));
                for (hk, step) in &steps {
                    let is = b.let_(I32, Op::Bin(BinKind::Eq, I32, ch.into(), c32(hk.0 as i32)));
                    b.if_(is, |b| {
                        b.emit(Stmt::Call {
                            dsts: vec![acc],
                            callee: Callee::Func(*step),
                            args: vec![cp.into(), acc.into()],
                        });
                        b.emit(Stmt::Br(top));
                    });
                }
                b.emit(Stmt::Br(top));
            });
        });
        b.emit(Stmt::Return(vec![acc.into()]));
        self.out.funcs[id.0 as usize] = b.finish();
    }
}

/// A program of one function `hash$probe(addr) -> i32` that is the key hash of the value of `ty`
/// stored at `addr` (by the layout), for the tests that hold the hash to SameValueZero; the
/// program's other functions are the prelude's and the walks'.
#[doc(hidden)]
pub fn probe_key_hash(ir: &bench_ir::Program, ty: TypeId) -> Result<(crate::lir::Program, FuncId), NotCompiled> {
    let mut lw = Lowerer::new(ir);
    let at = super::none_span();
    let lay = lw.lay(ty, at)?;
    let mut em = Emit::new("hash$probe", &[I32], &[I32]);
    let dst = em.locals_of(&lay.flat);
    super::shape::load(&mut em, &lay.shape, &dst, Operand::Local(LocalId(0)), 0);
    let vals: Vec<Operand> = dst.iter().map(|l| Operand::Local(*l)).collect();
    let h = lw.hash_values(&mut em, ty, &vals, at)?;
    em.emit(Stmt::Return(vec![h]));
    let mut f = em.finish();
    f.status = false;
    let id = lw.out.add_func(f);
    lw.finish().map(|p| (p, id))
}
