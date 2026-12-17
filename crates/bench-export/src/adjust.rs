//! The places a person adjusts while a run plays: each live `to:` Control's target (the live `to:` Controls
//! design, project/2026-12-16-live-to-controls-design.md), and the functions of the lowered program that write
//! one into the builder and carry `keep` and `persist` across a new `init`. Both are Bench IR, lowered with the
//! hooks, so copy-on-write and reference counts are the lowering's.

use bench_check::{Checked, DeclInfo, DeclRef, TyId, TyKind, UiEntryKind};
use bench_eval::Program as EvalProgram;
use bench_ir::{ExprKind, FuncBuilder, ParamMode, Place, Program as IrProgram, SrcSpan, Step, StmtKind, Ty, TypeId};
use bench_rt::Val;
use std::collections::HashMap;
use wb_run::{Language, Liveness, ParamInfo};

/// The most places a Program may have: each takes 16 bytes of the run object.
const MAX_TARGETS: usize = 64;

/// The most params a Program may adjust: each holds one bit of the run's `padj` mask.
const MAX_PARAMS: usize = 32;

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

/// One top-level `param` a person adjusts (the live params design, project/2026-12-16-live-to-controls-design.md
/// §3): the record logs it as a `param` entry under its `let`'s name, as wb-run applies one.
#[derive(Clone, Debug)]
pub(crate) struct ParamAdjust {
    /// The name the record logs it under: the `let`'s name.
    pub name: String,
    /// The `to:` Control that names the function when one targets the param; else `None`, and the
    /// function is `<p>_adjust_<name>`.
    pub control: Option<String>,
    /// Its place in the param table: the position of its `let` in `ck.const_order` (a `ParamId`).
    pub id: usize,
    pub int: bool,
    pub range: Option<(f64, f64)>,
    pub unit: Option<String>,
    /// The build-time value: what the record's `params` starts the run at.
    pub build: f64,
}

/// A Program's adjustable places, and the Controls with `to:` that have none, each with why.
#[derive(Clone, Debug, Default)]
pub(crate) struct Targets {
    pub live: Vec<Target>,
    pub params: Vec<ParamAdjust>,
    /// Every top-level param's build value as the JSON object wb-run's record writes under `params`
    /// (adjustable or not: a replay lists them all). Empty when no param is adjustable.
    pub record_params: String,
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

/// Whether `address` is the place of a top-level param — the builder's field that holds a reference
/// to it, with or without its `.value` — and the param's `ParamId` when it is. A `to:` Control over
/// such a place adjusts the param itself (the record logs a `param` entry), not the builder's copy.
fn param_place(ck: &Checked, p: &Val, lang: &Language, address: &str) -> Option<usize> {
    let segs = segments(address);
    let name = match segs.as_slice() {
        [Seg::Field(name)] => *name,
        [Seg::Field(name), Seg::Field("value")] => *name,
        _ => return None,
    };
    let Val::Record(b) = p else {
        return None;
    };
    let DeclInfo::Record { fields } = ck.decl(lang.info.root)? else {
        return None;
    };
    let i = fields.iter().position(|f| f.name == name)?;
    match b.fields.get(i) {
        Some(Val::Param(id, _)) => Some(id.index()),
        _ => None,
    }
}

/// Whether a build-time constant reads the param's value: moving it would build the Program again
/// (wb-run's `param_tried`), which no C run can follow. Decided by what the build did, not by values:
/// the evaluator notes each read of a param's value made while a constant was computed (through the
/// functions it called, and the records and references it held; `Program::param_reads`), and a
/// computation that never read a param is the same whatever the param is, so no sampling of values
/// can miss one (two params read together, a read between the range's ends). A constant that reads
/// it only through another constant, a helper or a record field has read it all the same. A param's
/// own `let` is not a constant here, as in wb-run.
pub(crate) fn read_by_a_constant(eval: &EvalProgram<'_>, lang: &Language, info: &ParamInfo) -> bool {
    reads_in(&eval.param_reads(), lang, info)
}

fn reads_in(reads: &[(DeclRef, DeclRef)], lang: &Language, info: &ParamInfo) -> bool {
    reads
        .iter()
        .any(|(constant, param)| *param == info.decl && !lang.params.iter().any(|p| p.decl == *constant))
}

fn rebuilds(lang: &Language, reads: &[(DeclRef, DeclRef)], info: &ParamInfo) -> Option<String> {
    reads_in(reads, lang, info).then(|| {
        format!(
            "a constant the build computes reads the param `{}`, so moving it builds the Program again, which a C run cannot",
            info.name
        )
    })
}

pub(crate) fn targets(ck: &Checked, eval: &mut EvalProgram<'_>, program: &str, lang: &Language) -> Targets {
    let mut out = Targets::default();
    let root = lang.info.root;
    let Some(p) = eval.program_value(program).cloned() else {
        return out;
    };
    // the top-level params, each with the build values the record starts at; one a build-time constant
    // reads, or past the cap, is left out with why
    let mut params: Vec<ParamAdjust> = Vec::new();
    let mut left_out: HashMap<usize, String> = HashMap::new();
    // a param is adjustable only on a Program with a `step`: the adjust wakes the step, which reads the
    // new value. A Program with no `step` has no instant to take it, so its params are left out with why.
    let stepless = lang.step.is_none();
    let reads = eval.param_reads();
    for info in &lang.params {
        let Some(pos) = ck.const_order.iter().position(|d| *d == info.decl) else {
            continue;
        };
        // only the `let` that IS the param has a place in the table: a made param's constant is a
        // plain record of a param type, while a `let` that reads another param holds a reference to
        // that one (`Val::Param`) and has no place of its own. `ParamId` is the position in
        // `const_order` (bench-ir's `lower_const_inits`, compose's `slots_of`).
        let made = match eval.constant_value(info.decl) {
            Some(Val::Record(r)) => match r.fields.first() {
                Some(Val::F64(x)) => Some((pos, *x)),
                Some(Val::Int(i)) => Some((pos, *i as f64)),
                _ => None,
            },
            _ => None,
        };
        let Some((pid, build)) = made else {
            // a `let` that names another param holds a reference to it: no table slot of its own to write
            out.omitted.push((
                info.name.clone(),
                "it only names another param, so it has no place of its own: adjust that param".to_string(),
            ));
            continue;
        };
        let why = if stepless {
            "a Program with no `step` has no instant to take it".to_string()
        } else {
            match rebuilds(lang, &reads, info) {
                Some(why) => why,
                None if params.len() >= MAX_PARAMS => format!("a run adjusts at most {MAX_PARAMS} params"),
                None => {
                    params.push(ParamAdjust {
                        name: info.name.clone(),
                        control: None,
                        id: pid,
                        int: info.int,
                        range: info.range,
                        unit: info.unit.clone(),
                        build,
                    });
                    continue;
                }
            }
        };
        left_out.insert(pid, why.clone());
        out.omitted.push((info.name.clone(), why));
    }
    let names: Vec<String> = eval
        .ui_items_of(root)
        .iter()
        .filter(|i| i.entry.kind == UiEntryKind::Control)
        .map(|i| i.entry.name.clone())
        .collect();
    // the Control that names a param's function: the first `to:` over its place, by param id
    let mut routed: HashMap<usize, String> = HashMap::new();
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
        if let Some(id) = param_place(ck, &p, lang, &address) {
            match routed.entry(id) {
                std::collections::hash_map::Entry::Vacant(e) => {
                    e.insert(control.clone());
                    match params.iter_mut().find(|pa| pa.id == id) {
                        Some(pa) => pa.control = Some(control),
                        None => {
                            let why = left_out
                                .get(&id)
                                .cloned()
                                .unwrap_or_else(|| "it is a param".to_string());
                            out.omitted
                                .push((control, format!("the param it adjusts is left out: {why}")));
                        }
                    }
                }
                std::collections::hash_map::Entry::Occupied(_) => {
                    out.omitted
                        .push((control, "another Control adjusts the same place".to_string()));
                }
            }
            continue;
        }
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
    if !params.is_empty() {
        let all: std::collections::BTreeMap<String, f64> = lang
            .params
            .iter()
            .filter_map(|i| {
                let x = match eval.constant_value(i.decl)? {
                    Val::Record(r) | Val::Param(_, r) => r.fields.first()?.as_f64(),
                    v => v.as_f64(),
                };
                Some((i.name.clone(), x))
            })
            .collect();
        out.record_params = wb_base::canonical(&wb_base::Value::object(
            all.iter().map(|(n, x)| (n.as_str(), wb_base::Value::Number(*x))),
        ));
    }
    out.params = params;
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
