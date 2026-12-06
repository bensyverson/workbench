//! A primitive with no native lowering, called through the bridge (`crate::bridge`): one entry of
//! the primitive table per name and types, one args area and one result area per entry in the
//! constants image, and a call of the status import `env.rt_prim(prim, site, args, result)`.
//!
//! The areas are in the image, not allocated per call: a bridged primitive never calls back into
//! Bench code, so no two bridged calls are ever in flight at once, and an entry's areas are free
//! again as soon as its result is loaded. The arguments are stored borrowed (the bridge only
//! reads them); the result's blocks are fresh and owned here.

use super::fx::Fx;
use super::own::Ev;
use super::shape::{load, store};
use super::{Lowerer, NotCompiled, R};
use crate::layout::align_up;
use crate::lir::{Callee, Const, Import, ImportId, Operand, PrimEntry, RT_PRIM, ScalarTy, Stmt};
use bench_ir::{SrcSpan, Ty, TypeId};
use bench_rt::TrapKind;

const I32: ScalarTy = ScalarTy::I32;

/// What a bridged call's site may report: any trap a primitive raises (never steps or depth, which
/// only calls of Bench code count).
const KINDS: [TrapKind; 8] = [
    TrapKind::Index,
    TrapKind::Overflow,
    TrapKind::DivisionByZero,
    TrapKind::Conversion,
    TrapKind::Capacity,
    TrapKind::NegativeExponent,
    TrapKind::Cells,
    TrapKind::NameType,
];

/// Where a table entry's areas are: its number, the args area's and the result area's absolute
/// addresses, and each argument's offset in the args area.
pub(super) struct Areas {
    pub prim: u32,
    pub args: u32,
    pub result: u32,
    pub offsets: Vec<u32>,
}

impl Lowerer<'_> {
    /// The bridge's import, added the first time a primitive is bridged.
    fn bridge_import(&mut self) -> ImportId {
        if let Some(i) = self.bridge_import {
            return i;
        }
        let id = self.out.add_import(Import {
            module: "env".into(),
            name: RT_PRIM.into(),
            params: vec![I32; 4],
            results: Vec::new(),
            status: true,
        });
        self.bridge_import = Some(id);
        id
    }

    /// The table entry of primitive `name` at these types, and its areas, made on first use.
    fn prim_entry(&mut self, name: &str, tys: &[TypeId], ty: TypeId, at: SrcSpan) -> R<Areas> {
        let key = (name.to_string(), tys.to_vec(), ty);
        if let Some(i) = self.prim_index.get(&key) {
            let i = *i;
            let e = &self.out.prims[i as usize];
            let (args, result) = self.prim_areas[i as usize];
            return Ok(Areas {
                prim: i,
                args,
                result,
                offsets: e.args.iter().map(|(_, o)| *o).collect(),
            });
        }
        let mut size = 0;
        let mut args = Vec::with_capacity(tys.len());
        for t in tys {
            let l = self.lay(*t, at)?;
            let off = align_up(size, l.align);
            size = off + l.size;
            args.push((*t, off));
        }
        let result_size = self.lay(ty, at)?.size;
        let args_at = self.data_base + self.data_alloc(size);
        let result_at = self.data_base + self.data_alloc(result_size);
        let i = self.out.prims.len() as u32;
        let offsets = args.iter().map(|(_, o)| *o).collect();
        self.out.prims.push(PrimEntry {
            name: name.to_string(),
            args,
            result: ty,
        });
        self.prim_areas.push((args_at, result_at));
        self.prim_index.insert(key, i);
        Ok(Areas {
            prim: i,
            args: args_at,
            result: result_at,
            offsets,
        })
    }
}

/// Whether a value of `ty` holds a function value somewhere (which the bridge cannot pass:
/// bench-rt would call it back).
fn holds_function(types: &bench_ir::TypeTable, ty: TypeId) -> bool {
    let mut seen = vec![false; types.len()];
    let mut stack = vec![ty];
    while let Some(t) = stack.pop() {
        match seen.get_mut(t.0 as usize) {
            Some(s) if !*s => *s = true,
            _ => continue,
        }
        match types.get(t) {
            Some(Ty::Closures { .. }) => return true,
            Some(other) => stack.extend(other.children()),
            None => {}
        }
    }
    false
}

fn c32(n: u32) -> Operand {
    Operand::Const(Const::I32(n as i32))
}

impl Fx<'_, '_> {
    /// `name(evs)` of types `tys` giving `ty`, through the bridge. The arguments' temporaries are
    /// released after the call; the result is owned.
    pub(super) fn bridged(&mut self, name: &str, tys: &[TypeId], ty: TypeId, evs: Vec<Ev>, span: SrcSpan) -> R<Ev> {
        let types = &self.lw.ir.types;
        if tys
            .iter()
            .chain(std::iter::once(&ty))
            .any(|t| holds_function(types, *t))
        {
            return Err(NotCompiled::new(format!("prim {name} given a function"), span));
        }
        let a = self.lw.prim_entry(name, tys, ty, span)?;
        for ((ev, t), off) in evs.iter().zip(tys).zip(&a.offsets) {
            let lay = self.lay_of(*t, span)?;
            store(&mut self.em, &lay.shape, &ev.vals, c32(a.args), *off);
        }
        let imp = self.lw.bridge_import();
        let site = self.site(&KINDS, span);
        let status = self.em.local(I32);
        self.em.emit(Stmt::Call {
            dsts: vec![status],
            callee: Callee::Import(imp),
            args: vec![c32(a.prim), c32(site.0), c32(a.args), c32(a.result)],
        });
        let lay = self.lay_of(ty, span)?;
        let dst = self.em.locals_of(&lay.flat);
        load(&mut self.em, &lay.shape, &dst, c32(a.result), 0);
        for (ev, t) in evs.iter().zip(tys) {
            self.release(ev, *t, span)?;
        }
        Ok(Ev::owned(dst.into_iter().map(Operand::Local).collect()))
    }
}
