//! What the lowering does with a layout's `Shape`: the slots a value's parts occupy, literals,
//! deep equality, and loads and stores between slots and memory.

use super::emit::Emit;
use crate::layout::Shape;
use crate::lir::*;
use bench_ir::{Case, Ty, TypeId, TypeTable, Value};

/// The flat slots a (sub)shape's value occupies, in the order of its own type's flat slots. A
/// union's are its tag, then the pool slots its cases use, ascending (the pool is typed in
/// ascending slot order, which is the order of the union's own flat slots).
pub fn own_slots(s: &Shape, out: &mut Vec<u32>) {
    match s {
        Shape::Scalar { slot, .. } | Shape::Pointer { slot, .. } => out.push(*slot),
        Shape::Fields(parts) => parts.iter().for_each(|p| own_slots(p, out)),
        Shape::Opt { slot, inner, .. } => {
            out.push(*slot);
            own_slots(inner, out);
        }
        Shape::Union { slot, cases, .. } => {
            out.push(*slot);
            let mut pool = Vec::new();
            for p in cases.iter().flatten() {
                own_slots(p, &mut pool);
            }
            pool.sort_unstable();
            pool.dedup();
            out.extend(pool);
        }
    }
}

pub fn slots_of(s: &Shape) -> Vec<u32> {
    let mut v = Vec::new();
    own_slots(s, &mut v);
    v
}

pub fn zero(ty: ScalarTy) -> Operand {
    Operand::Const(match ty {
        ScalarTy::I32 => Const::I32(0),
        ScalarTy::I64 => Const::I64(0),
        ScalarTy::F32 => Const::F32(0.0),
        ScalarTy::F64 => Const::F64(0.0),
    })
}

pub fn zeros(flat: &[ScalarTy]) -> Vec<Operand> {
    flat.iter().map(|t| zero(*t)).collect()
}

fn scalar_const(types: &TypeTable, ty: TypeId, v: &Value) -> Option<Operand> {
    let c = match (types.get(ty)?, v) {
        (Ty::Bool, Value::Bool(b)) => Const::I32(i32::from(*b)),
        (Ty::Int(_), Value::Int(i)) => Const::I32(*i as i32),
        (Ty::Char, Value::Char(c)) => Const::I32(*c as i32),
        (Ty::Enum { .. }, Value::Enum(i)) => Const::I32(*i as i32),
        (Ty::Float(bench_ir::FloatTy::F64), Value::F64(x)) => Const::F64(*x),
        (Ty::Float(bench_ir::FloatTy::F32), Value::F32(x)) => Const::F32(*x),
        (Ty::Float(bench_ir::FloatTy::F32), Value::F64(x)) => Const::F32(*x as f32),
        _ => return None,
    };
    Some(Operand::Const(c))
}

/// Writes the constant `v` of type `ty` into `out` (a zeroed flat vector of the root type) at the
/// slots of `shape`. `None` when the value does not fit the type or holds a heap value. `param`
/// gives what a reference's slot holds for a param id (`Lowerer::param_ref`).
pub fn fill(
    types: &TypeTable,
    ty: TypeId,
    shape: &Shape,
    v: &Value,
    out: &mut [Operand],
    data: &mut dyn FnMut(TypeId, &Value) -> Option<u32>,
    param: &dyn Fn(bench_rt::ParamId) -> Option<u32>,
) -> Option<()> {
    let put = |out: &mut [Operand], slot: u32, o: Operand| out.get_mut(slot as usize).map(|s| *s = o);
    match (types.get(ty)?, shape, v) {
        // A param reference: its copy, then its slot.
        (Ty::Record { .. }, Shape::Fields(parts), Value::Param(id, x)) => {
            fill(types, ty, shape, x, out, data, param)?;
            let Some(Shape::Scalar { slot, .. }) = parts.last() else {
                return None;
            };
            put(out, *slot, Operand::Const(Const::I32(param(*id)? as i32)))
        }
        (Ty::Vec(vt), Shape::Fields(parts), Value::Vec(xs)) => {
            for (p, x) in parts.iter().zip(xs) {
                let Shape::Scalar { slot, .. } = p else { return None };
                let c = match vt.of {
                    bench_ir::FloatTy::F64 => Const::F64(*x),
                    bench_ir::FloatTy::F32 => Const::F32(*x as f32),
                };
                put(out, *slot, Operand::Const(c))?;
            }
            Some(())
        }
        (Ty::Tuple(tys), Shape::Fields(parts), Value::Tuple(vs)) => {
            for ((t, p), x) in tys.iter().zip(parts).zip(vs) {
                fill(types, *t, p, x, out, data, param)?;
            }
            Some(())
        }
        (Ty::Record { fields, .. }, Shape::Fields(parts), Value::Record(vs)) => {
            for ((f, p), x) in fields.iter().zip(parts).zip(vs) {
                fill(types, f.ty, p, x, out, data, param)?;
            }
            Some(())
        }
        (Ty::Opt(_), Shape::Opt { .. }, Value::None) => Some(()),
        (Ty::Opt(inner), Shape::Opt { slot, inner: s, .. }, Value::Some(x)) => {
            put(out, *slot, Operand::Const(Const::I32(1)))?;
            fill(types, *inner, s, x, out, data, param)
        }
        (
            Ty::Union { cases, .. } | Ty::Closures { cases, .. },
            Shape::Union {
                slot, cases: shapes, ..
            },
            Value::Case(i, vs),
        ) => {
            put(out, *slot, Operand::Const(Const::I32(*i as i32)))?;
            let case: &Case = cases.get(*i as usize)?;
            for ((f, p), x) in case.fields.iter().zip(shapes.get(*i as usize)?).zip(vs) {
                fill(types, f.ty, p, x, out, data, param)?;
            }
            Some(())
        }
        (_, Shape::Pointer { slot, .. }, v) => {
            let a = data(ty, v)?;
            put(out, *slot, Operand::Const(Const::I32(a as i32)))
        }
        (_, Shape::Scalar { slot, .. }, v) => put(out, *slot, scalar_const(types, ty, v)?),
        _ => None,
    }
}

fn bin(em: &mut Emit, k: BinKind, ty: ScalarTy, a: Operand, b: Operand) -> Operand {
    em.tmp(ScalarTy::I32, Op::Bin(k, ty, a, b))
}

fn and_all(em: &mut Emit, mut xs: Vec<Operand>) -> Operand {
    let Some(mut acc) = xs.pop() else {
        return Operand::Const(Const::I32(1));
    };
    while let Some(x) = xs.pop() {
        acc = bin(em, BinKind::And, ScalarTy::I32, x, acc);
    }
    acc
}

/// How `eq` compares two pointers of a type: a call or a refusal.
pub type PtrEq<'a> = &'a mut dyn FnMut(&mut Emit, TypeId, Operand, Operand) -> Operand;

/// `a == b` over a shape (`i32`, 0 or 1): IEEE inside, an absent optional equals an absent one
/// whatever its payload slots hold, a union compares tags, then the case's fields. Branch-free
/// unless the shape holds pointers: those are compared by `ptr`, only where they are present.
pub fn eq(em: &mut Emit, shape: &Shape, flat: &[ScalarTy], a: &[Operand], b: &[Operand], ptr: PtrEq) -> Operand {
    match shape {
        Shape::Scalar { slot, .. } => {
            let i = *slot as usize;
            bin(em, BinKind::Eq, flat[i], a[i], b[i])
        }
        Shape::Pointer { slot, ty, .. } => {
            let i = *slot as usize;
            ptr(em, *ty, a[i], b[i])
        }
        Shape::Fields(parts) => {
            let xs = parts.iter().map(|p| eq(em, p, flat, a, b, ptr)).collect();
            and_all(em, xs)
        }
        Shape::Opt { slot, inner, .. } if inner.has_pointers() => {
            let i = *slot as usize;
            let r = em.local(ScalarTy::I32);
            let same = bin(em, BinKind::Eq, ScalarTy::I32, a[i], b[i]);
            em.open();
            em.open();
            let inner_eq = eq(em, inner, flat, a, b, ptr);
            em.set(r, Op::Move(inner_eq));
            let present = em.close();
            em.open();
            em.set(r, Op::Move(Operand::Const(Const::I32(1))));
            let absent = em.close();
            em.emit(Stmt::If {
                cond: a[i],
                then: present,
                els: Some(absent),
            });
            let then = em.close();
            em.emit(Stmt::If {
                cond: same,
                then,
                els: None,
            });
            Operand::Local(r)
        }
        Shape::Opt { slot, inner, .. } => {
            let i = *slot as usize;
            let same = bin(em, BinKind::Eq, ScalarTy::I32, a[i], b[i]);
            let inner_eq = eq(em, inner, flat, a, b, ptr);
            let absent = em.tmp(ScalarTy::I32, Op::Un(UnKind::Eqz, ScalarTy::I32, a[i]));
            let either = bin(em, BinKind::Or, ScalarTy::I32, absent, inner_eq);
            bin(em, BinKind::And, ScalarTy::I32, same, either)
        }
        Shape::Union { slot, cases, .. } if shape.has_pointers() => {
            let i = *slot as usize;
            let r = em.local(ScalarTy::I32);
            let same = bin(em, BinKind::Eq, ScalarTy::I32, a[i], b[i]);
            em.open();
            em.set(r, Op::Move(Operand::Const(Const::I32(1))));
            for (k, fields) in cases.iter().enumerate() {
                if fields.is_empty() {
                    continue;
                }
                let hit = bin(
                    em,
                    BinKind::Eq,
                    ScalarTy::I32,
                    a[i],
                    Operand::Const(Const::I32(k as i32)),
                );
                em.open();
                let parts: Vec<Operand> = fields.iter().map(|p| eq(em, p, flat, a, b, ptr)).collect();
                let all = and_all(em, parts);
                em.set(r, Op::Move(all));
                let then = em.close();
                em.emit(Stmt::If {
                    cond: hit,
                    then,
                    els: None,
                });
            }
            let then = em.close();
            em.emit(Stmt::If {
                cond: same,
                then,
                els: None,
            });
            Operand::Local(r)
        }
        Shape::Union { slot, cases, .. } => {
            let i = *slot as usize;
            let mut xs = vec![bin(em, BinKind::Eq, ScalarTy::I32, a[i], b[i])];
            for (k, fields) in cases.iter().enumerate() {
                let other = bin(
                    em,
                    BinKind::Ne,
                    ScalarTy::I32,
                    a[i],
                    Operand::Const(Const::I32(k as i32)),
                );
                let parts: Vec<Operand> = fields.iter().map(|p| eq(em, p, flat, a, b, ptr)).collect();
                let all = and_all(em, parts);
                xs.push(bin(em, BinKind::Or, ScalarTy::I32, other, all));
            }
            and_all(em, xs)
        }
    }
}

/// Loads a value from memory at `addr + base` into the flat locals `dst`.
pub fn load(em: &mut Emit, shape: &Shape, dst: &[LocalId], addr: Operand, base: u32) {
    match shape {
        Shape::Scalar { slot, offset, mem } => em.set(
            dst[*slot as usize],
            Op::Load {
                mem: *mem,
                addr,
                offset: base + offset,
            },
        ),
        Shape::Pointer { slot, offset, .. } => em.set(
            dst[*slot as usize],
            Op::Load {
                mem: Mem::I32,
                addr,
                offset: base + offset,
            },
        ),
        Shape::Fields(parts) => parts.iter().for_each(|p| load(em, p, dst, addr, base)),
        Shape::Opt { slot, offset, inner } => {
            em.set(
                dst[*slot as usize],
                Op::Load {
                    mem: Mem::I8U,
                    addr,
                    offset: base + offset,
                },
            );
            load(em, inner, dst, addr, base);
        }
        Shape::Union {
            slot,
            offset,
            mem,
            cases,
        } => {
            em.set(
                dst[*slot as usize],
                Op::Load {
                    mem: *mem,
                    addr,
                    offset: base + offset,
                },
            );
            for (k, fields) in cases.iter().enumerate() {
                let c = bin(
                    em,
                    BinKind::Eq,
                    ScalarTy::I32,
                    Operand::Local(dst[*slot as usize]),
                    Operand::Const(Const::I32(k as i32)),
                );
                em.open();
                fields.iter().for_each(|p| load(em, p, dst, addr, base));
                let then = em.close();
                em.emit(Stmt::If {
                    cond: c,
                    then,
                    els: None,
                });
            }
        }
    }
}

/// Stores the flat values `src` into memory at `addr + base`.
pub fn store(em: &mut Emit, shape: &Shape, src: &[Operand], addr: Operand, base: u32) {
    match shape {
        Shape::Scalar { slot, offset, mem } => em.emit(Stmt::Store {
            mem: *mem,
            addr,
            offset: base + offset,
            value: src[*slot as usize],
        }),
        Shape::Pointer { slot, offset, .. } => em.emit(Stmt::Store {
            mem: Mem::I32,
            addr,
            offset: base + offset,
            value: src[*slot as usize],
        }),
        Shape::Fields(parts) => parts.iter().for_each(|p| store(em, p, src, addr, base)),
        Shape::Opt { slot, offset, inner } => {
            em.emit(Stmt::Store {
                mem: Mem::I8U,
                addr,
                offset: base + offset,
                value: src[*slot as usize],
            });
            em.open();
            store(em, inner, src, addr, base);
            let then = em.close();
            em.emit(Stmt::If {
                cond: src[*slot as usize],
                then,
                els: None,
            });
        }
        Shape::Union {
            slot,
            offset,
            mem,
            cases,
        } => {
            em.emit(Stmt::Store {
                mem: *mem,
                addr,
                offset: base + offset,
                value: src[*slot as usize],
            });
            for (k, fields) in cases.iter().enumerate() {
                let c = bin(
                    em,
                    BinKind::Eq,
                    ScalarTy::I32,
                    src[*slot as usize],
                    Operand::Const(Const::I32(k as i32)),
                );
                em.open();
                fields.iter().for_each(|p| store(em, p, src, addr, base));
                let then = em.close();
                em.emit(Stmt::If {
                    cond: c,
                    then,
                    els: None,
                });
            }
        }
    }
}
