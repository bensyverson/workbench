//! A lowered program carried over to another IR program of the same shape
//! (`bench_ir::print_shape`): two such programs lower to the same code and differ only in the
//! sites' spans and the params' build-time values, which the lowering keeps in tables. A compiled
//! engine that finds a module by shape keeps its code and rewrites those tables for the program
//! it runs now: a trap is reported at the current text's span, and a param not set reads the
//! current build-time value.

use super::data::scalar_bits;
use crate::lir::{Mem, Program};
use bench_ir::{SrcSpan, Ty, Value};
use std::collections::HashMap;

/// `prog`, lowered from a program whose shape's spans were `old`, as the lowering of a program
/// of the same shape whose spans are `new` and whose params are `ir`'s: each site's span moved,
/// each param's build-time value (the table, the image and the references' copies) made `ir`'s.
/// `None` when that cannot be told from the tables: the span lists do not correspond one for one,
/// a site's span is not among them, or the code holds a build-time value that changed
/// (`Program::param_immediates`).
pub fn rebase(prog: &Program, old: &[SrcSpan], new: &[SrcSpan], ir: &bench_ir::Program) -> Option<Program> {
    let moved = span_map(old, new)?;
    let builds = build_bits(prog, ir)?;
    let same = prog.params.iter().zip(&builds).all(|(s, b)| s.build == *b);
    if prog.param_immediates && !same {
        return None;
    }
    let mut out = prog.clone();
    for s in &mut out.sites {
        s.at = *moved.get(&s.at)?;
    }
    for (slot, b) in out.params.iter_mut().zip(builds) {
        slot.build = b;
    }
    let base = out.data_base;
    let writes: Vec<(u32, Mem, u64)> = out
        .params
        .iter()
        .map(|s| (s.at, s.mem, s.build))
        .chain(out.param_copies.iter().filter_map(|c| {
            let s = out.params.get(c.param as usize)?;
            Some((c.at, c.mem, s.build))
        }))
        .collect();
    for (at, mem, bits) in writes {
        let n = mem.bytes() as usize;
        let i = at.checked_sub(base)? as usize;
        out.data.get_mut(i..i + n)?.copy_from_slice(&bits.to_le_bytes()[..n]);
    }
    Some(out)
}

/// The build-time value of each param of `prog`'s table as `ir` gives it, in the table's bits:
/// what a lowering of `ir` would write (`param_table`). `None` when `ir`'s params are not the
/// table's or a value is not a scalar of its form.
pub fn build_bits(prog: &Program, ir: &bench_ir::Program) -> Option<Vec<u64>> {
    if ir.params.len() != prog.params.len() {
        return None;
    }
    let mut out = Vec::with_capacity(prog.params.len());
    for (slot, d) in prog.params.iter().zip(&ir.params) {
        if slot.id != d.id {
            return None;
        }
        let k = ir.consts.get(d.konst.index())?;
        let bits = match &k.value {
            Some(Value::Record(xs)) if !xs.is_empty() => {
                let Some(Ty::Record { fields, .. }) = ir.types.get(k.ty) else {
                    return None;
                };
                let t = ir.types.get(fields.first()?.ty)?;
                scalar_bits(t, &xs[0])?
            }
            // The image starts zeroed, and a constant that traps writes nothing.
            None => 0,
            Some(_) => return None,
        };
        let n = slot.mem.bytes() as usize;
        let mut cut = [0u8; 8];
        cut[..n].copy_from_slice(&bits.to_le_bytes()[..n]);
        out.push(u64::from_le_bytes(cut));
    }
    Some(out)
}

/// Each span of `old` to its counterpart in `new`, when the two correspond one for one: as long,
/// and no span sent to two places or two spans to one (a lowering keeps apart what differs in
/// span, so a merge would change its code).
fn span_map(old: &[SrcSpan], new: &[SrcSpan]) -> Option<HashMap<SrcSpan, SrcSpan>> {
    if old.len() != new.len() {
        return None;
    }
    let mut fwd = HashMap::with_capacity(old.len());
    let mut back = HashMap::with_capacity(old.len());
    for (a, b) in old.iter().zip(new) {
        if *fwd.entry(*a).or_insert(*b) != *b || *back.entry(*b).or_insert(*a) != *a {
            return None;
        }
    }
    Some(fwd)
}
