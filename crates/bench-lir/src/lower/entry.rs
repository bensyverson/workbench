//! The uniform entry wrapper `entry$<name>(args, result) -> status`, and the memory layout of its
//! two areas, which the lowering and the codec share through [`entry_abi`].
//!
//! The args area: a `u32` count of the arguments given, then each parameter at its alignment. The
//! result area: the result value at 0, the failure value after it, then each `inout` parameter's
//! final value, each at its alignment. Status 0 means the result is written, 1 the failure.

use super::emit::Emit;
use super::fx::stripped;
use super::own::each_pointer;
use super::shape::{load, store};
use super::{Lowerer, NotCompiled, R, none_span};
use crate::layout::{align_up, layout};
use crate::lir::{BinKind, Callee, Const, Op, Operand, ScalarTy, Stmt};
use bench_ir::ParamMode;
use bench_ir::{FuncId, Program, SrcSpan, TypeId};
use bench_rt::TrapKind;

#[derive(Clone, Debug)]
pub struct EntryAbi {
    /// Each parameter's type and offset in the args area.
    pub params: Vec<(TypeId, u32)>,
    pub args_size: u32,
    pub result: (TypeId, u32),
    pub fail: Option<(TypeId, u32)>,
    /// Each `inout` parameter: its position, type and offset in the result area.
    pub inouts: Vec<(usize, TypeId, u32)>,
    pub result_size: u32,
}

pub fn entry_abi(ir: &Program, f: FuncId) -> Result<EntryAbi, NotCompiled> {
    let at = none_span();
    let func = ir
        .funcs
        .get(f.index())
        .ok_or_else(|| NotCompiled::new("missing entry", at))?;
    let lay = |t: TypeId| layout(&ir.types, t).map_err(|e| NotCompiled::new(format!("type ({e:?})"), at));
    let place = |size: &mut u32, t: TypeId| -> Result<u32, NotCompiled> {
        let l = lay(t)?;
        let off = align_up(*size, l.align);
        *size = off + l.size;
        Ok(off)
    };
    let mut args_size = 4;
    let mut params = Vec::new();
    let mut ptys = Vec::new();
    for p in &func.params {
        let ty = func
            .local(p.local)
            .map(|l| l.ty)
            .ok_or_else(|| NotCompiled::new("bad parameter", at))?;
        params.push((ty, place(&mut args_size, ty)?));
        ptys.push((ty, p.mode));
    }
    let mut size = 0;
    let result = (func.result, place(&mut size, func.result)?);
    let fail = match func.fails {
        Some(t) => Some((t, place(&mut size, t)?)),
        None => None,
    };
    let mut inouts = Vec::new();
    for (i, (ty, mode)) in ptys.iter().enumerate() {
        if *mode == bench_ir::ParamMode::Inout {
            inouts.push((i, *ty, place(&mut size, *ty)?));
        }
    }
    Ok(EntryAbi {
        params,
        args_size,
        result,
        fail,
        inouts,
        result_size: size,
    })
}

fn c32(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

impl Lowerer<'_> {
    /// Emits the wrapper of the entry `name`.
    pub fn entry(&mut self, name: &str) -> R<()> {
        let ir = self.ir;
        let at = none_span();
        let Some(idx) = ir.entries.iter().position(|(n, _)| n == name) else {
            return Err(NotCompiled::new(format!("entry {name}"), at));
        };
        let fid = ir.entries[idx].1;
        let func = &ir.funcs[fid.index()];
        let abi = entry_abi(ir, fid)?;
        let sig = self.sig(fid, at)?;
        let file = ir.entry_files.get(idx).copied().unwrap_or(0);
        let span = SrcSpan::new(file, 0, 0);
        let fname = stripped(&func.name);
        let mut em = Emit::new(&format!("entry${name}"), &[ScalarTy::I32, ScalarTy::I32], &[]);
        let (args, res) = (
            Operand::Local(crate::lir::LocalId(0)),
            Operand::Local(crate::lir::LocalId(1)),
        );
        let given = em.tmp(
            ScalarTy::I32,
            Op::Load {
                mem: crate::lir::Mem::I32,
                addr: args,
                offset: 0,
            },
        );
        let mut argv: Vec<Operand> = Vec::new();
        // The arguments the host made are dropped after the call, but an `inout` one moves into
        // the call and comes back in the result area.
        let mut to_drop: Vec<(usize, Vec<Operand>)> = Vec::new();
        for (i, ((_, off), l)) in abi.params.iter().zip(&sig.params).enumerate() {
            let dst = em.locals_of(&l.flat);
            let default = ir.entry_defaults.get(idx).and_then(|d| d.get(i)).copied().flatten();
            if let Some(d) = default {
                let has = em.tmp(
                    ScalarTy::I32,
                    Op::Bin(BinKind::GtU, ScalarTy::I32, given, c32(i as i32)),
                );
                em.open();
                load(&mut em, &l.shape, &dst, args, *off);
                let then = em.close();
                em.open();
                let dsig = self.sig(d, at)?;
                let target = self.inst(d, span);
                let status = em.local(ScalarTy::I32);
                let outs = em.locals_of(&dsig.result_flat());
                let mut dsts = vec![status];
                dsts.extend(&outs);
                em.emit(Stmt::Call {
                    dsts,
                    callee: Callee::Func(target),
                    args: Vec::new(),
                });
                for (t, o) in dst.iter().zip(&outs) {
                    em.set(*t, Op::Move(Operand::Local(*o)));
                }
                let els = em.close();
                em.emit(Stmt::If {
                    cond: has,
                    then,
                    els: Some(els),
                });
            } else {
                load(&mut em, &l.shape, &dst, args, *off);
            }
            if func.params.get(i).is_some_and(|p| p.mode == ParamMode::Value) {
                to_drop.push((i, dst.iter().map(|l| Operand::Local(*l)).collect()));
            }
            argv.extend(dst.into_iter().map(Operand::Local));
        }
        // Every pointer type the host may read back has a heap kind to be dropped by.
        let mut tys = vec![sig.result.clone()];
        tys.extend(sig.fail.clone());
        tys.extend(sig.params.iter().cloned());
        for l in tys {
            let mut ptys = Vec::new();
            crate::layout::pointers_of(&l.shape, &mut ptys);
            for ty in ptys {
                let _ = self.heap_id(ty, at);
            }
        }
        let target = self.inst(fid, span);
        if func.counted {
            let site = self.site(&[TrapKind::Steps, TrapKind::Depth], span, &fname);
            em.emit(Stmt::Tick(site));
            em.emit(Stmt::Enter(site));
        }
        let status = em.local(ScalarTy::I32);
        let outs = em.locals_of(&sig.result_flat());
        let mut dsts = vec![status];
        dsts.extend(&outs);
        em.emit(Stmt::Call {
            dsts,
            callee: Callee::Func(target),
            args: argv,
        });
        if func.counted {
            em.emit(Stmt::Leave);
        }
        for (i, ops) in to_drop {
            let shape = &sig.params[i].shape;
            each_pointer(&mut em, shape, &ops, &mut |em, ty, p| {
                if let Ok(h) = self.heap_id(ty, at) {
                    em.emit(Stmt::Drop { value: p, heap: h });
                }
            });
        }
        let outs: Vec<Operand> = outs.into_iter().map(Operand::Local).collect();
        let mut at_slot = sig.result.flat.len();
        em.open();
        if let (Some((_, off)), Some(l)) = (abi.fail, &sig.fail) {
            store(&mut em, &l.shape, &outs[at_slot..], res, off);
        }
        let failed = em.close();
        em.open();
        store(&mut em, &sig.result.shape, &outs, res, abi.result.1);
        let ok = em.close();
        em.emit(Stmt::If {
            cond: Operand::Local(status),
            then: failed,
            els: Some(ok),
        });
        if let Some(l) = &sig.fail {
            at_slot += l.flat.len();
        }
        for ((pi, _, off), idx) in abi.inouts.iter().zip(sig.inouts.iter()) {
            debug_assert_eq!(pi, idx);
            let l = &sig.params[*idx];
            store(&mut em, &l.shape, &outs[at_slot..], res, *off);
            at_slot += l.flat.len();
        }
        em.open();
        em.emit(Stmt::Fail(Vec::new()));
        let then = em.close();
        em.emit(Stmt::If {
            cond: Operand::Local(status),
            then,
            els: None,
        });
        em.emit(Stmt::Return(Vec::new()));
        self.out.add_func(em.finish());
        Ok(())
    }
}
