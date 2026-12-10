//! LIR to C11: each LIR function one C function, locals declared at the top, structured control as
//! `goto` to labels, every memory access through the linear memory `M` at the LIR's own addresses.
//! Only what the FM voice and the optics port use is emitted; anything else is refused by name.

use bench_lir::lir::*;
use bench_lir::{region, run_block as rb};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// A form the emitter does not do, by name.
#[derive(Debug)]
pub struct Refused(pub String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "refused: {}", self.0)
    }
}

fn refuse<T>(what: impl Into<String>) -> Result<T, Refused> {
    Err(Refused(what.into()))
}

pub struct EntryInfo {
    pub name: String,
}

pub struct Emitted {
    /// The whole translation unit: constants, runtime, bench-math, the functions, the harness.
    pub c: String,
    pub entries: Vec<EntryInfo>,
    /// Bytes of C the functions (not the runtime) take.
    pub functions_bytes: usize,
}

/// The C the emitter wrote for the runtime, in order.
const RT_HEAD: &str = include_str!("../c/rt_head.c");
const RT_MAIN: &str = include_str!("../c/rt_main.c");
const BMATH: &str = include_str!("../c/bmath.c");

fn cty(t: ScalarTy) -> Result<&'static str, Refused> {
    match t {
        ScalarTy::I32 => Ok("u32"),
        ScalarTy::I64 => Ok("u64"),
        ScalarTy::F64 => Ok("double"),
        ScalarTy::F32 => refuse("f32 (no Program here uses it)"),
    }
}

fn letter(t: ScalarTy) -> char {
    match t {
        ScalarTy::I32 => 'i',
        ScalarTy::I64 => 'l',
        ScalarTy::F32 => 'f',
        ScalarTy::F64 => 'd',
    }
}

fn math_symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "sin" => "bm_sin",
        "cos" => "bm_cos",
        "exp" => "bm_exp",
        "sign" => "bm_sign",
        "hypot3" => "bm_hypot3",
        "fmod" => "fmod",
        _ => return None,
    })
}

struct Cx<'a> {
    lir: &'a Program,
    /// Result struct types made so far, by name: (status, results).
    rtypes: BTreeMap<String, (bool, Vec<ScalarTy>)>,
}

impl Cx<'_> {
    fn rtype(&mut self, status: bool, results: &[ScalarTy]) -> Result<String, Refused> {
        if !status && results.is_empty() {
            return Ok("void".into());
        }
        for r in results {
            cty(*r)?;
        }
        let name = format!(
            "R_{}{}",
            if status { "s" } else { "" },
            results.iter().map(|t| letter(*t)).collect::<String>()
        );
        self.rtypes.insert(name.clone(), (status, results.to_vec()));
        Ok(name)
    }

    fn rtype_decls(&self) -> String {
        let mut out = String::new();
        for (name, (status, results)) in &self.rtypes {
            let mut fields = String::new();
            if *status {
                fields.push_str("u32 s; ");
            }
            for (i, t) in results.iter().enumerate() {
                let _ = write!(fields, "{} r{i}; ", cty(*t).unwrap_or("?"));
            }
            let _ = writeln!(out, "typedef struct {{ {fields}}} {name};");
        }
        out
    }
}

fn konst(c: &Const) -> Result<String, Refused> {
    Ok(match c {
        Const::I32(v) => format!("{}u", *v as u32),
        Const::I64(v) => format!("UINT64_C({})", *v as u64),
        Const::F64(v) => format!("F64C(0x{:016x}ull)", v.to_bits()),
        Const::F32(_) => return refuse("an f32 constant"),
    })
}

fn opnd(o: &Operand) -> Result<String, Refused> {
    match o {
        Operand::Local(l) => Ok(format!("l{}", l.0)),
        Operand::Const(c) => konst(c),
    }
}

fn mem_load(m: Mem, addr: &str) -> Result<String, Refused> {
    let f = match m {
        Mem::I8S => "ld_s8",
        Mem::I8U => "ld_u8",
        Mem::I16S => "ld_s16",
        Mem::I16U => "ld_u16",
        Mem::I32 => "ld_i32",
        Mem::I64 => "ld_i64",
        Mem::F64 => "ld_f64",
        Mem::F32 => return refuse("an f32 load"),
    };
    Ok(format!("{f}({addr})"))
}

fn mem_store(m: Mem, addr: &str, v: &str) -> Result<String, Refused> {
    let f = match m {
        Mem::I8S | Mem::I8U => "st_8",
        Mem::I16S | Mem::I16U => "st_16",
        Mem::I32 => "st_i32",
        Mem::I64 => "st_i64",
        Mem::F64 => "st_f64",
        Mem::F32 => return refuse("an f32 store"),
    };
    Ok(format!("{f}({addr}, {v});"))
}

fn addr(a: &Operand, off: u32) -> Result<String, Refused> {
    let a = opnd(a)?;
    Ok(if off == 0 { a } else { format!("({a} + {off}u)") })
}

fn un_expr(k: UnKind, ty: ScalarTy, a: &str) -> Result<String, Refused> {
    use UnKind::*;
    Ok(match (k, ty) {
        (Eqz, _) => format!("(u32)({a} == 0)"),
        (Clz, ScalarTy::I32) => format!("clz32({a})"),
        (Clz, ScalarTy::I64) => format!("clz64({a})"),
        (Ctz, ScalarTy::I32) => format!("ctz32({a})"),
        (Ctz, ScalarTy::I64) => format!("ctz64({a})"),
        (Popcnt, ScalarTy::I32) => format!("(u32)__builtin_popcount({a})"),
        (Popcnt, ScalarTy::I64) => format!("(u32)__builtin_popcountll({a})"),
        (Neg, ScalarTy::F64) => format!("(-{a})"),
        (Abs, ScalarTy::F64) => format!("fabs({a})"),
        (Sqrt, ScalarTy::F64) => format!("sqrt({a})"),
        (Floor, ScalarTy::F64) => format!("floor({a})"),
        (Ceil, ScalarTy::F64) => format!("ceil({a})"),
        (Trunc, ScalarTy::F64) => format!("trunc({a})"),
        (Nearest, ScalarTy::F64) => format!("nearbyint({a})"),
        (k, t) => return refuse(format!("unary {k:?} at {}", t.name())),
    })
}

fn bin_expr(k: BinKind, ty: ScalarTy, a: &str, b: &str) -> Result<String, Refused> {
    use BinKind::*;
    let (u, s, mask, tag) = match ty {
        ScalarTy::I32 => ("u32", "i32", 31, "32"),
        ScalarTy::I64 => ("u64", "i64", 63, "64"),
        ScalarTy::F64 => {
            return Ok(match k {
                Add => format!("({a} + {b})"),
                Sub => format!("({a} - {b})"),
                Mul => format!("({a} * {b})"),
                Div => format!("({a} / {b})"),
                Min => format!("wmin({a}, {b})"),
                Max => format!("wmax({a}, {b})"),
                Copysign => format!("copysign({a}, {b})"),
                Eq => format!("(u32)({a} == {b})"),
                Ne => format!("(u32)({a} != {b})"),
                Lt => format!("(u32)({a} < {b})"),
                Gt => format!("(u32)({a} > {b})"),
                Le => format!("(u32)({a} <= {b})"),
                Ge => format!("(u32)({a} >= {b})"),
                k => return refuse(format!("binary {k:?} at f64")),
            });
        }
        ScalarTy::F32 => return refuse("an f32 operation"),
    };
    Ok(match k {
        Add => format!("({a} + {b})"),
        Sub => format!("({a} - {b})"),
        Mul => format!("({a} * {b})"),
        DivS => format!("div_s{tag}({a}, {b})"),
        DivU => format!("({a} / {b})"),
        RemS => format!("rem_s{tag}({a}, {b})"),
        RemU => format!("({a} % {b})"),
        And => format!("({a} & {b})"),
        Or => format!("({a} | {b})"),
        Xor => format!("({a} ^ {b})"),
        Shl => format!("({a} << ({b} & {mask}))"),
        ShrS => format!("({u})(({s}){a} >> ({b} & {mask}))"),
        ShrU => format!("({a} >> ({b} & {mask}))"),
        Rotl => format!("rotl{tag}({a}, {b})"),
        Rotr => format!("rotr{tag}({a}, {b})"),
        Eq => format!("(u32)({a} == {b})"),
        Ne => format!("(u32)({a} != {b})"),
        LtS => format!("(u32)(({s}){a} < ({s}){b})"),
        LtU => format!("(u32)({a} < {b})"),
        GtS => format!("(u32)(({s}){a} > ({s}){b})"),
        GtU => format!("(u32)({a} > {b})"),
        LeS => format!("(u32)(({s}){a} <= ({s}){b})"),
        LeU => format!("(u32)({a} <= {b})"),
        GeS => format!("(u32)(({s}){a} >= ({s}){b})"),
        GeU => format!("(u32)({a} >= {b})"),
        k => return refuse(format!("binary {k:?} at {}", ty.name())),
    })
}

fn convert_expr(from: ScalarTy, to: ScalarTy, signed: bool, a: &str) -> Result<String, Refused> {
    use ScalarTy::*;
    Ok(match (from, to, signed) {
        (I64, I32, _) => format!("(u32){a}"),
        (I32, I64, true) => format!("(u64)(i64)(i32){a}"),
        (I32, I64, false) => format!("(u64){a}"),
        (F64, I32, true) => format!("f64_to_i32s({a})"),
        (F64, I32, false) => format!("f64_to_i32u({a})"),
        (F64, I64, true) => format!("f64_to_i64s({a})"),
        (F64, I64, false) => format!("f64_to_i64u({a})"),
        (I32, F64, true) => format!("(double)(i32){a}"),
        (I32, F64, false) => format!("(double){a}"),
        (I64, F64, true) => format!("(double)(i64){a}"),
        (I64, F64, false) => format!("(double){a}"),
        (f, t, _) => return refuse(format!("convert {} to {}", f.name(), t.name())),
    })
}

struct FnCx<'a, 'b> {
    cx: &'b mut Cx<'a>,
    f: &'a Func,
    /// This function's result struct.
    rt: String,
    labels: BTreeMap<u32, bool>,
    used: BTreeSet<u32>,
    out: String,
}

fn collect(f: &Func, b: BlockId, labels: &mut BTreeMap<u32, bool>, used: &mut BTreeSet<u32>) {
    let Some(stmts) = f.block(b) else { return };
    for s in stmts {
        match s {
            Stmt::Block { label, body } => {
                labels.insert(label.0, false);
                collect(f, *body, labels, used);
            }
            Stmt::Loop { label, body } => {
                labels.insert(label.0, true);
                collect(f, *body, labels, used);
            }
            Stmt::If { then, els, .. } => {
                collect(f, *then, labels, used);
                if let Some(e) = els {
                    collect(f, *e, labels, used);
                }
            }
            Stmt::Br(l) | Stmt::BrIf { label: l, .. } => {
                used.insert(l.0);
            }
            _ => {}
        }
    }
}

impl FnCx<'_, '_> {
    fn line(&mut self, depth: usize, s: &str) {
        for _ in 0..depth + 1 {
            self.out.push_str("  ");
        }
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn label_name(&self, l: Label) -> String {
        if self.labels.get(&l.0).copied().unwrap_or(false) {
            format!("Ll{}", l.0)
        } else {
            format!("Lb{}", l.0)
        }
    }

    fn trap_ret(&self) -> String {
        format!("return ({}){{ .s = 2 }};", self.rt)
    }

    fn ret(&self, status: u32, vals: &[Operand]) -> Result<String, Refused> {
        let mut parts: Vec<String> = Vec::new();
        if self.f.status {
            parts.push(status.to_string());
        }
        for v in vals {
            parts.push(opnd(v)?);
        }
        if self.rt == "void" {
            return Ok("return;".into());
        }
        Ok(format!("return ({}){{ {} }};", self.rt, parts.join(", ")))
    }

    fn block(&mut self, b: BlockId, depth: usize) -> Result<(), Refused> {
        let f = self.f;
        let Some(stmts) = f.block(b) else {
            return refuse("a bad block id");
        };
        for s in stmts {
            self.stmt(s, depth)?;
        }
        Ok(())
    }

    fn site_trap(&self, kind: bench_rt::TrapKind, site: SiteId) -> String {
        format!(
            "{{ rb_trap({}, {}u); {} }}",
            rb::trap_code(kind),
            site.0,
            self.trap_ret()
        )
    }

    fn stmt(&mut self, s: &Stmt, d: usize) -> Result<(), Refused> {
        use bench_rt::TrapKind;
        match s {
            Stmt::Set { dst, op } => {
                let rhs = match op {
                    Op::Move(a) => opnd(a)?,
                    Op::Un(k, t, a) => un_expr(*k, *t, &opnd(a)?)?,
                    Op::Bin(k, t, a, b) => bin_expr(*k, *t, &opnd(a)?, &opnd(b)?)?,
                    Op::Convert { from, to, signed, a } => convert_expr(*from, *to, *signed, &opnd(a)?)?,
                    Op::Reinterpret { .. } => return refuse("reinterpret"),
                    Op::Select { cond, a, b } => format!("({} ? {} : {})", opnd(cond)?, opnd(a)?, opnd(b)?),
                    Op::Load { mem, addr: a, offset } => mem_load(*mem, &addr(a, *offset)?)?,
                    Op::RunBlock => "RB_AT".to_string(),
                };
                if rhs != format!("l{}", dst.0) {
                    self.line(d, &format!("l{} = {rhs};", dst.0));
                }
            }
            Stmt::Store {
                mem,
                addr: a,
                offset,
                value,
            } => {
                let st = mem_store(*mem, &addr(a, *offset)?, &opnd(value)?)?;
                self.line(d, &st);
            }
            Stmt::Copy { dst, src, len } => {
                let l = format!("mem_copy({}, {}, {});", opnd(dst)?, opnd(src)?, opnd(len)?);
                self.line(d, &l);
            }
            Stmt::Fill { dst, byte, len } => {
                let l = format!("mem_fill({}, {}, {});", opnd(dst)?, opnd(byte)?, opnd(len)?);
                self.line(d, &l);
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
                let c = opnd(cond)?;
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
                let c = opnd(cond)?;
                self.line(d, &format!("if ({c}) goto {n};"));
            }
            Stmt::BrTable { .. } => return refuse("br_table"),
            Stmt::Return(vals) => {
                let r = self.ret(0, vals)?;
                self.line(d, &r);
            }
            Stmt::Fail(vals) => {
                let r = self.ret(1, vals)?;
                self.line(d, &r);
            }
            Stmt::Tick(site) => {
                // the heartbeat (`bench_rt::beat`) is not emitted: a parent that wants to stop the child kills it
                let t = self.site_trap(TrapKind::Steps, *site);
                self.line(d, "{");
                self.line(d + 1, "u64 left = rb_get64(RB_STEPS_LEFT);");
                self.line(d + 1, "rb_set64(RB_STEPS_LEFT, left - 1);");
                self.line(d + 1, &format!("if (left == 0) {t}"));
                self.line(d, "}");
            }
            Stmt::Enter(site) => {
                let t = self.site_trap(TrapKind::Depth, *site);
                self.line(d, "{");
                self.line(d + 1, "u32 depth = rb_get32(RB_DEPTH);");
                self.line(d + 1, &format!("if ((u64)depth + 1 > rb_get32(RB_DEPTH_LIMIT)) {t}"));
                self.line(d + 1, "rb_set32(RB_DEPTH, depth + 1);");
                self.line(d + 1, "u32 peak = rb_get32(RB_PEAK);");
                self.line(d + 1, "rb_set32(RB_PEAK, peak > depth + 1 ? peak : depth + 1);");
                self.line(d, "}");
            }
            Stmt::Leave => {
                self.line(d, "{");
                self.line(d + 1, "u32 depth = rb_get32(RB_DEPTH);");
                self.line(d + 1, "if (depth == 0) die_internal(\"leave below depth 0\");");
                self.line(d + 1, "rb_set32(RB_DEPTH, depth - 1);");
                self.line(d, "}");
            }
            Stmt::Charge { n, site } => {
                let n = opnd(n)?;
                let tr = self.trap_ret();
                self.line(d, &format!("if (rb_charge((u64){n}, {}u)) {tr}", site.0));
            }
            Stmt::TrapIf { cond, kind, site } => {
                let c = opnd(cond)?;
                let t = self.site_trap(*kind, *site);
                self.line(d, &format!("if ({c}) {t}"));
            }
            Stmt::Alloc { dst, size } => {
                let Some(rt) = self.cx.lir.runtime.as_ref() else {
                    return refuse("a heap operation with no prelude");
                };
                let n = opnd(size)?;
                let at = rt.alloc.0;
                self.line(d, &format!("l{} = f{at}({n}).r0;", dst.0));
            }
            Stmt::Reserve { .. } => return refuse("reserve"),
            Stmt::Hold => return refuse("hold"),
            Stmt::Settle(_) => return refuse("settle"),
            Stmt::Dup(_) => return refuse("dup (inline-rc expanded it in these Programs)"),
            Stmt::Drop { .. } => return refuse("drop (inline-rc expanded it in these Programs)"),
            Stmt::Unique { .. } => return refuse("unique (inline-rc expanded it in these Programs)"),
        }
        Ok(())
    }

    fn call(&mut self, dsts: &[LocalId], callee: Callee, args: &[Operand], d: usize) -> Result<(), Refused> {
        let argv = args.iter().map(opnd).collect::<Result<Vec<_>, _>>()?.join(", ");
        let tr = self.trap_ret();
        match callee {
            Callee::Func(id) => {
                let lir = self.cx.lir;
                let Some(c) = lir.func(id) else {
                    return refuse("a call of a missing function");
                };
                let ct = self.cx.rtype(c.status, &c.results)?;
                let sig_dsts = usize::from(c.status) + c.results.len();
                if sig_dsts != dsts.len() {
                    return refuse(format!("call of {}: {} results into {}", c.name, sig_dsts, dsts.len()));
                }
                if ct == "void" {
                    self.line(d, &format!("f{}({argv});", id.0));
                    return Ok(());
                }
                if c.status && !self.f.status {
                    return refuse("a status call in a function without status");
                }
                self.line(d, "{");
                self.line(d + 1, &format!("{ct} t = f{}({argv});", id.0));
                if c.status {
                    self.line(d + 1, &format!("if (t.s == 2) {tr}"));
                    self.line(d + 1, &format!("l{} = t.s;", dsts[0].0));
                }
                let first = usize::from(c.status);
                for (i, dst) in dsts[first..].iter().enumerate() {
                    self.line(d + 1, &format!("l{} = t.r{i};", dst.0));
                }
                self.line(d, "}");
            }
            Callee::Import(id) => {
                let lir = self.cx.lir;
                let Some(imp) = lir.imports.get(id.0 as usize) else {
                    return refuse("a call of a missing import");
                };
                if imp.name == RT_PRIM {
                    self.line(d, "{");
                    self.line(d + 1, &format!("u32 st = rt_prim({argv});"));
                    self.line(d + 1, &format!("if (st == 2) {tr}"));
                    if let Some(x) = dsts.first() {
                        self.line(d + 1, &format!("l{} = st;", x.0));
                    }
                    self.line(d, "}");
                } else if imp.name == "rt_chunk" {
                    self.line(d, &format!("l{} = rt_chunk({argv});", dsts[0].0));
                } else if let Some(sym) = math_symbol(&imp.name) {
                    self.line(d, &format!("l{} = {sym}({argv});", dsts[0].0));
                } else {
                    return refuse(format!("import {}.{}", imp.module, imp.name));
                }
            }
        }
        Ok(())
    }
}

fn defs() -> String {
    use bench_rt::TrapKind;
    let mut s = String::new();
    let _ = writeln!(s, "#define GUARD {}u", region::NULL_GUARD);
    let _ = writeln!(s, "#define RB_AT {}u", region::RUN_BLOCK_AT);
    let _ = writeln!(s, "#define DATA_BASE {}u", region::DATA_BASE);
    for (n, v) in [
        ("RB_STEPS_LEFT", rb::STEPS_LEFT),
        ("RB_CELLS_LEFT", rb::CELLS_LEFT),
        ("RB_DEPTH", rb::DEPTH),
        ("RB_PEAK", rb::PEAK),
        ("RB_DEPTH_LIMIT", rb::DEPTH_LIMIT),
        ("RB_HELD", rb::HELD),
        ("RB_TRAP_KIND", rb::TRAP_KIND),
        ("RB_TRAP_SITE", rb::TRAP_SITE),
        ("RB_LIVE", rb::LIVE),
        ("RB_COPIES", rb::COPIES),
    ] {
        let _ = writeln!(s, "#define {n} {v}u");
    }
    let _ = writeln!(s, "#define TRAP_CELLS {}u", rb::trap_code(TrapKind::Cells));
    s
}

pub fn emit(lir: &Program, ir: &bench_ir::Program, entries: &[&str]) -> Result<Emitted, Refused> {
    if !lir.params.is_empty() || !lir.param_copies.is_empty() {
        return refuse("a param table (live params)");
    }
    for imp in &lir.imports {
        if imp.name != RT_PRIM && imp.name != "rt_chunk" && math_symbol(&imp.name).is_none() {
            return refuse(format!("import {}.{}", imp.module, imp.name));
        }
    }
    let mut cx = Cx {
        lir,
        rtypes: BTreeMap::new(),
    };
    let mut protos = String::new();
    let mut bodies = String::new();
    for (i, f) in lir.funcs.iter().enumerate() {
        let rt = cx.rtype(f.status, &f.results)?;
        let params = f.locals[..f.params as usize]
            .iter()
            .enumerate()
            .map(|(k, t)| cty(*t).map(|c| format!("{c} l{k}")))
            .collect::<Result<Vec<_>, _>>()?
            .join(", ");
        let sig = format!("static {rt} f{i}({})", if params.is_empty() { "void" } else { &params });
        let _ = writeln!(protos, "{sig}; /* {} */", f.name);
        let mut labels = BTreeMap::new();
        let mut used = BTreeSet::new();
        collect(f, f.body, &mut labels, &mut used);
        let mut fc = FnCx {
            cx: &mut cx,
            f,
            rt: rt.clone(),
            labels,
            used,
            out: String::new(),
        };
        let _ = writeln!(fc.out, "{sig} {{");
        for (k, t) in f.locals.iter().enumerate().skip(f.params as usize) {
            let c = cty(*t)?;
            let z = if *t == ScalarTy::F64 { "0.0" } else { "0" };
            let _ = writeln!(fc.out, "  {c} l{k} = {z};");
        }
        fc.block(f.body, 0)?;
        // a function that falls off its end: a status function returns 0, one with results cannot
        if f.status {
            let _ = writeln!(fc.out, "  return ({rt}){{ .s = 0 }};");
        } else if !f.results.is_empty() {
            let _ = writeln!(fc.out, "  die_internal(\"{} ends without a return\");", f.name);
            let _ = writeln!(fc.out, "  return ({rt}){{ 0 }};");
        }
        let _ = writeln!(fc.out, "}}\n");
        bodies.push_str(&fc.out);
    }
    let mut table = String::new();
    let mut infos = Vec::new();
    let mut adapters = String::new();
    for (k, name) in entries.iter().enumerate() {
        let Some((_, fid)) = ir.entries.iter().find(|(n, _)| n == name) else {
            return refuse(format!("no entry {name}"));
        };
        let abi = bench_lir::lower::entry_abi(ir, *fid).map_err(|e| Refused(format!("entry {name}: {e}")))?;
        let Some(w) = lir.find_func(&format!("entry${name}")) else {
            return refuse(format!("no wrapper for {name}"));
        };
        let _ = writeln!(
            adapters,
            "static u32 call_entry{k}(u32 a, u32 r) {{ return f{}(a, r).s; }}",
            w.0
        );
        let _ = writeln!(
            table,
            "  {{ \"{name}\", call_entry{k}, {}u, {}u }},",
            abi.args_size, abi.result_size
        );
        infos.push(EntryInfo { name: name.to_string() });
    }
    let mut data = String::new();
    if lir.data.is_empty() {
        data.push_str("static const uint8_t DATA[1] = {0};\n#define DATA_LEN 0u\n");
    } else {
        let _ = writeln!(data, "static const uint8_t DATA[{}] = {{", lir.data.len());
        for chunk in lir.data.chunks(24) {
            let row: Vec<String> = chunk.iter().map(|b| b.to_string()).collect();
            let _ = writeln!(data, "  {},", row.join(","));
        }
        let _ = writeln!(data, "}};\n#define DATA_LEN {}u", lir.data.len());
    }
    let mut c = String::new();
    c.push_str("/* C emitted from the LIR by scripts/c-spike. Not for editing. */\n");
    c.push_str(&defs());
    c.push_str(RT_HEAD);
    c.push_str(BMATH);
    c.push_str("\n/* ---- the Program ---- */\n");
    c.push_str(&cx.rtype_decls());
    c.push_str(&protos);
    c.push('\n');
    let fstart = c.len();
    c.push_str(&bodies);
    let functions_bytes = c.len() - fstart;
    c.push_str(&adapters);
    c.push_str(&data);
    let _ = writeln!(
        c,
        "struct Entry {{ const char *name; u32 (*fn)(u32, u32); u32 args_size, result_size; }};\nstatic const struct Entry ENTRIES[] = {{\n{table}}};\n#define NENTRIES {}u",
        infos.len()
    );
    c.push_str(RT_MAIN);
    Ok(Emitted {
        c,
        entries: infos,
        functions_bytes,
    })
}
