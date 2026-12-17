//! The C of the adjustable places: each `<p>_adjust_<control>`, and the table `c/session.c` runs them by.

use super::{SessionError, c_str, walk_c};
use crate::adjust::Added;
use crate::desc::describe;
use crate::header::{Gen, Header};
use bench_check::{Checked, TyKind};
use bench_ir::{Program as IrProgram, TypeId};
use bench_lir::align_up;
use bench_lir::layout::layout;
use bench_lir::lir::Program as LirProgram;
use bench_lir::lower::EntryAbi;
use std::fmt::Write;

/// An entry wrapper's C name and result type.
pub(super) type Symbol<'a> = dyn Fn(&str) -> Result<(String, String), SessionError> + 'a;

pub(super) struct Glue<'s, 'a> {
    pub g: &'s mut Gen<'a>,
    pub ck: &'a Checked,
    pub header: &'s Header,
    pub ir: &'s IrProgram,
    pub lir: &'s LirProgram,
    pub added: &'s Added,
    /// Each added entry: its name, convention and where its args and result areas lie.
    pub areas: &'s [(&'s str, EntryAbi, u32, u32)],
    pub symbol: &'s Symbol<'s>,
}

#[derive(Default)]
pub(super) struct Adjusting {
    /// Walkers, tables and argument functions, before the Program's table.
    pub code: String,
    /// The public functions.
    pub api: String,
    /// The last members of the Program's table.
    pub tail: String,
}

impl Glue<'_, '_> {
    /// The `bs_fnc` of the added entry `name`, whose two arguments it takes in order.
    fn fnc(&self, name: &str) -> Result<String, SessionError> {
        let (_, abi, args_at, res_at) = self
            .areas
            .iter()
            .find(|(n, ..)| *n == name)
            .ok_or_else(|| SessionError::new(format!("no area for {name}")))?;
        let off = |k: usize| {
            abi.params
                .get(k)
                .map(|(_, o)| *o)
                .ok_or_else(|| SessionError::new("an added function with no such argument"))
        };
        let (symbol, _) = (self.symbol)(name)?;
        Ok(format!(
            "{{ {symbol}, {args_at}u, {res_at}u, {}u, {}u }}",
            off(0)?,
            off(1)?
        ))
    }
}

pub(super) fn adjusts(x: &mut Glue<'_, '_>) -> Result<Adjusting, SessionError> {
    let targets = &x.header.targets.live;
    let p = x.header.prefix.clone();
    let run_c = x.header.run_ty.clone();
    let mut out = Adjusting::default();
    if targets.is_empty() {
        out.tail = ",\n  NULL, 0u, 0u, { 0 }".to_string();
        return Ok(out);
    }
    let mut rows = Vec::new();
    for (i, (t, (entry, v_ty))) in targets.iter().zip(&x.added.writers).enumerate() {
        let v_ty: TypeId = *v_ty;
        let l = layout(&x.ir.types, v_ty).map_err(|e| SessionError::new(format!("{e:?}")))?;
        let desc = describe(x.ck, t.ty, &x.ir.types, v_ty)
            .map_err(|e| SessionError::new(format!("`{}` has no descriptor: {e}", t.address)))?;
        let _ = writeln!(out.code, "static void bs_{p}_tw{i}(Cx *x, u32 at, bs_visit f) {{");
        walk_c(&mut out.code, &l.shape, &x.lir.heaps, 0)?;
        out.code.push_str("  (void)x;\n  (void)at;\n  (void)f;\n}\n\n");
        out.code.push_str(&desc.to_c(&format!("bs_{p}_t{i}")));
        out.code.push_str("\n\n");
        rows.push(format!(
            "  {{ {}, &bs_{p}_t{i}_desc, {}u, {}u, bs_{p}_tw{i}, {} }}",
            c_str(&t.address),
            align_up(l.size.max(1), 16),
            l.size,
            x.fnc(entry)?
        ));

        let proto = x
            .header
            .protos
            .iter()
            .find(|pr| pr.name == x.header.adjusts[i])
            .ok_or_else(|| SessionError::new("the header declares no adjust for a target"))?;
        let sig: Vec<String> = proto.params.iter().map(|a| format!("{} {}", a.ty, a.name)).collect();
        let mut ty = t.ty;
        while let TyKind::Range { base, .. } = x.ck.types.kind(ty) {
            ty = *base;
        }
        let (refuse, write, locals) = if matches!(x.ck.types.kind(ty), TyKind::String) {
            let off = desc.nodes[desc.root as usize].off;
            (
                "!value || !bs_utf8(value)".to_string(),
                format!("st_i32(&r->x, at + {off}u, bs_str_new(r, value));"),
                String::new(),
            )
        } else {
            let (fns, code) = super::ports::value_fns(x.g, x.ck, &desc, t.ty, format!("t{i}"))?;
            out.code.push_str(&code);
            let (ck_fn, wr_fn) = fns.ok_or_else(|| SessionError::new("a value with no C argument"))?;
            let (arg, locals) = if matches!(x.ck.types.kind(ty), TyKind::Optional(_)) {
                let c = x.g.cty(ty).map_err(|e| SessionError::new(e.to_string()))?.c;
                (
                    "v",
                    format!("  {c} v;\n  memset(&v, 0, sizeof v);\n  v.has = has;\n  v.value = value;\n"),
                )
            } else {
                ("value", String::new())
            };
            (
                format!("!{ck_fn}({arg})"),
                format!("{wr_fn}(&r->x, at, {arg});"),
                locals,
            )
        };
        let _ = write!(
            out.api,
            "wb_status {}({}) {{\n  bs_run *r;\n  u32 at;\n{locals}  if (!run || run->bs.trapped || run->bs.closed) return WB_BAD_CALL;\n  r = &run->bs;\n  if ({refuse}) return WB_REFUSED;\n  if (setjmp(r->x.fail)) {{\n    bs_stop(&run->bs, 1, bs_hook_site(run->bs.prog, BS_STEP));\n    return WB_TRAPPED;\n  }}\n  at = bs_tslot(r, {i}u);\n  {write}\n  return bs_adjust(r, {i}u);\n}}\n\n",
            proto.name,
            sig.join(", ")
        );
    }
    let _ = write!(
        out.code,
        "static const bs_tcfg bs_{p}_targets[] = {{\n{}\n}};\n\n",
        rows.join(",\n")
    );
    let carry = match &x.added.carry {
        Some(name) => x.fnc(name)?,
        None => "{ 0 }".to_string(),
    };
    out.tail = format!(
        ",\n  bs_{p}_targets, {}u, (u32)offsetof(struct {run_c}, ts), {carry}",
        targets.len()
    );
    Ok(out)
}
