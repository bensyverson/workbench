//! The places a person adjusts while a run plays: each live `to:` Control's target (the live `to:` Controls
//! design, project/2026-12-16-live-to-controls-design.md), and the functions of the lowered program that write
//! one into the builder and carry `keep` and `persist` across a new `init`. Both are Bench IR, lowered with the
//! hooks, so copy-on-write and reference counts are the lowering's.

use bench_check::{Checked, TyId, TyKind, UiEntryKind};
use bench_eval::Program as EvalProgram;
use bench_ir::{ExprKind, FuncBuilder, ParamMode, Place, Program as IrProgram, SrcSpan, Step, StmtKind, Ty, TypeId};
use wb_run::{Language, Liveness};

/// The most places a Program may have: each takes 16 bytes of the run object.
const MAX_TARGETS: usize = 64;

/// One place a person adjusts.
#[derive(Clone, Debug)]
pub(crate) struct Target {
    /// The first Control that names it: the function is `<p>_adjust_<control>`.
    pub control: String,
    /// As the record names it: the path without the Program's name.
    pub address: String,
    pub ty: TyId,
    pub unit: Option<String>,
}

/// A Program's adjustable places, and the Controls with `to:` that have none, each with why.
#[derive(Clone, Debug, Default)]
pub(crate) struct Targets {
    pub live: Vec<Target>,
    pub omitted: Vec<(String, String)>,
}

/// Whether the C run has a plain argument for a value of `ty`; else what it is.
fn no_argument(ck: &Checked, ty: TyId) -> Option<&'static str> {
    let strip = |mut t: TyId| {
        while let TyKind::Range { base, .. } = ck.types.kind(t) {
            t = *base;
        }
        t
    };
    let plain = |t: TyId| {
        matches!(
            ck.types.kind(t),
            TyKind::Int(_) | TyKind::Float(_) | TyKind::Bool | TyKind::Enum(_) | TyKind::Vec(_) | TyKind::VecF(_)
        )
    };
    let t = strip(ty);
    let ok = match ck.types.kind(t) {
        TyKind::String => true,
        TyKind::Optional(inner) => plain(strip(*inner)),
        _ => plain(t),
    };
    (!ok).then_some("its value has no adjust function in C yet (a list, a record or a name)")
}

pub(crate) fn targets(ck: &Checked, eval: &mut EvalProgram<'_>, program: &str, lang: &Language) -> Targets {
    let mut out = Targets::default();
    let root = lang.info.root;
    let Some(p) = eval.program_value(program).cloned() else {
        return out;
    };
    let names: Vec<String> = eval
        .ui_items_of(root)
        .iter()
        .filter(|i| i.entry.kind == UiEntryKind::Control)
        .map(|i| i.entry.name.clone())
        .collect();
    for control in names {
        // a `to:` that does not read over this Program is no Control of it
        let Ok(Some(decl)) = eval.control_decl_for(&control, program) else {
            continue;
        };
        let Some(target) = &decl.target else {
            continue;
        };
        let address = target
            .address
            .strip_prefix(program)
            .and_then(|a| a.strip_prefix('.'))
            .unwrap_or(&target.address)
            .to_string();
        if out.live.iter().any(|t| t.address == address) {
            out.omitted
                .push((control, "another Control adjusts the same place".to_string()));
            continue;
        }
        let why = match wb_run::target_liveness(ck, eval, program, lang.has_clock, &p, &address) {
            Liveness::NotLive(why) => Some(why.why()),
            Liveness::Live => no_argument(ck, target.ty)
                .map(str::to_string)
                .or_else(|| (out.live.len() >= MAX_TARGETS).then(|| format!("a run adjusts at most {MAX_TARGETS}"))),
        };
        match why {
            Some(why) => out.omitted.push((control, why)),
            None => {
                let unit = wb_ui::controls::Control::read(ck, &decl).and_then(|c| c.unit);
                out.live.push(Target {
                    control,
                    address,
                    ty: target.ty,
                    unit,
                });
            }
        }
    }
    out
}

/// The state's `keep` and `persist` fields, which a new `init` takes from the old state.
pub(crate) fn carried(lang: &Language) -> Vec<usize> {
    lang.keep.iter().chain(&lang.kept).map(|f| f.index).collect()
}

/// One step of a path address: a field, or what a `[…]` holds.
pub(crate) enum Seg<'a> {
    Field(&'a str),
    Key(&'a str),
}

pub(crate) fn segments(address: &str) -> Vec<Seg<'_>> {
    let mut out = Vec::new();
    for part in address.split('.') {
        let mut rest = part.split('[');
        if let Some(name) = rest.next().filter(|n| !n.is_empty()) {
            out.push(Seg::Field(name));
        }
        out.extend(rest.map(|k| Seg::Key(k.trim_end_matches(']'))));
    }
    out
}

/// What the lowering of a Program's hooks was given beside them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Added {
    /// Each live target's writer, `(p, v) -> p`, by entry name, and the type of `v`.
    pub writers: Vec<(String, TypeId)>,
    /// `(new, old) -> new` with the `keep` and `persist` fields of `old`, when the state has any.
    pub carry: Option<String>,
}

impl Added {
    /// The entries to lower: the hooks, then what was added.
    pub fn entries<'a>(&'a self, hooks: &[&'a str]) -> Vec<&'a str> {
        let mut all = hooks.to_vec();
        all.extend(self.writers.iter().map(|(n, _)| n.as_str()));
        all.extend(self.carry.as_deref());
        all
    }
}

fn entry(ir: &mut IrProgram, name: &str, f: bench_ir::Function) {
    let id = bench_ir::FuncId(ir.funcs.len() as u32);
    ir.funcs.push(f);
    // the lists beside `entries` are by position, and a shorter one says nothing of the rest
    ir.entry_files.resize(ir.entries.len(), 0);
    ir.entry_spans.resize(ir.entries.len(), SrcSpan::new(0, 0, 0));
    ir.entry_defaults.resize(ir.entries.len(), Vec::new());
    ir.entries.push((name.to_string(), id));
    ir.entry_files.push(0);
    ir.entry_spans.push(SrcSpan::new(0, 0, 0));
    ir.entry_defaults.push(Vec::new());
}

/// Adds to `ir`, lowered from a Program's hooks, the writer of each of `targets` and, when a demand Program's
/// `init` runs again, the carrying of `carried` (the state's field indices).
pub(crate) fn add(ir: &mut IrProgram, targets: &[Target], carried: &[usize]) -> Result<Added, String> {
    let mut added = Added::default();
    if targets.is_empty() {
        return Ok(added);
    }
    let init = ir
        .entries
        .iter()
        .find(|(n, _)| n == "init")
        .map(|(_, f)| *f)
        .ok_or("the Program has no init")?;
    let f = &ir.funcs[init.index()];
    let p_ty = f
        .params
        .first()
        .and_then(|p| f.local(p.local))
        .map(|l| l.ty)
        .ok_or("init does not take the Program")?;
    let state_ty = f.result;
    let span = SrcSpan::new(0, 0, 0);
    let int = ir.types.int(bench_ir::IntTy::I32);
    let text = ir.types.str_();
    for (i, t) in targets.iter().enumerate() {
        // walk the address over the builder's types
        let mut ty = p_ty;
        let mut path = Vec::new();
        let mut keys = Vec::new();
        for seg in segments(&t.address) {
            let lost = || format!("`{}` is no place of the lowered builder", t.address);
            match (seg, ir.types.get(ty)) {
                (Seg::Field(name), Some(Ty::Record { fields, .. })) => {
                    let at = fields.iter().position(|f| f.name == name).ok_or_else(lost)?;
                    path.push((Step::Field(at as u32), None));
                    ty = fields[at].ty;
                }
                (Seg::Key(k), Some(Ty::List { elem, .. })) => {
                    let k: i64 = k.parse().map_err(|_| lost())?;
                    path.push((Step::Index(bench_ir::LocalId(0)), Some(keys.len())));
                    keys.push((int, bench_ir::Value::Int(k)));
                    ty = *elem;
                }
                (Seg::Key(k), Some(Ty::Map { val, .. })) => {
                    path.push((Step::Entry(bench_ir::LocalId(0)), Some(keys.len())));
                    keys.push((text, bench_ir::Value::Str(k.to_string())));
                    ty = *val;
                }
                _ => return Err(lost()),
            }
        }
        let name = format!("wbadjust{i}");
        let mut b = FuncBuilder::new(&name, p_ty, span);
        b.counted(false);
        let p = b.param("p", p_ty, ParamMode::Value);
        let v = b.param("v", ty, ParamMode::Value);
        let q = b.local("q", p_ty);
        let mut stmts = Vec::new();
        let from = b.expr(p_ty, ExprKind::Local(p));
        stmts.push(b.stmt(StmtKind::Let(q, from)));
        let mut locals = Vec::new();
        for (kt, k) in keys {
            let l = b.local("k", kt);
            let lit = b.expr(kt, ExprKind::Lit(k));
            stmts.push(b.stmt(StmtKind::Let(l, lit)));
            locals.push(l);
        }
        let mut place = Place::local(q);
        for (step, key) in path {
            place = place.with(match (step, key) {
                (Step::Index(_), Some(n)) => Step::Index(locals[n]),
                (Step::Entry(_), Some(n)) => Step::Entry(locals[n]),
                (s, _) => s,
            });
        }
        let value = b.expr(ty, ExprKind::Local(v));
        stmts.push(b.stmt(StmtKind::Set(place, value)));
        let out = b.expr(p_ty, ExprKind::Local(q));
        stmts.push(b.stmt(StmtKind::Return(Some(out))));
        b.body(stmts);
        entry(ir, &name, b.finish());
        added.writers.push((name, ty));
    }
    if !carried.is_empty() {
        let Some(Ty::Record { fields, .. }) = ir.types.get(state_ty) else {
            return Err("the state is not a record".to_string());
        };
        let fields: Vec<TypeId> = fields.iter().map(|f| f.ty).collect();
        let name = "wbcarry".to_string();
        let mut b = FuncBuilder::new(&name, state_ty, span);
        b.counted(false);
        let new = b.param("new", state_ty, ParamMode::Value);
        let old = b.param("old", state_ty, ParamMode::Value);
        let q = b.local("q", state_ty);
        let from = b.expr(state_ty, ExprKind::Local(new));
        let mut stmts = vec![b.stmt(StmtKind::Let(q, from))];
        for &i in carried {
            let ty = *fields.get(i).ok_or("a kept field the state has not")?;
            let was = b.expr(state_ty, ExprKind::Local(old));
            let field = b.expr(ty, ExprKind::Field(was, i as u32));
            stmts.push(b.stmt(StmtKind::Set(Place::local(q).with(Step::Field(i as u32)), field)));
        }
        let out = b.expr(state_ty, ExprKind::Local(q));
        stmts.push(b.stmt(StmtKind::Return(Some(out))));
        b.body(stmts);
        entry(ir, &name, b.finish());
        added.carry = Some(name);
    }
    Ok(added)
}
