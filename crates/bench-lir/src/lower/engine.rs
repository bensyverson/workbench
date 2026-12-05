//! The LIR engine: bench-rt's `Engine` over the LIR interpreter, with a codec for the values the
//! heap-free forms hold (scalars, vectors, records, tuples, optionals, enums, unions) between
//! `Val`s and the entry wrapper's args and result areas (`entry_abi`). A value with a heap
//! part (a list, a string) is not coded here: the call is an internal error.

use super::NotCompiled;
use super::arith::host_math;
use super::entry::{EntryAbi, entry_abi};
use crate::interp::{Imports, LirError, Returned};
use crate::layout::{Shape, align_up, layout};
use crate::lir::{self, Const, Import, Mem};
use crate::machine::Machine;
use crate::region::Region;
use bench_check::{Checked, FileId};
use bench_ir::{FloatTy, IntTy, Program, Ty, TypeId};
use bench_rt::{Budget, Engine, Execution, Internal, Outcome, Rec, RunError, Val};
use std::rc::Rc;
use wb_base::Span;

pub struct LirEngine<'p> {
    ir: &'p Program,
    lir: lir::Program,
    checked: Option<&'p Checked>,
    inouts: Vec<(usize, Val)>,
}

struct Host;

impl Imports for Host {
    fn call(&mut self, import: &Import, args: &[Const]) -> Result<Vec<Const>, String> {
        let xs: Vec<f64> = args
            .iter()
            .map(|c| match c {
                Const::F64(x) => Ok(*x),
                _ => Err(format!("{} takes f64s", import.name)),
            })
            .collect::<Result<_, _>>()?;
        host_math(&import.name, &xs)
            .map(|r| vec![Const::F64(r)])
            .ok_or_else(|| format!("no import {}", import.name))
    }
}

impl<'p> LirEngine<'p> {
    /// Lowers `entries` of `ir`; a program with a form the lowering does not compile is refused.
    pub fn new(ir: &'p Program, entries: &[&str]) -> Result<LirEngine<'p>, NotCompiled> {
        Ok(LirEngine {
            ir,
            lir: super::lower(ir, entries)?,
            checked: None,
            inouts: Vec::new(),
        })
    }

    /// Names a trap's function by the declaration that holds its span, as bench-eval does.
    pub fn with_checked(mut self, checked: &'p Checked) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn lir(&self) -> &lir::Program {
        &self.lir
    }

    /// The final value of each `inout` parameter of the last entry call, by position.
    pub fn inouts(&self) -> &[(usize, Val)] {
        &self.inouts
    }

    fn internal() -> RunError {
        RunError::Internal(Internal {
            file: FileId(0),
            span: Span::new(0, 0),
        })
    }

    fn run(&mut self, entry: &str, args: Vec<Val>, budget: Budget) -> Execution {
        let fail = |e: RunError, counts| Execution { result: Err(e), counts };
        let none = bench_rt::Counts::default();
        let ir = self.ir;
        let Some(idx) = ir.entries.iter().position(|(n, _)| n == entry) else {
            return fail(RunError::NoSuchFunction(entry.to_string()), none);
        };
        let fid = ir.entries[idx].1;
        let (Some(func), Some(wrapper)) = (ir.funcs.get(fid.index()), self.lir.find_func(&format!("entry${entry}")))
        else {
            return fail(RunError::NoSuchFunction(entry.to_string()), none);
        };
        let defaults = (args.len()..func.params.len())
            .filter(|i| {
                ir.entry_defaults
                    .get(idx)
                    .and_then(|d| d.get(*i))
                    .copied()
                    .flatten()
                    .is_some()
            })
            .count();
        if args.len() > func.params.len() || args.len() + defaults != func.params.len() {
            return fail(
                RunError::Arity {
                    expected: func.params.len(),
                    got: args.len(),
                },
                none,
            );
        }
        let Ok(abi) = entry_abi(ir, fid) else {
            return fail(Self::internal(), none);
        };
        let codec = Codec { ir };
        let mut m = Machine::new(&self.lir);
        m.begin(budget);
        let res_off = align_up(abi.args_size, 16);
        let Some(base) = m.region_mut().chunk(res_off + abi.result_size + 16) else {
            return fail(Self::internal(), none);
        };
        let res_at = base + res_off;
        let region = m.region_mut();
        region.write_u32(base, args.len() as u32);
        for (v, (ty, off)) in args.iter().zip(&abi.params) {
            if codec.write(region, *ty, v, base + off).is_none() {
                return fail(Self::internal(), none);
            }
        }
        let run = m.call(
            wrapper,
            &[Const::I32(base as i32), Const::I32(res_at as i32)],
            &mut Host,
        );
        let counts = m.region().counts();
        self.inouts.clear();
        let region = m.region();
        let result = match run {
            Ok(Returned::Value(_)) => codec
                .read(region, abi.result.0, res_at + abi.result.1)
                .map(Outcome::Value)
                .ok_or_else(Self::internal),
            Ok(Returned::Failed(_)) => match abi.fail {
                Some((t, off)) => codec
                    .read(region, t, res_at + off)
                    .map(Outcome::Failed)
                    .ok_or_else(Self::internal),
                None => Err(Self::internal()),
            },
            Err(LirError::Trap(t)) => Err(RunError::Trap(match self.checked {
                Some(c) => t.name_function(c),
                None => t,
            })),
            Err(LirError::Internal(_)) => Err(Self::internal()),
        };
        if result.is_ok() {
            self.inouts = read_inouts(&codec, region, &abi, res_at);
        }
        Execution { result, counts }
    }
}

fn read_inouts(codec: &Codec, region: &Region, abi: &EntryAbi, res_at: u32) -> Vec<(usize, Val)> {
    abi.inouts
        .iter()
        .filter_map(|(i, t, off)| codec.read(region, *t, res_at + off).map(|v| (*i, v)))
        .collect()
}

impl Engine for LirEngine<'_> {
    fn execute(&mut self, entry: &str, args: Vec<Val>, budget: Budget) -> Execution {
        self.run(entry, args, budget)
    }
}

/// `Val`s to and from memory by a type's layout.
struct Codec<'a> {
    ir: &'a Program,
}

fn int_of(bits: u64, t: IntTy) -> i64 {
    if t.signed() {
        i64::from(bits as u32 as i32)
    } else {
        i64::from(bits as u32)
    }
}

impl Codec<'_> {
    fn shape(&self, ty: TypeId) -> Option<Shape> {
        let l = layout(&self.ir.types, ty).ok()?;
        (!l.shape.has_pointers()).then_some(l.shape)
    }

    fn write(&self, r: &mut Region, ty: TypeId, v: &Val, at: u32) -> Option<()> {
        let shape = self.shape(ty)?;
        self.put(r, ty, &shape, v, at)
    }

    fn read(&self, r: &Region, ty: TypeId, at: u32) -> Option<Val> {
        let shape = self.shape(ty)?;
        self.get(r, ty, &shape, at)
    }

    fn put(&self, r: &mut Region, ty: TypeId, shape: &Shape, v: &Val, at: u32) -> Option<()> {
        let t = self.ir.types.get(ty)?;
        match (t, shape) {
            (Ty::Unit, _) => Some(()),
            (Ty::Vec(_), Shape::Fields(parts)) => {
                let (Val::Vec(_, a) | Val::VecF(_, a)) = v else {
                    return None;
                };
                for (p, x) in parts.iter().zip(a.iter()) {
                    let Shape::Scalar { offset, mem, .. } = p else {
                        return None;
                    };
                    let bits = if *mem == Mem::F32 {
                        u64::from((*x as f32).to_bits())
                    } else {
                        x.to_bits()
                    };
                    r.store(*mem, at + offset, bits)?;
                }
                Some(())
            }
            (Ty::Tuple(tys), Shape::Fields(parts)) => {
                let Val::Tuple(vs) = v else { return None };
                tys.iter()
                    .zip(parts)
                    .zip(vs.iter())
                    .try_for_each(|((t, p), x)| self.put(r, *t, p, x, at))
            }
            (Ty::Record { fields, .. }, Shape::Fields(parts)) => {
                let Val::Record(rec) = v else { return None };
                fields
                    .iter()
                    .zip(parts)
                    .zip(&rec.fields)
                    .try_for_each(|((f, p), x)| self.put(r, f.ty, p, x, at))
            }
            (Ty::Opt(inner), Shape::Opt { offset, inner: s, .. }) => {
                if matches!(v, Val::None) {
                    return r.store(Mem::I8U, at + offset, 0);
                }
                r.store(Mem::I8U, at + offset, 1)?;
                self.put(r, *inner, s, v, at)
            }
            (
                Ty::Union { cases, .. } | Ty::Closures { cases, .. },
                Shape::Union {
                    offset,
                    mem,
                    cases: shapes,
                    ..
                },
            ) => {
                let (index, fields): (u32, Vec<Val>) = if t.is_name_value() {
                    let i = match v {
                        Val::Int(_) => 0,
                        Val::F64(_) => 1,
                        Val::Bool(_) => 3,
                        Val::Char(_) => 4,
                        _ => return None,
                    };
                    (i, vec![v.clone()])
                } else {
                    let Val::Case(rec) = v else { return None };
                    (rec.index, rec.fields.clone())
                };
                r.store(*mem, at + offset, u64::from(index))?;
                let (case, ps) = (cases.get(index as usize)?, shapes.get(index as usize)?);
                case.fields
                    .iter()
                    .zip(ps)
                    .zip(&fields)
                    .try_for_each(|((f, p), x)| self.put(r, f.ty, p, x, at))
            }
            (_, Shape::Scalar { offset, mem, .. }) => {
                let bits = match (t, v) {
                    (Ty::Int(_), Val::Int(i)) => *i as u64,
                    (Ty::Bool, Val::Bool(b)) => u64::from(*b),
                    (Ty::Char, Val::Char(c)) => u64::from(*c as u32),
                    (Ty::Enum { .. }, Val::Enum(_, i)) => u64::from(*i),
                    (Ty::Float(FloatTy::F64), Val::F64(x)) => x.to_bits(),
                    (Ty::Float(FloatTy::F32), Val::F64(x)) => u64::from((*x as f32).to_bits()),
                    _ => return None,
                };
                r.store(*mem, at + offset, bits)
            }
            _ => None,
        }
    }

    fn get(&self, r: &Region, ty: TypeId, shape: &Shape, at: u32) -> Option<Val> {
        let t = self.ir.types.get(ty)?;
        Some(match (t, shape) {
            (Ty::Unit, _) => Val::Unit,
            (Ty::Vec(vt), Shape::Fields(parts)) => {
                let mut a = [0.0; 4];
                for (slot, p) in a.iter_mut().zip(parts) {
                    let Shape::Scalar { offset, mem, .. } = p else {
                        return None;
                    };
                    let bits = r.load(*mem, at + offset)?;
                    *slot = if *mem == Mem::F32 {
                        f64::from(f32::from_bits(bits as u32))
                    } else {
                        f64::from_bits(bits)
                    };
                }
                match vt.of {
                    FloatTy::F64 => Val::Vec(vt.n, Rc::new(a)),
                    FloatTy::F32 => Val::VecF(vt.n, Rc::new(a)),
                }
            }
            (Ty::Tuple(tys), Shape::Fields(parts)) => Val::Tuple(Rc::new(
                tys.iter()
                    .zip(parts)
                    .map(|(t, p)| self.get(r, *t, p, at))
                    .collect::<Option<Vec<_>>>()?,
            )),
            (Ty::Record { decl, fields, .. }, Shape::Fields(parts)) => Val::Record(Rc::new(Rec {
                decl: *decl,
                index: 0,
                fields: fields
                    .iter()
                    .zip(parts)
                    .map(|(f, p)| self.get(r, f.ty, p, at))
                    .collect::<Option<Vec<_>>>()?,
            })),
            (Ty::Opt(inner), Shape::Opt { offset, inner: s, .. }) => {
                if r.load(Mem::I8U, at + offset)? == 0 {
                    Val::None
                } else {
                    self.get(r, *inner, s, at)?
                }
            }
            (
                Ty::Union { decl, cases, .. },
                Shape::Union {
                    offset,
                    mem,
                    cases: shapes,
                    ..
                },
            ) => {
                let index = r.load(*mem, at + offset)? as u32;
                let (case, ps) = (cases.get(index as usize)?, shapes.get(index as usize)?);
                let fields = case
                    .fields
                    .iter()
                    .zip(ps)
                    .map(|(f, p)| self.get(r, f.ty, p, at))
                    .collect::<Option<Vec<_>>>()?;
                if t.is_name_value() {
                    fields.into_iter().next()?
                } else {
                    Val::Case(Rc::new(Rec {
                        decl: *decl,
                        index,
                        fields,
                    }))
                }
            }
            (_, Shape::Scalar { offset, mem, .. }) => {
                let bits = r.load(*mem, at + offset)?;
                match t {
                    Ty::Int(i) => Val::Int(int_of(bits, *i)),
                    Ty::Bool => Val::Bool(bits & 1 != 0),
                    Ty::Char => Val::Char(char::from_u32(bits as u32)?),
                    Ty::Enum { decl, .. } => Val::Enum(*decl, bits as u32),
                    Ty::Float(FloatTy::F64) => Val::F64(f64::from_bits(bits)),
                    Ty::Float(FloatTy::F32) => Val::F64(f64::from(f32::from_bits(bits as u32))),
                    _ => return None,
                }
            }
            _ => return None,
        })
    }
}
