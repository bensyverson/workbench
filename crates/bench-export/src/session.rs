//! The run object and its hooks (open, init, step, text, close) in C: the glue between the header's
//! `<p>_open/_step/_text/_state/_builder/_trap/_close` and bench-c's emitted functions ([the design](
//! ../../../project/2026-12-12-c-export-design.md), decisions 1 to 3, 6 and 10; `c/session.c` is the
//! part every Program shares).
//!
//! [`session`] lowers the Program's hooks as entries of one module, opens a session on the LIR
//! interpreter to learn what a run starts from (the homes of `p` and the state, `p` written by the Rust
//! codec, the allocator's state: a snapshot of the memory, embedded as bytes), emits bench-c's unit and
//! writes, after it, the Program's tables (each hook's calling convention, the trap sites, the clock),
//! the readers of the run's memory (`readers.rs`) and the public functions. The text it answers is one
//! C file: compile it with the header beside it, `-ffp-contract=off`, and `MATH_C` when
//! [`Session::math`] is not empty.
//!
//! Ports (`ports.rs`): an event input, a value input and an event output are served, a name kind's
//! names checked against the Program's (`name_lists`); a port per declared name, a `WallTime` or audio
//! is refused by name (the host leaf's, or none yet).

mod ports;
mod readers;
mod targets;

pub(crate) use ports::{file_accept_entries, is_host};

use crate::host;

use crate::desc::{describe, describe_builder};
use crate::header::{Header, HeaderError, header_gen};
use bench_c::{Budgets, Options, emit};
use bench_check::{Checked, DeclInfo, DeclRef, FileId, TyId, TyKind};
use bench_eval::{Outcome, Program as EvalProgram};
use bench_lir::lower::{EntryAbi, entry_abi};
use bench_lir::region::RUN_BLOCK_AT;
use bench_lir::{LirSession, Shape, align_up, layout::layout, run_block};
use bench_rt::Val;
use bench_syntax::ast::Decl;
use readers::{Readers, Which};
use std::collections::HashMap;
use std::fmt::{self, Write};
use std::rc::Rc;
use wb_base::OffsetMap;
use wb_run::{Clock, PortKind};

/// `c/session.c`: the run object every Program shares, appended to the unit.
pub const SESSION_C: &str = include_str!("../c/session.c");

/// Why a Program has no session: what this leaf does not do, or what does not lower.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionError(pub String);

impl SessionError {
    pub fn new(what: impl Into<String>) -> SessionError {
        SessionError(what.into())
    }
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SessionError {}

impl From<HeaderError> for SessionError {
    fn from(e: HeaderError) -> SessionError {
        SessionError(e.to_string())
    }
}

/// A Program's C: its header and the file that defines everything the header declares.
#[derive(Clone, Debug)]
pub struct Session {
    pub header: Header,
    /// `<prefix>.c`: bench-c's unit, `c/session.c` and the Program's glue. It includes `<prefix>.h`.
    pub c: String,
    /// The `bm_*` functions the unit calls: when not empty, link `bench_c::MATH_C` and `-lm`.
    pub math: Vec<String>,
    /// What a platform that runs the Program by itself must know of it.
    pub facts: Facts,
}

/// What a platform that runs the Program by itself must know of it, beyond the header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    pub step: bool,
    pub text: bool,
    /// Its `step` takes the wall clock.
    pub wall: bool,
    /// The period of its clock in seconds, `(n, d)`; `None` for a demand clock (its instants are a
    /// millisecond apart) or no `step`.
    pub tick: Option<(u64, u64)>,
}

fn hooks_of(lang: &wb_run::Language) -> Vec<&'static str> {
    ["clock", "init", "step", "text"]
        .into_iter()
        .filter(|h| lang.info.hooks.iter().any(|x| x.name == *h))
        .collect()
}

/// The clock as the run keeps it: `(kind, period n, period d)`.
fn clock_of(
    ck: &Checked,
    eval: &mut EvalProgram<'_>,
    program: &str,
    lang: &wb_run::Language,
    live: bool,
) -> Result<(&'static str, u64, u64), SessionError> {
    // a demand Program's instants are a millisecond apart (the first one after one): wb-run's carry and
    // the stamps a run gives a step's inputs
    let demand = ("BS_CLOCK_DEMAND", 1, 1000);
    // a stepless Program has no instants unless a target is live; then a clocked one keeps its declared
    // clock (wb-run's: the state stands at an adjust), and the rest become demand (`session`)
    if lang.step.is_none() && !(live && lang.has_clock) {
        return Ok(("BS_CLOCK_NONE", 1, 1));
    }
    if !lang.has_clock {
        return Ok(demand);
    }
    let p = eval
        .program_value(program)
        .cloned()
        .ok_or_else(|| SessionError::new("the Program has no value to run its clock on"))?;
    let run = eval
        .hook_of(lang.info.decl, "clock", vec![p])
        .map_err(|e| SessionError::new(format!("the clock does not run: {e:?}")))?;
    let Outcome::Value(v) = run.outcome else {
        return Err(SessionError::new("the clock fails"));
    };
    match wb_run::clock_of(ck, &v).map_err(|e| SessionError::new(e.message))? {
        Clock::Tick(s) => {
            let (n, d) = s
                .text()
                .split_once('/')
                .and_then(|(n, d)| Some((n.parse().ok()?, d.parse().ok()?)))
                .ok_or_else(|| SessionError::new("a clock period that is not a fraction"))?;
            Ok(("BS_CLOCK_TICK", n, d))
        }
        Clock::Frame => Ok(("BS_CLOCK_TICK", 1, 60)),
        Clock::Demand => Ok(demand),
        Clock::Audio { .. } => Err(SessionError::new("an audio clock has no C form yet")),
    }
}

struct HookPlan {
    name: &'static str,
    abi: EntryAbi,
    state: Option<usize>,
    p: usize,
    args_at: u32,
    res_at: u32,
}

fn bytes_c(b: &[u8]) -> String {
    let mut s = String::new();
    if b.is_empty() {
        return "0".to_string();
    }
    for (i, x) in b.iter().enumerate() {
        if i % 24 == 0 {
            s.push_str("\n  ");
        }
        let _ = write!(s, "{x},");
    }
    s
}

fn c_str(s: &str) -> String {
    let mut o = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if c.is_ascii() && !c.is_ascii_control() => o.push(c),
            c => {
                let mut buf = [0u8; 4];
                for b in c.encode_utf8(&mut buf).bytes() {
                    let _ = write!(o, "\\{b:03o}");
                }
            }
        }
    }
    o.push('"');
    o
}

/// The C that visits each counted block a value of this shape holds (not what they point to): the
/// codec's `pointers`, as code.
pub(crate) fn walk_c(
    out: &mut String,
    shape: &Shape,
    heaps: &[bench_lir::Heap],
    depth: usize,
) -> Result<(), SessionError> {
    let pad = "  ".repeat(depth + 1);
    match shape {
        Shape::Scalar { .. } => {}
        Shape::Pointer { offset, ty, .. } => {
            let h = heaps
                .iter()
                .position(|x| x.ty == *ty)
                .ok_or_else(|| SessionError::new("a pointer to a block kind the program has no heap for"))?;
            let _ = writeln!(
                out,
                "{pad}{{ u32 p = ld_i32(x, A(at, {offset}u)); if (p) f(x, p, {h}u); }}"
            );
        }
        Shape::Fields(parts) => {
            for p in parts {
                walk_c(out, p, heaps, depth)?;
            }
        }
        Shape::Opt { offset, inner, .. } => {
            let _ = writeln!(out, "{pad}if (ld_u8(x, A(at, {offset}u))) {{");
            walk_c(out, inner, heaps, depth + 1)?;
            let _ = writeln!(out, "{pad}}}");
        }
        Shape::Union { offset, mem, cases, .. } => {
            let load = match mem.bytes() {
                1 => "ld_u8",
                2 => "ld_u16",
                _ => "ld_i32",
            };
            let _ = writeln!(out, "{pad}switch ({load}(x, A(at, {offset}u))) {{");
            for (i, c) in cases.iter().enumerate() {
                let _ = writeln!(out, "{pad}case {i}u: {{");
                for p in c {
                    walk_c(out, p, heaps, depth + 2)?;
                }
                let _ = writeln!(out, "{pad}  break;\n{pad}}}");
            }
            let _ = writeln!(out, "{pad}default: break;\n{pad}}}");
        }
    }
    Ok(())
}

const NONE: &str = "BS_NONE";

/// The exported Program's C. `budgets` is what the build does with the step and cell budgets
/// (`Budgets::Keep` is the interpreter's accounting).
/// The C of the adjustable top-level params (leaf wyPlxM): the `bs_<p>_qcfg` table and one
/// `<p>_adjust_<param>` per param. A param is adjustable only on a Program with a `step` (a stepless
/// Program's params are omitted by `adjust::targets` with why). The adjust writes the live value into
/// the param table slot (what the step reads) and the builder's value slot (what `<p>_builder` reads),
/// marks it dirty and wakes the step; the record logs it at the instant that takes it. Returns the
/// table and functions (C), and the `bs_prog` tail (`params`, `nparams`).
// the glue for one Program's params needs the header, both lowered programs, the built value and the
// builder's home; bundling them would hide more than it saves.
#[allow(clippy::too_many_arguments)]
fn param_glue(
    header: &Header,
    ir: &bench_ir::Program,
    lir: &bench_lir::lir::Program,
    eval: &EvalProgram<'_>,
    program: &str,
    p_ty: bench_ir::TypeId,
    p_home: u32,
    prefix: &str,
) -> Result<(String, String, String), SessionError> {
    let params = &header.targets.params;
    if params.is_empty() {
        return Ok((String::new(), String::new(), ",\n  NULL, 0u, NULL".to_string()));
    }
    // the builder's field shapes and the built value, to find each param's value slot in p_home
    let p_parts = match &layout(&ir.types, p_ty)
        .map_err(|e| SessionError::new(format!("{e:?}")))?
        .shape
    {
        Shape::Fields(f) => f.clone(),
        _ => return Err(SessionError::new("the Program's builder is no record")),
    };
    let built = eval.program_value(program);
    let mut rows: Vec<String> = Vec::new();
    let mut api = String::new();
    for (i, pa) in params.iter().enumerate() {
        let id = bench_rt::ParamId(pa.id as u32);
        let Some(slot) = lir.params.iter().find(|s| s.id == id) else {
            return Err(SessionError::new(format!(
                "the param `{}` has no place in the param table",
                pa.name
            )));
        };
        let mem = if matches!(slot.mem, bench_lir::lir::Mem::F64) {
            0
        } else {
            1
        };
        // the builder's value slot: the field holding a reference to this param; its value is the
        // field's first scalar. 0 when the builder holds no reference to it (nothing reads it back).
        let mut builder_at = 0u32;
        if let Some(Val::Record(r)) = built
            && let Some(pos) = r
                .fields
                .iter()
                .position(|f| matches!(f, Val::Param(pid, _) if pid.index() == pa.id))
        {
            let off = match &p_parts[pos] {
                Shape::Fields(sub) => match sub.first() {
                    Some(Shape::Scalar { offset, .. }) => *offset,
                    _ => 0,
                },
                Shape::Scalar { offset, .. } => *offset,
                _ => 0,
            };
            builder_at = p_home + off;
        }
        rows.push(format!(
            "  {{ {}, {}u, {}u, {}u }}",
            c_str(&pa.name),
            slot.at,
            builder_at,
            mem
        ));
        let fname = &header.param_adjusts[i];
        let proto = header
            .protos
            .iter()
            .find(|pr| pr.name == *fname)
            .ok_or_else(|| SessionError::new("the header declares no adjust for a param"))?
            .clone();
        let sig: Vec<String> = proto.params.iter().map(|a| format!("{} {}", a.ty, a.name)).collect();
        // the value is refused as wb-run's `misfit` refuses it: not finite, past the `in:` range
        let cnum = |x: f64| format!("{:e}", x);
        let check = match (pa.int, pa.range) {
            (_, Some((lo, hi))) => format!(
                "if (!(value >= {} && value <= {})) return WB_REFUSED;",
                cnum(lo),
                cnum(hi)
            ),
            (false, None) => "if (!(value == value) || value - value != 0.0) return WB_REFUSED;".to_string(),
            (true, None) => String::new(),
        };
        let (write_t, write_b) = if pa.int {
            (
                "st_i32(&r->x, q->table_at, (u32)value);",
                "st_i32(&r->x, q->builder_at, (u32)value);",
            )
        } else {
            (
                "st_f64(&r->x, q->table_at, value);",
                "st_f64(&r->x, q->builder_at, value);",
            )
        };
        let _ = write!(
            api,
            "wb_status {name}({sig}) {{\n  bs_run *r;\n  const bs_qcfg *q;\n  if (!run || run->bs.trapped || run->bs.closed) return WB_BAD_CALL;\n  r = &run->bs;\n  q = &bs_{prefix}_qcfg[{i}];\n  {check}\n  {write_t}\n  if (q->builder_at) {write_b}\n  r->padj |= (1u << {i});\n  r->due = 1;\n  return WB_OK;\n}}\n\n",
            name = proto.name,
            sig = sig.join(", "),
            prefix = prefix,
            i = i,
            check = check,
            write_t = write_t,
            write_b = write_b,
        );
    }
    let code = format!(
        "static const bs_qcfg bs_{prefix}_qcfg[] = {{\n{}\n}};\n\n",
        rows.join(",\n")
    );
    let tail = format!(
        ",\n  bs_{prefix}_qcfg, {}u, {}",
        params.len(),
        c_str(&header.targets.record_params)
    );
    Ok((code, api, tail))
}

pub fn session(
    ck: &Checked,
    eval: &mut EvalProgram<'_>,
    program: &str,
    budgets: Budgets,
) -> Result<Session, SessionError> {
    let (header, mut g) = header_gen(ck, eval, program)?;
    let lang = wb_run::language_of(ck, eval, program)
        .ok_or_else(|| SessionError::new(format!("`{program}` is no Program of this source")))?;
    let hooks = hooks_of(&lang);
    let live = header.targets.live.clone();
    let clock = match clock_of(ck, eval, program, &lang, !live.is_empty())? {
        // an init-only Program with a live target has instants, a millisecond apart
        ("BS_CLOCK_NONE", ..) if !live.is_empty() => ("BS_CLOCK_DEMAND", 1, 1000),
        c => c,
    };
    let mut ir = bench_ir::lower_program_with(ck, program, &hooks, eval)
        .map_err(|e| SessionError::new(format!("`{program}` does not lower: {}", e.message)))?;
    let carried = if clock.0 == "BS_CLOCK_DEMAND" {
        crate::adjust::carried(&lang)
    } else {
        Vec::new()
    };
    let added = crate::adjust::add(&mut ir, &live, &carried).map_err(SessionError::new)?;
    let entries = added.entries(&hooks);
    let lir = bench_lir::lower::lower(&ir, &entries)
        .map_err(|e| SessionError::new(format!("does not lower to memory form: {e}")))?;
    if let Some(f) = bench_lir::verify::verify(&lir).first() {
        return Err(SessionError::new(format!(
            "the lowered program does not verify: {} in {:?}",
            f.rule.code(),
            f.func
        )));
    }
    let ir = Rc::new(ir);
    let opened = LirSession::open_lowered(
        ir.clone(),
        bench_lir::lower::lower(&ir, &entries).map_err(|e| SessionError::new(e.to_string()))?,
        &entries,
    )
    .map_err(|e| SessionError::new(format!("the interpreter does not open it: {e}")))?;
    let (mem, _, base) = opened.memory();
    let mem_len = opened.memory_len();

    // the lowered hooks' calling conventions, laid out as `Resident` lays its chunk out
    let mut plans: Vec<HookPlan> = Vec::new();
    for name in &hooks {
        let fid = ir
            .entries
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, f)| *f)
            .ok_or_else(|| SessionError::new(format!("no hook {name}")))?;
        let abi = entry_abi(&ir, fid).map_err(|e| SessionError::new(e.to_string()))?;
        let state = matches!(*name, "step" | "text").then_some(0);
        plans.push(HookPlan {
            name,
            abi,
            state,
            p: usize::from(state.is_some()),
            args_at: 0,
            res_at: 0,
        });
    }
    let planned = match plans.iter().find(|s| s.name == "step") {
        Some(step) => ports::plan(ck, eval, &lang, &ir, &lir, step)?,
        None => ports::Planned {
            plans: Vec::new(),
            descs: Vec::new(),
        },
    };
    // the `.file` Controls' accept lists, by the step port they play into
    let mut files: HashMap<usize, String> = HashMap::new();
    for (i, port) in lang.ports.iter().enumerate() {
        if ports::is_host(ck, port.item, "File") {
            files.insert(i, ports::file_accept(ck, eval, program, &port.name));
        }
    }
    let state_ty = plans
        .iter()
        .find(|s| s.name == "init")
        .map(|s| s.abi.result.0)
        .ok_or_else(|| SessionError::new("the Program has no init"))?;
    let p_ty = plans
        .iter()
        .find_map(|s| s.abi.params.get(s.p).map(|(t, _)| *t))
        .ok_or_else(|| SessionError::new("no hook takes the Program"))?;
    let sized = |t| {
        layout(&ir.types, t)
            .map(|l| align_up(l.size.max(1), 16))
            .map_err(|e| SessionError::new(format!("{e:?}")))
    };
    let (state_size, p_size) = (sized(state_ty)?, sized(p_ty)?);
    let raw_state_size = layout(&ir.types, state_ty)
        .map_err(|e| SessionError::new(format!("{e:?}")))?
        .size;
    let raw_p_size = layout(&ir.types, p_ty)
        .map_err(|e| SessionError::new(format!("{e:?}")))?
        .size;
    let mut total = 2 * state_size + p_size;
    for s in &mut plans {
        s.args_at = base + total;
        total += align_up(s.abi.args_size, 16);
        s.res_at = base + total;
        total += align_up(s.abi.result_size.max(1), 16);
    }
    // the added functions' areas, after the hooks' as the interpreter's session laid them out
    let mut areas = Vec::new();
    for name in &entries[hooks.len()..] {
        let fid = ir
            .entries
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, f)| *f)
            .ok_or_else(|| SessionError::new(format!("no entry {name}")))?;
        let abi = entry_abi(&ir, fid).map_err(|e| SessionError::new(e.to_string()))?;
        let args_at = base + total;
        total += align_up(abi.args_size, 16);
        let res_at = base + total;
        total += align_up(abi.result_size.max(1), 16);
        areas.push((*name, abi, args_at, res_at));
    }
    let state_home = base;
    let p_home = base + 2 * state_size;

    let line_maps: Vec<OffsetMap> = ck.files.iter().map(|f| OffsetMap::new(&f.text)).collect();
    let line_of = |file: u32, byte: usize| -> Option<usize> {
        line_maps.get(file as usize)?.position(byte).map(|p| p.line as usize)
    };
    let em = emit(
        &lir,
        &Options {
            line_of: Some(&line_of),
            budgets,
        },
    )
    .map_err(|e| SessionError::new(format!("bench-c refuses it: {e}")))?;
    let unit = host::route_platform(&em.c, &em.platform)?;
    let entry_fn = |name: &str| -> Result<(String, String), SessionError> {
        let f = lir
            .find_func(&format!("entry${name}"))
            .ok_or_else(|| SessionError::new(format!("no entry wrapper for {name}")))?;
        let info = &em.functions[f.0 as usize];
        Ok((
            info.symbol.clone(),
            info.result.clone().unwrap_or_else(|| "void".to_string()),
        ))
    };
    let result_ty = plans
        .first()
        .map(|p| entry_fn(p.name).map(|(_, r)| r))
        .transpose()?
        .unwrap_or_else(|| "R_s".into());

    // one hook's table
    let mut hook_tables = Vec::new();
    for want in ["init", "step", "text"] {
        let Some(h) = plans.iter().find(|p| p.name == want) else {
            hook_tables.push("{ 0 }".to_string());
            continue;
        };
        let (symbol, _) = entry_fn(want)?;
        let off = |k: usize| h.abi.params.get(k).map_or(NONE.to_string(), |(_, o)| format!("{o}u"));
        let nparams = h.abi.params.len();
        let mut time_arg = NONE.to_string();
        let (mut time_t, mut time_dt) = (0, 0);
        let (mut rng_arg, mut rng_res, mut rng_slot) = (NONE.to_string(), NONE.to_string(), 0);
        let mut wall = (NONE.to_string(), 0, 0, 0);
        if want == "step" {
            if nparams != 2 + lang.ports.len() {
                return Err(SessionError::new(
                    "the step has a parameter with a default that is not a port: left to the ports leaf",
                ));
            }
            for (i, port) in lang.ports.iter().enumerate() {
                let k = 2 + i;
                if !matches!(port.kind, PortKind::Time | PortKind::Rng | PortKind::Wall { .. }) {
                    continue;
                }
                let (ty, o) = h.abi.params[k];
                let l = layout(&ir.types, ty).map_err(|e| SessionError::new(format!("{e:?}")))?;
                let Shape::Fields(parts) = &l.shape else {
                    return Err(SessionError::new("a Time, Rng or WallTime that is not a record"));
                };
                let sc = |i: usize| match parts.get(i) {
                    Some(Shape::Scalar { offset, .. }) => Ok(*offset),
                    _ => Err(SessionError::new("a Time or Rng with a part that is not a number")),
                };
                match port.kind {
                    PortKind::Time => {
                        time_arg = format!("{o}u");
                        (time_t, time_dt) = (sc(0)?, sc(1)?);
                    }
                    PortKind::Rng => {
                        rng_arg = format!("{o}u");
                        rng_slot = sc(0)?;
                        let (_, _, r) = h
                            .abi
                            .inouts
                            .iter()
                            .find(|(pi, ..)| *pi == k)
                            .ok_or_else(|| SessionError::new("the Rng is not an inout of the step"))?;
                        rng_res = format!("{r}u");
                    }
                    PortKind::Wall { .. } => {
                        let (Some(Shape::Scalar { offset: e, .. }), Some(Shape::Scalar { offset: z, mem, .. })) =
                            (parts.first(), parts.get(1))
                        else {
                            return Err(SessionError::new("a WallTime whose parts are not two numbers"));
                        };
                        wall = (format!("{o}u"), *e, *z, mem.bytes());
                    }
                    _ => {}
                }
            }
        }
        let (state_arg, state_inout, state_res) = match h.state {
            Some(k) => {
                let inout = h.abi.inouts.iter().find(|(pi, ..)| *pi == k);
                (off(k), u32::from(inout.is_some()), inout.map_or(0, |(_, _, r)| *r))
            }
            None => (NONE.to_string(), 0, 0),
        };
        let given = h.p + 1 + if want == "step" { lang.ports.len() } else { 0 };
        let value_res = if want == "step" { 0 } else { h.abi.result.1 };
        hook_tables.push(format!(
            "{{ {symbol}, {}u, {}u, {given}u, {state_arg}, {}, {state_inout}u, {state_res}u, {value_res}u, {time_arg}, {time_t}u, {time_dt}u, {rng_arg}, {rng_res}, {rng_slot}u, {}, {}u, {}u, {}u }}",
            h.args_at,
            h.res_at,
            off(h.p),
            wall.0,
            wall.1,
            wall.2,
            wall.3,
        ));
    }

    // the walkers of the counted blocks of the state and of p
    let mut walkers = String::new();
    for (name, ty) in [("state", state_ty), ("p", p_ty)] {
        let l = layout(&ir.types, ty).map_err(|e| SessionError::new(format!("{e:?}")))?;
        let _ = writeln!(walkers, "static void bs_walk_{name}(Cx *x, u32 at, bs_visit f) {{");
        walk_c(&mut walkers, &l.shape, &lir.heaps, 0)?;
        walkers.push_str("  (void)x;\n  (void)at;\n  (void)f;\n}\n\n");
    }
    let drop = lir
        .runtime
        .as_ref()
        .ok_or_else(|| SessionError::new("the program has no runtime"))?
        .drop;
    let drop_symbol = &em.functions[drop.0 as usize].symbol;
    let text_heap = match plans.iter().find(|p| p.name == "text") {
        Some(h) => {
            let l = layout(&ir.types, h.abi.result.0).map_err(|e| SessionError::new(format!("{e:?}")))?;
            match l.shape {
                Shape::Pointer { ty, .. } => lir
                    .heaps
                    .iter()
                    .position(|x| x.ty == ty)
                    .ok_or_else(|| SessionError::new("the text's string has no heap"))?,
                _ => return Err(SessionError::new("the text is not a string")),
            }
        }
        None => 0,
    };

    // the trap sites: where in the Bench source each is, then one for each hook's own declaration
    let site_row = |file: bench_check::FileId, start: usize, function: &str| -> String {
        let pos = line_maps
            .get(file.0 as usize)
            .and_then(|m| m.position(start))
            .map_or((0, 0), |p| (p.line, p.column + 1));
        format!(
            "{{ {}, {}, {}u, {}u }}",
            c_str(&ck.file(file).path),
            c_str(function),
            pos.0,
            pos.1
        )
    };
    let mut sites = Vec::new();
    for s in &lir.sites {
        let kind = s.kinds.first().copied().unwrap_or(bench_rt::TrapKind::Index);
        let t = bench_rt::Trap::new(kind, s.at.file, s.at.range).name_function(ck);
        sites.push(site_row(s.at.file, s.at.range.start, &t.function));
    }
    let nsites = sites.len();
    for want in ["init", "step", "text"] {
        let idx = ir.entries.iter().position(|(n, _)| n == want);
        match idx.and_then(|i| ir.entry_spans.get(i)) {
            Some(at) => sites.push(site_row(at.file, at.range.start, want)),
            None => sites.push("{ \"\", \"\", 0u, 0u }".to_string()),
        }
    }

    // the snapshot: what the interpreter's session started from, past the constants image
    let data_end = (u64::from(lir.data_base) + lir.data.len() as u64 + 15) & !15;
    let start = data_end.max(u64::from(lir.data_base)) as usize;
    if (state_home as usize) < start {
        return Err(SessionError::new("the session's homes lie before the constants image"));
    }
    let mut snap = mem[start..mem_len as usize].to_vec();
    while snap.last() == Some(&0) {
        snap.pop();
    }
    let rb = &mem[RUN_BLOCK_AT as usize..(RUN_BLOCK_AT + run_block::SIZE) as usize];

    // the readers of the run's memory
    let ck_state = lang
        .state_ty
        .ok_or_else(|| SessionError::new("the Program has no state"))?;
    let state_desc = describe(ck, ck_state, &ir.types, state_ty)
        .map_err(|e| SessionError::new(format!("the state has no descriptor: {e}")))?;
    let builder_proto = header
        .protos
        .iter()
        .any(|p| p.name == format!("{}_builder", header.prefix));
    let p_desc = if builder_proto {
        Some(
            program_ty(ck, eval, program)
                .ok_or_else(|| SessionError::new("the Program's type is not known"))
                .and_then(|t| {
                    describe_builder(ck, t, &ir.types, p_ty)
                        .map(|d| (d, t))
                        .map_err(|e| SessionError::new(format!("the builder has no descriptor: {e}")))
                })?,
        )
    } else {
        None
    };
    let prefix = header.prefix.clone();
    let proto_of = |name: &str| header.protos.iter().find(|p| p.name == name).cloned();
    let state_proto = proto_of(&format!("{prefix}_state")).ok_or_else(|| SessionError::new("no state function"))?;
    let reader_protos: Vec<_> = g.readers.clone();
    // the ports' functions: the inputs write by layout and need no reader, the outputs read with them
    let rt = lir
        .runtime
        .as_ref()
        .ok_or_else(|| SessionError::new("the program has no runtime"))?;
    let symbol = |f: bench_lir::FuncId| em.functions[f.0 as usize].symbol.clone();
    let (alloc_s, raw_s, free_s) = (symbol(rt.alloc), symbol(rt.alloc_raw), symbol(rt.free_raw));
    let alloc_fns = format!(
        "static u32 bs_{prefix}_alloc(Cx *x, u32 n) {{ return {alloc_s}(x, n).r0; }}\nstatic u32 bs_{prefix}_alloc_raw(Cx *x, u32 n) {{ return {raw_s}(x, n).r0; }}\nstatic void bs_{prefix}_free_raw(Cx *x, u32 p, u32 n) {{ {free_s}(x, p, n); }}\n\n"
    );
    let names = name_lists(ck, eval, program)?;
    let inputs = ports::inputs(
        &mut g,
        ck,
        &lang,
        &planned,
        &lir,
        &header.protos,
        &prefix,
        &header.run_ty,
        &format!("bs_{prefix}_alloc"),
        &format!("bs_{prefix}_alloc_raw"),
        &format!("bs_{prefix}_free_raw"),
        &files,
        &names,
    )?;
    let requests = ports::requests(ck, &lang, &planned, &prefix)?;
    let kept = host::kept(ck, &lang, &state_desc, state_ty, &ir.types, &lir, &prefix)?;
    let mut rd = Readers::new(&mut g, &state_desc, p_desc.as_ref().map(|(d, _)| d), &planned.descs);
    let state_fn = rd.value_fn(Which::State, state_desc.root, ck_state, false)?;
    let builder_fn = match (&p_desc, proto_of(&format!("{prefix}_builder"))) {
        (Some((d, t)), Some(_)) => Some(rd.value_fn(Which::P, d.root, *t, true)?),
        _ => None,
    };
    let out_api = ports::outputs(&mut rd, &planned, &header.protos, &prefix, inputs.n_inputs)?;
    let (rd_protos, rd_bodies) = rd.finish(&reader_protos)?;

    let mut adjusting = targets::adjusts(&mut targets::Glue {
        g: &mut g,
        ck,
        header: &header,
        ir: &ir,
        lir: &lir,
        added: &added,
        areas: &areas,
        symbol: &entry_fn,
    })?;
    let (param_code, param_api, param_tail) = param_glue(&header, &ir, &lir, eval, program, p_ty, p_home, &prefix)?;

    // the public functions
    let run_c = header.run_ty.clone();
    let mut api = String::new();
    let run_struct = format!(
        "struct {run_c} {{\n  bs_run bs;\n  bs_pstate ps[{}];\n{}}};\n\n",
        planned.plans.len().max(1),
        if live.is_empty() {
            String::new()
        } else {
            format!("  bs_tstate ts[{}];\n", live.len())
        }
    );
    let _ = write!(
        api,
        "wb_status {prefix}_open(void *buffer, size_t size, const wb_host *host, const wb_options *options,\n                    {run_c} **run) {{\n  bs_run *r = NULL;\n  wb_status s;\n  if (!run) return WB_BAD_CALL;\n  s = bs_open(&bs_{prefix}_prog, buffer, size, host, options, &r);\n  *run = ({run_c} *)r;\n  return s;\n}}\n\n"
    );
    if lang.step.is_some() || !live.is_empty() {
        let step = proto_of(&format!("{prefix}_step")).ok_or_else(|| SessionError::new("no step function"))?;
        let wall = step.params.get(1).map(|a| a.name.clone());
        let _ = write!(
            api,
            "wb_status {prefix}_step({run_c} *run{}) {{ return run ? bs_step(&run->bs, {}) : WB_BAD_CALL; }}\n\n",
            wall.as_ref().map_or(String::new(), |n| format!(", wb_WallTime {n}")),
            wall.as_ref().map_or("NULL".to_string(), |n| format!("&{n}")),
        );
    }
    if lang.has_text {
        let _ = write!(
            api,
            "wb_status {prefix}_text({run_c} *run, wb_text *text) {{ return run ? bs_text(&run->bs, text) : WB_BAD_CALL; }}\n\n"
        );
    }
    let sig = |p: &crate::header::Proto| {
        let params: Vec<String> = p.params.iter().map(|a| format!("{} {}", a.ty, a.name)).collect();
        format!("{} {}({})", p.ret, p.name, params.join(", "))
    };
    let _ = write!(
        api,
        "{} {{\n  {} z;\n  memset(&z, 0, sizeof z);\n  if (!run || !bs_readable(&run->bs)) return z;\n  return {state_fn}(run->bs.x.mem, bs_{prefix}_prog.state_home);\n}}\n\n",
        sig(&state_proto),
        state_proto.ret
    );
    if let (Some(f), Some(p)) = (&builder_fn, proto_of(&format!("{prefix}_builder"))) {
        let _ = write!(
            api,
            "{} {{\n  {} z;\n  memset(&z, 0, sizeof z);\n  if (!run || run->bs.trapped || run->bs.closed) return z;\n  return {f}(run->bs.x.mem, bs_{prefix}_prog.p_home);\n}}\n\n",
            sig(&p),
            p.ret
        );
    }
    let _ = write!(
        api,
        "wb_trap {prefix}_trap(const {run_c} *run) {{\n  wb_trap t;\n  if (run) return run->bs.trap;\n  memset(&t, 0, sizeof t);\n  t.name = \"\";\n  t.file = \"\";\n  t.function = \"\";\n  return t;\n}}\n\nwb_status {prefix}_close({run_c} *run) {{ return run ? bs_close(&run->bs) : WB_BAD_CALL; }}\n\n"
    );
    let _ = write!(
        api,
        "#ifdef WB_TEST_HOOKS\n/* what a test reads: the run block's live-block count and the run object's size */\nuint32_t {prefix}_test_live(const {run_c} *run);\nuint32_t {prefix}_test_live(const {run_c} *run) {{ return bs_live(&run->bs); }}\nsize_t {prefix}_test_run_bytes(void);\nsize_t {prefix}_test_run_bytes(void) {{ return sizeof(bs_run); }}\n#endif\n"
    );

    // the bytes of the caller's buffer a run has used, its high-water mark, for a platform that reports it
    let _ = write!(
        api,
        "#ifdef WB_PLATFORM_HOOKS\nsize_t {prefix}_platform_memory(const {run_c} *run);\nsize_t {prefix}_platform_memory(const {run_c} *run) {{ return run ? (size_t)(run->bs.x.mem - (const uint8_t *)run) + run->bs.x.mem_len : 0; }}\n#endif\n"
    );

    api.push_str(&std::mem::take(&mut adjusting.api));
    api.push_str(&param_api);
    let prog_tail = format!(
        "{}{}{}{}",
        inputs.tail,
        host::tail(
            program,
            kept.as_ref(),
            requests.as_ref().map(|r| (r.table.as_str(), r.n)),
            &prefix
        ),
        adjusting.tail,
        param_tail
    );
    let (kind, pn, pd) = clock;
    let facts = Facts {
        step: lang.step.is_some() || !live.is_empty(),
        text: lang.has_text,
        wall: lang.ports.iter().any(|p| matches!(p.kind, PortKind::Wall { .. })),
        tick: (kind == "BS_CLOCK_TICK").then_some((pn, pd)),
    };
    let table = format!(
        "static const uint8_t bs_{prefix}_snap[] = {{{}\n}};\nstatic const uint8_t bs_{prefix}_rb[] = {{{}\n}};\nstatic const bs_site bs_{prefix}_sites[] = {{\n  {}\n}};\n\nstatic void bs_{prefix}_drop(Cx *x, u32 p, u32 heap) {{ (void){drop_symbol}(x, p, heap); }}\n\n{walkers}static const bs_prog bs_{prefix}_prog = {{\n  {}u, bs_{prefix}_snap, {start}u, {}u, {mem_len}u, bs_{prefix}_rb, {}u,\n  {state_home}u, {raw_state_size}u, {p_home}u, {raw_p_size}u,\n  {}, {}, {},\n  bs_walk_state, bs_walk_p, bs_{prefix}_drop, {text_heap}u,\n  {kind}, {pn}u, {pd}u, {}ull, {}ull, {}u,\n  bs_{prefix}_sites, {nsites}u{}\n}};\n\n",
        bytes_c(&snap),
        bytes_c(rb),
        sites.join(",\n  "),
        header.memory_min,
        snap.len(),
        rb.len(),
        hook_tables[0],
        hook_tables[1],
        hook_tables[2],
        bench_rt::Budget::default().steps,
        bench_rt::Budget::default().cells,
        bench_rt::Budget::default().depth,
        prog_tail,
    );
    let mut c = format!("#include \"{prefix}.h\"\n\n");
    c.push_str(&unit);
    let _ = write!(c, "\n#define BS_RESULT {result_ty}\n");
    let _ = writeln!(c, "#define BS_QUEUE_CAP {}u", ports::QUEUE_CAP);
    // the JSON codec and the hash read the state and the ports' values by their tables: the kept fields and
    // the record both need them, so every export carries them (`BS_KEPT` names the section of `c/session.c`
    // that reads and writes kept values; a Program that keeps none has its table of none)
    c.push_str("#define BS_KEPT 1\n");
    c.push_str(&host::json_unit(&prefix));
    c.push_str(SESSION_C);
    c.push('\n');
    c.push_str(crate::record::RECORD_C);
    c.push('\n');
    c.push_str(&run_struct);
    c.push_str(&alloc_fns);
    c.push_str(&state_desc.to_c(&host::state_desc_name(&prefix)));
    c.push_str("\n\n");
    c.push_str(&inputs.code);
    c.push_str(&adjusting.code);
    c.push_str(&param_code);
    if let Some(k) = &kept {
        c.push_str(&k.code);
    }
    if let Some(r) = &requests {
        c.push_str(&r.code);
    }
    c.push_str(&table);
    c.push_str(&rd_protos);
    c.push('\n');
    c.push_str(&rd_bodies);
    c.push_str(&out_api);
    c.push_str(&api);
    Ok(Session {
        header,
        c,
        math: em.math.clone(),
        facts,
    })
}

/// The Program's own type: the builder record its `let` holds.
fn program_ty(ck: &Checked, eval: &EvalProgram<'_>, program: &str) -> Option<TyId> {
    match ck.decl(eval.program_decl(program)?)? {
        DeclInfo::Const { ty } => Some(*ty),
        _ => None,
    }
}

/// The names of every name kind the Program's files declare, by kind in the order the kinds are
/// declared: a data kind's names are the checker's copy of its data file's (`[dataname.kind]`), a
/// Program-declared kind's are the strings of the Program's builder value (`[name.kind]`). The C run
/// checks a name it is given against these, as the interpreter's reader does (`json_to_val_names`);
/// a name the C form cannot hold — one with a NUL byte — refuses the export.
fn name_lists(
    ck: &Checked,
    eval: &EvalProgram<'_>,
    program: &str,
) -> Result<Vec<(DeclRef, Vec<String>)>, SessionError> {
    let mut out: Vec<(DeclRef, Vec<String>)> = Vec::new();
    for (i, file) in ck.files.iter().enumerate() {
        let file_id = FileId(i as u32);
        for (j, d) in file.parsed.file.decls.iter().enumerate() {
            if !matches!(d, Decl::Name { .. }) {
                continue;
            }
            let d = DeclRef {
                file: file_id,
                index: j as u32,
            };
            let list = match ck.data_names.get(&d) {
                Some(list) => list.clone(),
                None => declared_names_of(ck, eval, program, d),
            };
            for n in &list {
                if n.contains('\0') {
                    return Err(SessionError::new(format!(
                        "a name of `{}` holds a NUL byte, which the C run's text cannot carry",
                        ck.decl_name(d).unwrap_or("?")
                    )));
                }
            }
            out.push((d, list));
        }
    }
    out.sort_by_key(|(d, _)| *d);
    Ok(out)
}

/// The names the Program `program` declares for the kind `kind`: the strings of the builder fields
/// the step signatures key by it — the reading wb-run's ports use for a port per declared name.
fn declared_names_of(ck: &Checked, eval: &EvalProgram<'_>, program: &str, kind: DeclRef) -> Vec<String> {
    let Some(decl) = eval.program_decl(program) else {
        return Vec::new();
    };
    let Some(DeclInfo::Const { ty }) = ck.decl(decl) else {
        return Vec::new();
    };
    let TyKind::Record(root) = ck.types.kind(*ty) else {
        return Vec::new();
    };
    let (Some(Val::Record(r)), Some(sigs)) = (eval.constant_value(decl), ck.builders.get(root)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (sig, field) in sigs.iter().zip(&r.fields) {
        let is_kind = match sig.kind.map(|k| ck.types.kind(k)) {
            Some(TyKind::NameKind(d)) | Some(TyKind::TypedName(d, _)) => *d == kind,
            _ => false,
        };
        if !is_kind {
            continue;
        }
        match field {
            Val::List(xs) => out.extend(xs.iter().filter_map(|x| match x {
                Val::Str(s) => Some(s.to_string()),
                _ => None,
            })),
            Val::Map(m) => out.extend(m.keys().filter_map(|k| match &k.0 {
                Val::Str(s) => Some(s.to_string()),
                _ => None,
            })),
            _ => {}
        }
    }
    out
}
