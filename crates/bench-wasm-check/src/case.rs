//! The check cases' logic, shared by the cdylib's exports (`host.rs`, wasm only) and by the native
//! tests of `bench-wasmi`, which include this file by path and give it their own `new_compiler`:
//! one request in, one `ok ...` or `DIFF ...` line out, the comparing all Rust.

use bench_eval::json::json_to_val;
use bench_rt::{Budget, Engine};
use bench_wasm::engine::{Compiler, DEPTH_CEILING, STACK_BYTES, Used};
use std::cell::RefCell;
use wb_base::Value;

/// `wb` with one file and the page's compiled-code engine: what `--engine wasm` runs on.
pub struct OneFile(pub String, pub &'static RefCell<Compiler>);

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
    static COMPILER: RefCell<Option<Compiler>> = const { RefCell::new(None) };
}

/// The cache's counters as text: hits, misses, evicted, cached.
pub fn stats_text() -> String {
    COMPILER.with(|c| match c.borrow().as_ref() {
        Some(c) => {
            let s = c.stats();
            format!("{} {} {} {}", s.hits, s.misses, s.evicted, c.cached())
        }
        None => "0 0 0 0".to_string(),
    })
}

fn num(req: &Value, key: &str, default: f64) -> f64 {
    req.get(key).and_then(Value::as_f64).unwrap_or(default)
}

fn show(e: &bench_rt::Execution) -> String {
    format!("{:?} {:?}", e.result, e.counts)
}

pub fn case(req: &Value) -> String {
    if req.get("shown").is_some() {
        return shown_cases();
    }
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
    // The texts the host holds as blobs before the run, for the blob reads.
    for text in req.get("blobs").and_then(Value::as_array).unwrap_or_default() {
        if let Some(text) = text.as_str() {
            bench_rt::blob::put(text.as_bytes().to_vec());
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
            let mut k = crate::new_compiler();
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
        let k = slot.get_or_insert_with(crate::new_compiler);
        // The measurement wants no limit; `guarded` keeps the engine's own.
        if guarded {
            k.set_limits(DEPTH_CEILING, STACK_BYTES);
        } else {
            k.set_limits(u32::MAX, u64::MAX);
        }
        let ran = k.run(c, ir, entry, args, budget);
        let frame = k.locals_of(ir, entry).map_or(-1, i64::from);
        let used = match ran.used {
            Used::Compiled => "compiled".to_string(),
            Used::Interpreted(why) => format!("interpreted: {why}"),
        };
        format!("ok {used} locals {frame} {}", show(&ran.execution))
    })
}

/// The shown structures (bench-lir's `ported_cases::shown_cases`, the structures only the `view`
/// package's generic gestures print) on the compiled engine, held to the IR interpreter — bench-eval
/// keeps a structure as it is and does not print it — at the default budget and with each of steps,
/// depth and cells cut one short. The answer is `ok <n>` or the first `DIFF`.
#[allow(
    clippy::duplicate_mod,
    reason = "wasmi's ported.rs includes the same list at its crate root; the two harnesses each take the module they need"
)]
#[path = "../../bench-lir/tests/ported_cases/mod.rs"]
mod shown_sources;

fn shown_cases() -> String {
    let budget = Budget {
        steps: 10_000_000,
        depth: 372,
        cells: 10_000_000,
    };
    COMPILER.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(crate::new_compiler());
        }
        let k = slot.as_mut().expect("a compiler");
        let mut n = 0;
        for src in shown_sources::shown_cases() {
            let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
            if !c.ok() {
                return format!("DIFF the source does not check: {src:?}");
            }
            let ir = match bench_ir::lower(&c, &["main"]) {
                Ok(p) => p,
                Err(e) => return format!("DIFF the IR does not lower: {e}"),
            };
            let reference = |b: Budget| {
                bench_ir::interp::Interp::new(&ir)
                    .expect("the IR builds")
                    .with_checked(&c)
                    .execute("main", Vec::new(), b)
            };
            let first = reference(budget);
            let cuts = [
                budget,
                Budget {
                    steps: first.counts.steps.saturating_sub(1),
                    ..budget
                },
                Budget {
                    depth: first.counts.depth.saturating_sub(1),
                    ..budget
                },
                Budget {
                    cells: first.counts.cells.saturating_sub(1),
                    ..budget
                },
            ];
            for (i, b) in cuts.iter().enumerate() {
                let want = if i == 0 { first.clone_exec() } else { reference(*b) };
                let mut e = bench_wasm::engine::CompiledEngine {
                    compiler: &mut *k,
                    checked: &c,
                    ir: &ir,
                    used: None,
                    params: Vec::new(),
                };
                let got = e.execute("main", Vec::new(), *b);
                if show(&want) != show(&got) {
                    return format!("DIFF budget {b:?}\n {src}\n want {}\n got  {}", show(&want), show(&got));
                }
            }
            n += 1;
        }
        format!("ok {n}")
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
