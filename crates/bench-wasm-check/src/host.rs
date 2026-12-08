//! The check cdylib's exports (wasm only).
#![allow(unsafe_code, reason = "raw wasm exports: the test hands over text by pointer")]

use bench_eval::json::json_to_val;
use bench_rt::{Budget, Engine};
use bench_wasm::engine::{Compiler, DEPTH_CEILING, STACK_BYTES, Used};
use std::cell::RefCell;
use wb_base::{Value, parse};

pub use wb_wasm::compiled::{WasmBackend, rt_beat, rt_chunk, rt_prim};

/// `wb` with one file and the page's compiled-code engine: what `--engine wasm` runs on.
struct OneFile(String, &'static RefCell<Compiler>);

impl bench_check::SourceProvider for OneFile {
    fn file(&self, _path: &str) -> Option<String> {
        None
    }
    fn package(&self, _name: &str) -> Option<String> {
        None
    }
}

impl wb_commands::Host for OneFile {
    fn read_entry(&self, _path: &str) -> Result<String, String> {
        Ok(self.0.clone())
    }
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        Err(format!("{path}: no files here"))
    }
    fn write_file(&self, path: &str, _bytes: &[u8]) -> Result<(), String> {
        Err(format!("{path}: no files here"))
    }
    fn compiler(&self) -> Option<&RefCell<Compiler>> {
        Some(self.1)
    }
}

thread_local! {
    static CLI_COMPILER: &'static RefCell<Compiler> = Box::leak(Box::new(RefCell::new(WasmBackend::compiler())));
}

/// `wb <args>` on a request of NUL-ended arguments then the file's text: the answer is
/// `<exit code>\n<stderr>\n<stdout>`, its length returned.
///
/// # Safety
/// `ptr` and `len` must be a request written into memory from `check_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn check_cli(ptr: *const u8, len: usize) -> usize {
    // SAFETY: the test wrote `len` bytes at `ptr` (from `check_alloc`) before calling.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    let mut parts: Vec<String> = String::from_utf8_lossy(bytes).split('\0').map(str::to_string).collect();
    let file = parts.pop().unwrap_or_default();
    let host = OneFile(file, CLI_COMPILER.with(|c| *c));
    let out = wb_commands::run_cli(&parts, &host);
    let code = match out.exit {
        wb_commands::Exit::Ok => 0,
        e => e as i32,
    };
    answer(format!("{code}\n{}\n{}", out.stderr.replace('\n', "\\n"), out.stdout))
}

thread_local! {
    static COMPILER: RefCell<Option<Compiler>> = const { RefCell::new(None) };
    static OUT: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Memory for the test to write a request into.
#[unsafe(no_mangle)]
pub extern "C" fn check_alloc(bytes: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(bytes.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// Where the last answer is.
#[unsafe(no_mangle)]
pub extern "C" fn check_out() -> *const u8 {
    OUT.with(|o| o.borrow().as_ptr())
}

fn answer(s: String) -> usize {
    OUT.with(|o| {
        *o.borrow_mut() = s;
        o.borrow().len()
    })
}

fn num(req: &Value, key: &str, default: f64) -> f64 {
    req.get(key).and_then(Value::as_f64).unwrap_or(default)
}

/// Runs one request; the answer's length (its text at `check_out`).
///
/// # Safety
/// `ptr` and `len` must be a request written into memory from `check_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn check_case(ptr: *const u8, len: usize) -> usize {
    // SAFETY: the test wrote `len` bytes at `ptr` (from `check_alloc`) before calling.
    let text = unsafe { std::slice::from_raw_parts(ptr, len) };
    answer(match std::str::from_utf8(text).ok().and_then(|t| parse(t).ok()) {
        Some(req) => case(&req),
        None => "DIFF the request is not JSON".to_string(),
    })
}

/// A resident session on a Program's hooks, held to bench-eval (`session.rs`): the answer is `ok
/// ...`, `trap ...` or `DIFF ...`.
///
/// # Safety
/// `ptr` and `len` must be a request written into memory from `check_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn check_session(ptr: *const u8, len: usize) -> usize {
    // SAFETY: the test wrote `len` bytes at `ptr` (from `check_alloc`) before calling.
    let text = unsafe { std::slice::from_raw_parts(ptr, len) };
    answer(match std::str::from_utf8(text).ok().and_then(|t| parse(t).ok()) {
        Some(req) if req.get("twin").is_some() => crate::session::twin_case(&req),
        Some(req) if req.get("interleave").is_some() => crate::session::interleave_case(&req),
        Some(req) => crate::session::session_case(&req),
        None => "DIFF the request is not JSON".to_string(),
    })
}

/// wb-run's parity bar on a scripted run (`run_parity.rs`): the answer is `ok stopped=<n>`, the
/// seeded text or `DIFF ...`.
///
/// # Safety
/// `ptr` and `len` must be a request written into memory from `check_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn check_parity(ptr: *const u8, len: usize) -> usize {
    // SAFETY: the test wrote `len` bytes at `ptr` (from `check_alloc`) before calling.
    let text = unsafe { std::slice::from_raw_parts(ptr, len) };
    answer(match std::str::from_utf8(text).ok().and_then(|t| parse(t).ok()) {
        Some(req) => crate::run_parity::parity_case(&req),
        None => "DIFF the request is not JSON".to_string(),
    })
}

/// The cache's counters as text: hits, misses, evicted, cached.
#[unsafe(no_mangle)]
pub extern "C" fn check_stats() -> usize {
    answer(COMPILER.with(|c| match c.borrow().as_ref() {
        Some(c) => {
            let s = c.stats();
            format!("{} {} {} {}", s.hits, s.misses, s.evicted, c.cached())
        }
        None => "0 0 0 0".to_string(),
    }))
}

/// The primitive bridge's counters as text: how many compiled calls threw with a bridged call
/// open, then each primitive's bridged calls in the last case's module (`<name>=<calls>`).
#[unsafe(no_mangle)]
pub extern "C" fn check_bridge() -> usize {
    answer(format!(
        "{}{}",
        bench_wasm::engine::bridge_throws(),
        BRIDGE.with(|b| b.borrow().clone())
    ))
}

thread_local! {
    static BRIDGE: RefCell<String> = const { RefCell::new(String::new()) };
}

fn note_bridge(k: &Compiler, ir: &bench_ir::Program, entry: &str) {
    let calls: String = k
        .bridge_calls(ir, entry)
        .iter()
        .map(|(n, c)| format!(" {n}={c}"))
        .collect();
    BRIDGE.with(|b| *b.borrow_mut() = calls);
}

fn show(e: &bench_rt::Execution) -> String {
    format!("{:?} {:?}", e.result, e.counts)
}

fn case(req: &Value) -> String {
    let (Some(src), Some(entry)) = (
        req.get("src").and_then(Value::as_str),
        req.get("entry").and_then(Value::as_str),
    ) else {
        return "DIFF the request lacks src or entry".into();
    };
    let budget = Budget {
        steps: num(req, "steps", 10_000_000.0) as u64,
        depth: num(req, "depth", 372.0) as u32,
        cells: num(req, "cells", 10_000_000.0) as u64,
    };
    let c = bench_check::check_source(src);
    if !c.ok() {
        return format!("DIFF the source does not check: {:?}", c.diagnostics);
    }
    let ir = match bench_ir::lower(&c, &[entry]) {
        Ok(p) => p,
        Err(e) => return format!("DIFF the IR does not lower: {e}"),
    };
    let params = match live_params(&c, req) {
        Ok(ps) => ps,
        Err(e) => return format!("DIFF {e}"),
    };
    let tree = |args: Vec<bench_rt::Val>, b: Budget| match bench_eval::Program::new(&c, b) {
        Ok(mut p) => {
            for (id, v) in &params {
                Engine::set_param(&mut p, *id, v.clone());
            }
            p.execute(entry, args, b)
        }
        Err(e) => bench_rt::Execution {
            result: Err(e),
            counts: Default::default(),
        },
    };
    let Ok(p0) = bench_eval::Program::new(&c, budget) else {
        return "DIFF bench-eval cannot start".into();
    };
    let Some(sig) = p0.signature(entry) else {
        return format!("DIFF no function {entry}");
    };
    let given: Vec<Value> = req
        .get("args")
        .and_then(Value::as_array)
        .map(<[Value]>::to_vec)
        .unwrap_or_default();
    let mut args = Vec::new();
    for (g, (name, ty)) in given.iter().zip(&sig.params) {
        match json_to_val(&c, *ty, g) {
            Ok(v) => args.push(v),
            Err(e) => return format!("DIFF argument {name}: {e}"),
        }
    }
    if req.get("bare").is_some() {
        return bare(&c, &ir, entry, args, budget, req.get("guarded").is_some());
    }
    let reference = tree(args.clone(), budget);
    let cuts = [
        budget,
        Budget {
            steps: reference.counts.steps.saturating_sub(1),
            ..budget
        },
        Budget {
            depth: reference.counts.depth.saturating_sub(1),
            ..budget
        },
        Budget {
            cells: reference.counts.cells.saturating_sub(1),
            ..budget
        },
    ];
    let ceiling = req.get("ceiling").and_then(Value::as_f64).map(|x| x as u32);
    let fresh = req.get("fresh").is_some();
    let stack = req.get("stack").and_then(Value::as_f64).map(|x| x as u64);
    COMPILER.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() || fresh || ceiling.is_some() || stack.is_some() {
            let mut k = WasmBackend::compiler();
            if let Some(n) = ceiling {
                k = k.with_ceiling(n);
            }
            if let Some(n) = stack {
                k = k.with_stack(n);
            }
            *slot = Some(k);
        }
        let k = slot.as_mut().expect("set above");
        let mut used = String::new();
        let mut first = None;
        for (i, b) in cuts.iter().enumerate() {
            let want = if i == 0 {
                reference.clone_exec()
            } else {
                tree(args.clone(), *b)
            };
            let mut e = bench_wasm::engine::CompiledEngine {
                compiler: k,
                checked: &c,
                ir: &ir,
                used: None,
                params: Vec::new(),
            };
            for (id, v) in &params {
                if !e.set_param(*id, v.clone()) {
                    return format!("DIFF the compiled engine refuses param {id:?}");
                }
            }
            let got = e.execute(entry, args.clone(), *b);
            if show(&want) != show(&got) {
                return format!("DIFF budget {b:?}\n want {}\n got  {}", show(&want), show(&got));
            }
            // How the call on the given budget ran; the cut budgets must agree with the reference too.
            if i == 0 {
                used = match e.used {
                    Some(Used::Compiled) => "compiled".to_string(),
                    Some(Used::Interpreted(why)) => format!("interpreted: {why}"),
                    None => "none".to_string(),
                };
            }
            first.get_or_insert(k.slot_of(&ir, entry));
        }
        note_bridge(k, &ir, entry);
        format!("ok {used} slot {}", first.flatten().map_or(-1, i64::from))
    })
}

/// The request's `params`, `[[<name>, <number>], ...]`: each top-level param's live value, as a
/// plain record of its own `Param` declaration (an integer for `Param<int>`).
fn live_params(c: &bench_check::Checked, req: &Value) -> Result<Vec<(bench_rt::ParamId, bench_rt::Val)>, String> {
    let Some(list) = req.get("params").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let p = bench_eval::Program::new(c, Budget::default()).map_err(|e| format!("bench-eval cannot start: {e:?}"))?;
    let mut out = Vec::new();
    for item in list {
        let (Some(name), Some(x)) = (
            item.as_array().and_then(|a| a.first()).and_then(Value::as_str),
            item.as_array().and_then(|a| a.get(1)).and_then(Value::as_f64),
        ) else {
            return Err("a param is [<name>, <number>]".into());
        };
        let at = c
            .const_order
            .iter()
            .position(|d| c.file(d.file).parsed.file.decls[d.index as usize].head().name == name)
            .ok_or_else(|| format!("no top-level param {name}"))?;
        let Some(bench_rt::Val::Record(old)) = p.constant_value(c.const_order[at]) else {
            return Err(format!("{name} is no param"));
        };
        let v = match old.fields.first() {
            Some(bench_rt::Val::Int(_)) => bench_rt::Val::Int(x as i64),
            _ => bench_rt::Val::F64(x),
        };
        let rec = bench_rt::Rec {
            decl: old.decl,
            index: 0,
            fields: vec![v],
        };
        out.push((
            bench_rt::ParamId(at as u32),
            bench_rt::Val::Record(std::rc::Rc::new(rec)),
        ));
    }
    Ok(out)
}

/// The compiled engine alone, with no reference run (which would use the engine's stack too): for
/// measuring how deep compiled frames go (`scripts/compiled-depth/`).
fn bare(
    c: &bench_check::Checked,
    ir: &bench_ir::Program,
    entry: &str,
    args: Vec<bench_rt::Val>,
    budget: Budget,
    guarded: bool,
) -> String {
    COMPILER.with(|slot| {
        let mut slot = slot.borrow_mut();
        let k = slot.get_or_insert_with(WasmBackend::compiler);
        // The measurement wants no limit; `guarded` keeps the engine's own.
        if guarded {
            k.set_limits(DEPTH_CEILING, STACK_BYTES);
        } else {
            k.set_limits(u32::MAX, u64::MAX);
        }
        let ran = k.run(c, ir, entry, args, budget);
        let frame = k.locals_of(ir, entry).map_or(-1, i64::from);
        note_bridge(k, ir, entry);
        let used = match ran.used {
            Used::Compiled => "compiled".to_string(),
            Used::Interpreted(why) => format!("interpreted: {why}"),
        };
        format!("ok {used} locals {frame} {}", show(&ran.execution))
    })
}

trait CloneExec {
    fn clone_exec(&self) -> bench_rt::Execution;
}

impl CloneExec for bench_rt::Execution {
    fn clone_exec(&self) -> bench_rt::Execution {
        bench_rt::Execution {
            result: self.result.clone(),
            counts: self.counts,
        }
    }
}
