//! One LIR function as one C function: locals declared at the top, structured control as `goto` to labels,
//! every access through the context's linear memory at the LIR's own addresses. A function returns a
//! struct of its status and results (`R_sid`), so a status function's trap is `return (R){ .s = 2 }`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use bench_lir::lir::*;
use bench_lir::run_block as rb;
use bench_rt::TrapKind;

use crate::error::EmitError;
use crate::scalar;
use crate::unit::{Budgets, Unit};

type R<T> = Result<T, EmitError>;

fn invalid<T>(what: impl Into<String>) -> R<T> {
    Err(EmitError::Invalid(what.into()))
}

/// What the emitter writes for each of bench-math's imports: the C name and the arity.
pub fn math_import(name: &str) -> Option<(&'static str, usize)> {
    Some(match name {
        "sin" => ("bm_sin", 1),
        "cos" => ("bm_cos", 1),
        "tan" => ("bm_tan", 1),
        "asin" => ("bm_asin", 1),
        "acos" => ("bm_acos", 1),
        "cbrt" => ("bm_cbrt", 1),
        "exp" => ("bm_exp", 1),
        "log" => ("bm_log", 1),
        "sign" => ("bm_sign", 1),
        "roundHalfUp" => ("bm_round_half_up", 1),
        "roundHalfAway" => ("bm_round_half_away", 1),
        "roundHalfEven" => ("bm_round_half_even", 1),
        "atan2" => ("bm_atan2", 2),
        "pow" => ("bm_pow", 2),
        "hypot" => ("bm_hypot", 2),
        "fmod" => ("bm_fmod", 2),
        "hypot3" => ("bm_hypot3", 3),
        _ => return None,
    })
}

/// The name of function `id` in C: its number, then its LIR name made into an identifier.
pub fn c_name(id: u32, name: &str) -> String {
    let mut s = format!("f{id}_");
    for c in name.chars().take(40) {
        s.push(if c.is_ascii_alphanumeric() { c } else { '_' });
    }
    s
}

/// A comment's text with nothing that ends it.
pub fn safe_comment(s: &str) -> String {
    s.replace("*/", "* /").replace("/*", "/ *").replace(['\n', '\r'], " ")
}

fn walk(f: &Func, b: BlockId, labels: &mut BTreeMap<u32, bool>, used: &mut BTreeSet<u32>, depth: usize) -> R<()> {
    if depth > MAX_NEST {
        return invalid(format!("{}: control nested past MAX_NEST", f.name));
    }
    let Some(stmts) = f.block(b) else {
        return invalid(format!("{}: no block b{}", f.name, b.0));
    };
    for s in stmts {
        match s {
            Stmt::Block { label, body } => {
                labels.insert(label.0, false);
                walk(f, *body, labels, used, depth + 1)?;
            }
            Stmt::Loop { label, body } => {
                labels.insert(label.0, true);
                walk(f, *body, labels, used, depth + 1)?;
            }
            Stmt::If { then, els, .. } => {
                walk(f, *then, labels, used, depth + 1)?;
                if let Some(e) = els {
                    walk(f, *e, labels, used, depth + 1)?;
                }
            }
            Stmt::Br(l) | Stmt::BrIf { label: l, .. } => {
                used.insert(l.0);
            }
            Stmt::BrTable {
                labels: ls, default, ..
            } => {
                used.extend(ls.iter().map(|l| l.0));
                used.insert(default.0);
            }
            _ => {}
        }
    }
    Ok(())
}

pub struct FnCx<'u, 'a> {
    u: &'u mut Unit<'a>,
    f: &'a Func,
    /// This function's result type, `void` when it has neither status nor results.
    rt: String,
    labels: BTreeMap<u32, bool>,
    used: BTreeSet<u32>,
    reads: BTreeSet<u32>,
    out: String,
}

/// Writes function `id` (its prototype, then its body) into `unit`'s function text.
pub fn emit_func(u: &mut Unit<'_>, id: u32) -> R<()> {
    let f = &u.lir.funcs[id as usize];
    let rt = u.rtype(f.status, &f.results);
    let mut labels = BTreeMap::new();
    let mut used = BTreeSet::new();
    walk(f, f.body, &mut labels, &mut used, 0)?;
    let mut fc = FnCx {
        u,
        f,
        rt,
        labels,
        used,
        reads: BTreeSet::new(),
        out: String::new(),
    };
    fc.block(f.body, 0)?;
    let body = std::mem::take(&mut fc.out);
    let sig = fc.signature(id);
    let mut text = String::new();
    let _ = writeln!(text, "/* f{id} {} */", safe_comment(&f.name));
    let _ = writeln!(text, "{sig} {{");
    text.push_str("  (void)x;\n");
    for (k, t) in f.locals.iter().enumerate().skip(f.params as usize) {
        let z = if matches!(t, ScalarTy::F32 | ScalarTy::F64) {
            "0.0"
        } else {
            "0"
        };
        let _ = writeln!(text, "  {} l{k} = {z};", scalar::cty(*t));
    }
    // A local nothing reads (a dead parameter, a result nobody uses) is still declared: say so, so the
    // compiler's unused warnings stay about the emitter and not about the program.
    for k in 0..f.locals.len() as u32 {
        if !fc.reads.contains(&k) {
            let _ = writeln!(text, "  (void)l{k};");
        }
    }
    let _ = writeln!(text, "  bench_push(x, {}u);", f.locals.len());
    text.push_str(&body);
    // falling off the end: a status function returns 0; one with results cannot, so that is an internal error
    if !ends_in_exit(f) {
        if f.status {
            let _ = writeln!(text, "  bench_pop(x, {}u);", f.locals.len());
            let _ = writeln!(text, "  return ({}){{ .s = 0 }};", fc.rt);
        } else if f.results.is_empty() {
            let _ = writeln!(text, "  bench_pop(x, {}u);", f.locals.len());
        } else {
            let _ = writeln!(
                text,
                "  bench_die(x, \"{} ends without a return\");",
                safe_comment(&f.name).replace('"', "'")
            );
        }
    }
    text.push_str("}\n\n");
    let proto = format!("{sig};\n");
    fc.u.add_function(proto, text);
    Ok(())
}

/// Whether the body's last statement leaves the function, so nothing falls off its end.
fn ends_in_exit(f: &Func) -> bool {
    matches!(
        f.block(f.body).and_then(|b| b.last()),
        Some(Stmt::Return(_) | Stmt::Fail(_))
    )
}

impl FnCx<'_, '_> {
    fn signature(&self, id: u32) -> String {
        let params: String = self
            .f
            .locals
            .iter()
            .take(self.f.params as usize)
            .enumerate()
            .map(|(k, t)| format!(", {} l{k}", scalar::cty(*t)))
            .collect();
        format!("BFUNC {} {}(Cx *x{params})", self.rt, c_name(id, &self.f.name))
    }

    fn line(&mut self, depth: usize, s: &str) {
        for _ in 0..=depth {
            self.out.push_str("  ");
        }
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn local(&self, l: LocalId) -> R<u32> {
        if (l.0 as usize) < self.f.locals.len() {
            Ok(l.0)
        } else {
            invalid(format!("{}: no local l{}", self.f.name, l.0))
        }
    }

    /// An operand's C text; a local named here is read.
    fn opnd(&mut self, o: &Operand) -> R<String> {
        match o {
            Operand::Local(l) => {
                let k = self.local(*l)?;
                self.reads.insert(k);
                Ok(format!("l{k}"))
            }
            Operand::Const(c) => Ok(scalar::konst(*c)),
        }
    }

    fn label_name(&self, l: Label) -> String {
        if self.labels.get(&l.0).copied().unwrap_or(false) {
            format!("Ll{}", l.0)
        } else {
            format!("Lb{}", l.0)
        }
    }

    fn trap_return(&self) -> String {
        format!("return ({}){{ .s = 2 }};", self.rt)
    }

    /// `/* s3 steps in main @0:12..20 (line 4) */`, so a reader can find the Bench behind a trap.
    fn site_note(&self, site: SiteId) -> String {
        let Some(s) = self.u.lir.sites.get(site.0 as usize) else {
            return String::new();
        };
        let kinds: Vec<&str> = s.kinds.iter().map(|k| k.code()).collect();
        let line = self
            .u
            .opts
            .line_of
            .and_then(|f| f(s.at.file.0, s.at.range.start))
            .map(|l| format!(" line {l}"))
            .unwrap_or_default();
        safe_comment(&format!(
            "s{} {} in {} {}{line}",
            site.0,
            kinds.join(","),
            s.function,
            s.at
        ))
    }

    /// A trap: write the record, return status 2.
    fn trap(&self, code: u32, site: SiteId) -> String {
        format!("{{ rb_trap(x, {code}u, {}u); {} }}", site.0, self.trap_return())
    }

    fn block(&mut self, b: BlockId, depth: usize) -> R<()> {
        let f = self.f;
        let Some(stmts) = f.block(b) else {
            return invalid(format!("{}: no block b{}", f.name, b.0));
        };
        for s in stmts {
            self.stmt(s, depth)?;
        }
        Ok(())
    }

    fn stmt(&mut self, s: &Stmt, d: usize) -> R<()> {
        let traps = matches!(
            s,
            Stmt::Tick(_)
                | Stmt::Enter(_)
                | Stmt::Charge { .. }
                | Stmt::Reserve { .. }
                | Stmt::Settle(_)
                | Stmt::TrapIf { .. }
                | Stmt::Fail(_)
        );
        if traps && !self.f.status {
            return invalid(format!(
                "{}: a statement that can trap or fail in a function without status",
                self.f.name
            ));
        }
        match s {
            Stmt::Set { dst, op } => {
                let k = self.local(*dst)?;
                // a move of a local onto itself writes nothing and reads nothing
                if *op != Op::Move(Operand::Local(*dst)) {
                    let rhs = self.op(op)?;
                    self.line(d, &format!("l{k} = {rhs};"));
                }
            }
            Stmt::Store {
                mem,
                addr,
                offset,
                value,
            } => {
                let a = self.opnd(addr)?;
                let v = self.opnd(value)?;
                self.line(d, &scalar::store(*mem, &scalar::address(&a, *offset), &v));
            }
            Stmt::Copy { dst, src, len } => {
                let (dst, src, len) = (self.opnd(dst)?, self.opnd(src)?, self.opnd(len)?);
                self.line(d, &format!("mem_copy(x, {dst}, {src}, {len});"));
            }
            Stmt::Fill { dst, byte, len } => {
                let (dst, byte, len) = (self.opnd(dst)?, self.opnd(byte)?, self.opnd(len)?);
                self.line(d, &format!("mem_fill(x, {dst}, {byte}, {len});"));
            }
            Stmt::Call { dsts, callee, args } => self.call(dsts, *callee, args, d)?,
            Stmt::Block { label, body } => {
                self.line(d, "{");
                self.block(*body, d + 1)?;
                self.line(d, "}");
                if self.used.contains(&label.0) {
                    let n = self.label_name(*label);
                    self.line(d, &format!("{n}: ;"));
                }
            }
            Stmt::Loop { label, body } => {
                if self.used.contains(&label.0) {
                    let n = self.label_name(*label);
                    self.line(d, &format!("{n}: ;"));
                }
                self.line(d, "{");
                self.block(*body, d + 1)?;
                self.line(d, "}");
            }
            Stmt::If { cond, then, els } => {
                let c = self.opnd(cond)?;
                self.line(d, &format!("if ({c}) {{"));
                self.block(*then, d + 1)?;
                if let Some(e) = els {
                    self.line(d, "} else {");
                    self.block(*e, d + 1)?;
                }
                self.line(d, "}");
            }
            Stmt::Br(l) => {
                let n = self.label_name(*l);
                self.line(d, &format!("goto {n};"));
            }
            Stmt::BrIf { cond, label } => {
                let n = self.label_name(*label);
                let c = self.opnd(cond)?;
                self.line(d, &format!("if ({c}) goto {n};"));
            }
            Stmt::BrTable { index, labels, default } => {
                let i = self.opnd(index)?;
                self.line(d, &format!("switch ({i}) {{"));
                for (k, l) in labels.iter().enumerate() {
                    let n = self.label_name(*l);
                    self.line(d + 1, &format!("case {k}u: goto {n};"));
                }
                let n = self.label_name(*default);
                self.line(d + 1, &format!("default: goto {n};"));
                self.line(d, "}");
            }
            Stmt::Return(vals) => {
                let r = self.ret(0, vals)?;
                self.line(d, &r);
            }
            Stmt::Fail(vals) => {
                let r = self.ret(1, vals)?;
                self.line(d, &r);
            }
            Stmt::Tick(site) => {
                // bench-wasm's tick also beats (`bench_rt::beat`) every BEAT_STEPS: a C build's parent stops a
                // runaway by killing the process, so there is no heartbeat to call. A stripped build leaves
                // the steps accounting out: no code at all.
                if self.u.opts.budgets == Budgets::Keep {
                    let note = self.site_note(*site);
                    let t = self.trap(rb::trap_code(TrapKind::Steps), *site);
                    self.line(d, &format!("{{ /* tick {note} */"));
                    self.line(d + 1, "u64 left = rb_get64(x, RB_STEPS_LEFT);");
                    self.line(d + 1, "rb_set64(x, RB_STEPS_LEFT, left - 1);");
                    self.line(d + 1, &format!("if (left == 0) {t}"));
                    self.line(d, "}");
                }
            }
            Stmt::Enter(site) => {
                let note = self.site_note(*site);
                self.line(d, &format!("{{ /* enter {note} */"));
                self.line(d + 1, &format!("x->last_enter = {}u;", u64::from(site.0) + 1));
                self.line(d + 1, "u32 depth = rb_get32(x, RB_DEPTH);");
                if self.u.opts.budgets == Budgets::Keep {
                    let t = self.trap(rb::trap_code(TrapKind::Depth), *site);
                    self.line(d + 1, &format!("if ((u64)depth + 1 > rb_get32(x, RB_DEPTH_LIMIT)) {t}"));
                }
                // A stripped build keeps the depth count and the site the frame ceiling traps at, and
                // leaves the depth budget out: the ceiling (`bench_push` at every entry) is its only
                // depth limit, and recursion past the stack is memory unsafety, not a budget.
                self.line(d + 1, "rb_set32(x, RB_DEPTH, depth + 1);");
                self.line(
                    d + 1,
                    "if (rb_get32(x, RB_PEAK) < depth + 1) rb_set32(x, RB_PEAK, depth + 1);",
                );
                self.line(d, "}");
            }
            Stmt::Leave => {
                self.line(d, "{");
                self.line(d + 1, "u32 depth = rb_get32(x, RB_DEPTH);");
                self.line(d + 1, "if (depth == 0) bench_die(x, \"leave below depth 0\");");
                self.line(d + 1, "rb_set32(x, RB_DEPTH, depth - 1);");
                self.line(d, "}");
            }
            // A stripped build leaves the cells accounting out: `Charge`, `Reserve`, `Hold` and
            // `Settle` emit no code, and with them the runtime's charge helpers.
            Stmt::Charge { n, site } => {
                if self.u.opts.budgets == Budgets::Keep {
                    let n = self.opnd(n)?;
                    let tr = self.trap_return();
                    let note = self.site_note(*site);
                    self.line(
                        d,
                        &format!("if (rb_charge(x, (u64){n}, {}u)) {tr} /* charge {note} */", site.0),
                    );
                }
            }
            Stmt::Reserve { n, site } => {
                if self.u.opts.budgets == Budgets::Keep {
                    let n = self.opnd(n)?;
                    let tr = self.trap_return();
                    let note = self.site_note(*site);
                    self.line(
                        d,
                        &format!("if (rb_reserve(x, (u64){n}, {}u)) {tr} /* reserve {note} */", site.0),
                    );
                }
            }
            Stmt::Hold => {
                if self.u.opts.budgets == Budgets::Keep {
                    self.line(d, "rb_set32(x, RB_HELD, 0u);");
                }
            }
            Stmt::Site(site) => {
                let note = self.site_note(*site);
                let at = site.0.wrapping_add(1);
                self.line(d, &format!("rb_set32(x, RB_ALLOC_SITE, {at}u); /* site {note} */"));
            }
            Stmt::Halt => self.line(d, "bench_halt(x);"),
            Stmt::Settle(site) => {
                if self.u.opts.budgets == Budgets::Keep {
                    let tr = self.trap_return();
                    let note = self.site_note(*site);
                    self.line(d, &format!("if (rb_settle(x, {}u)) {tr} /* settle {note} */", site.0));
                }
            }
            Stmt::TrapIf { cond, kind, site } => {
                let c = self.opnd(cond)?;
                let t = self.trap(rb::trap_code(*kind), *site);
                let note = self.site_note(*site);
                self.line(d, &format!("if ({c}) {t} /* {note} */"));
            }
            Stmt::Alloc { dst, size } => {
                let Some(rt) = self.u.lir.runtime.as_ref() else {
                    return invalid("a heap statement with no prelude");
                };
                let alloc = rt.alloc;
                let n = self.opnd(size)?;
                let k = self.local(*dst)?;
                let call = self.u.callee_name(alloc)?;
                self.line(d, &format!("l{k} = {call}(x, {n}).r0;"));
            }
            Stmt::Dup(v) => {
                let Some(rt) = self.u.lir.runtime.as_ref() else {
                    return invalid("a heap statement with no prelude");
                };
                let dup = rt.dup;
                let v = self.opnd(v)?;
                let call = self.u.callee_name(dup)?;
                self.line(d, &format!("{call}(x, {v});"));
            }
            Stmt::Drop { value, heap } => {
                let Some(rt) = self.u.lir.runtime.as_ref() else {
                    return invalid("a heap statement with no prelude");
                };
                let drop = rt.drop;
                let v = self.opnd(value)?;
                let call = self.u.callee_name(drop)?;
                self.line(d, &format!("{call}(x, {v}, {}u);", heap.0));
            }
            Stmt::Unique { dst, value, heap } => {
                let Some(rt) = self.u.lir.runtime.as_ref() else {
                    return invalid("a heap statement with no prelude");
                };
                let Some(unique) = rt.unique.get(heap.0 as usize).copied() else {
                    return invalid(format!("no heap h{}", heap.0));
                };
                let v = self.opnd(value)?;
                let k = self.local(*dst)?;
                let call = self.u.callee_name(unique)?;
                self.line(d, &format!("l{k} = {call}(x, {v}).r0;"));
            }
        }
        Ok(())
    }

    fn op(&mut self, op: &Op) -> R<String> {
        Ok(match op {
            Op::Move(a) => self.opnd(a)?,
            Op::Un(k, t, a) => {
                let a = self.opnd(a)?;
                scalar::un(*k, *t, &a)?
            }
            Op::Bin(k, t, a, b) => {
                let (a, b) = (self.opnd(a)?, self.opnd(b)?);
                scalar::bin(*k, *t, &a, &b)?
            }
            Op::Convert { from, to, signed, a } => {
                let a = self.opnd(a)?;
                scalar::convert(*from, *to, *signed, &a)?
            }
            Op::Reinterpret { from, a } => {
                let a = self.opnd(a)?;
                scalar::reinterpret(*from, &a)
            }
            Op::Select { cond, a, b } => {
                let (c, a, b) = (self.opnd(cond)?, self.opnd(a)?, self.opnd(b)?);
                format!("({c} ? {a} : {b})")
            }
            Op::Load { mem, addr, offset } => {
                let a = self.opnd(addr)?;
                scalar::load(*mem, &scalar::address(&a, *offset))
            }
            Op::RunBlock => "RB_AT".to_string(),
        })
    }

    fn ret(&mut self, status: u32, vals: &[Operand]) -> R<String> {
        if vals.len() != self.f.results.len() {
            return invalid(format!("{}: a return of {} values", self.f.name, vals.len()));
        }
        let pop = format!("bench_pop(x, {}u);", self.f.locals.len());
        if self.rt == "void" {
            return Ok(format!("{{ {pop} return; }}"));
        }
        let mut parts: Vec<String> = Vec::new();
        if self.f.status {
            parts.push(status.to_string());
        }
        for v in vals {
            parts.push(self.opnd(v)?);
        }
        Ok(format!("{{ {pop} return ({}){{ {} }}; }}", self.rt, parts.join(", ")))
    }

    fn call(&mut self, dsts: &[LocalId], callee: Callee, args: &[Operand], d: usize) -> R<()> {
        let mut argv = String::new();
        for a in args {
            let _ = write!(argv, ", {}", self.opnd(a)?);
        }
        let dsts = dsts.iter().map(|l| self.local(*l)).collect::<R<Vec<_>>>()?;
        match callee {
            Callee::Func(id) => {
                let lir = self.u.lir;
                let Some(c) = lir.func(id) else {
                    return invalid(format!("{}: a call of a missing function f{}", self.f.name, id.0));
                };
                if usize::from(c.status) + c.results.len() != dsts.len() || args.len() != c.params as usize {
                    return invalid(format!("{}: a call of {} with the wrong arity", self.f.name, c.name));
                }
                if c.status && !self.f.status {
                    return invalid(format!("{}: a status call in a function without status", self.f.name));
                }
                let ct = self.u.rtype(c.status, &c.results);
                let name = self.u.callee_name(id)?;
                if ct == "void" {
                    self.line(d, &format!("{name}(x{argv});"));
                } else if !c.status && c.results.len() == 1 {
                    self.line(d, &format!("l{} = {name}(x{argv}).r0;", dsts[0]));
                } else {
                    let tr = self.trap_return();
                    self.line(d, "{");
                    self.line(d + 1, &format!("{ct} t = {name}(x{argv});"));
                    if c.status {
                        self.line(d + 1, &format!("if (t.s == 2) {tr}"));
                        self.line(d + 1, &format!("l{} = t.s;", dsts[0]));
                    }
                    for (i, dst) in dsts[usize::from(c.status)..].iter().enumerate() {
                        self.line(d + 1, &format!("l{dst} = t.r{i};"));
                    }
                    self.line(d, "}");
                }
            }
            Callee::Import(id) => {
                let lir = self.u.lir;
                let Some(imp) = lir.imports.get(id.0 as usize) else {
                    return invalid(format!("{}: a call of a missing import i{}", self.f.name, id.0));
                };
                if imp.name == RT_CHUNK_NAME && dsts.len() == 1 && args.len() == 1 {
                    self.line(d, &format!("l{} = bench_chunk(x{argv});", dsts[0]));
                } else if let Some((sym, arity, results)) = platform_import(&imp.name) {
                    if args.len() != arity || dsts.len() != results {
                        return invalid(format!("{}: import {} with the wrong shape", self.f.name, imp.name));
                    }
                    self.u.use_platform(sym);
                    let call = format!("rb_{}(x{argv});", &sym["bench_".len()..]);
                    match dsts.first() {
                        Some(dst) => self.line(d, &format!("l{dst} = {call}")),
                        None => self.line(d, &call),
                    }
                } else if let Some((sym, arity)) = math_import(&imp.name) {
                    if args.len() != arity || dsts.len() != 1 {
                        return invalid(format!("{}: import {} with the wrong shape", self.f.name, imp.name));
                    }
                    self.u.use_math(sym, arity);
                    let argv = argv.trim_start_matches(", ");
                    self.line(d, &format!("l{} = {sym}({argv});", dsts[0]));
                } else {
                    return Err(EmitError::Import {
                        module: imp.module.clone(),
                        name: imp.name.clone(),
                    });
                }
            }
        }
        Ok(())
    }
}

/// The runtime's chunk import.
pub const RT_CHUNK_NAME: &str = "rt_chunk";

/// A platform function of the host's: its C name, arguments and results.
pub fn platform_import(name: &str) -> Option<(&'static str, usize, usize)> {
    match name {
        RT_BLOB_SIZE => Some(("bench_blob_size", 2, 1)),
        RT_BLOB_COPY => Some(("bench_blob_copy", 5, 0)),
        _ => None,
    }
}
