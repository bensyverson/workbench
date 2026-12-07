//! A resident session through the real wasm, held to bench-eval (`tests/session.test.mjs`): the
//! request is a Program's source (`src`, or an `entry` file with its `files`, `data` and
//! `packages`, as a dogfood leg is), a count of steps, optionally a cell budget, and optionally a
//! number of generated states to write in (`generate`: bench-rt's seeded value generator over the
//! state's type, each hashed from memory and read back). The Program is
//! built by bench-eval, its hooks are lowered as entries of one module, a session is opened on the
//! page's compiled engine, `init` and the steps run in lockstep with bench-eval, and the state's
//! hash is read from the module's memory by the layout reader and compared with bench-rt's own
//! `state_hash` of bench-eval's state. A trapped step must discard the session and trap as
//! bench-eval does; a new session on the same module must then run.

use bench_check::TyKind;
use bench_rt::binary::state_hash;
use bench_rt::{Budget, Outcome, RunError, Val};
use bench_wasm::engine::Compiler;
use bench_wasm::session::SessionId;
use std::cell::RefCell;
use std::rc::Rc;
use wb_base::Value;
use wb_wasm::compiled::WasmBackend;

/// bench-rt's type-directed value generator, the tests' own file.
#[path = "../../bench-rt/tests/common/mod.rs"]
mod values;

thread_local! {
    static COMPILER: RefCell<Compiler> = RefCell::new(WasmBackend::compiler());
}

fn hex(h: [u8; 32]) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
}

fn num(req: &Value, key: &str, default: f64) -> f64 {
    req.get(key).and_then(Value::as_f64).unwrap_or(default)
}

pub fn session_case(req: &Value) -> String {
    let steps = num(req, "steps", 100.0) as u32;
    let budget = Budget {
        cells: num(req, "cells", 10_000_000.0) as u64,
        ..Budget::default()
    };
    let c = match checked(req) {
        Ok(c) => c,
        Err(e) => return e,
    };
    if !c.ok() {
        return format!("DIFF the source does not check: {:?}", c.diagnostics);
    }
    let Ok(built) = bench_eval::Program::build(&c, Budget::default()) else {
        return "DIFF bench-eval cannot build the Program".into();
    };
    let mut tree = built.program;
    let name = tree.programs().remove(0);
    // The hooks the Program has, or the ones the request names (a Program whose `step` the
    // lowering refuses is still hashed through the rest).
    let wanted: Vec<String> = match req.get("hooks").and_then(Value::as_array) {
        Some(h) => h.iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
        None => ["clock", "init", "step", "text"].map(str::to_string).to_vec(),
    };
    let hooks: Vec<&str> = wanted
        .iter()
        .map(String::as_str)
        .filter(|h| c.languages.iter().any(|l| l.hooks.iter().any(|x| x.name == *h)))
        .collect();
    let ir = match bench_ir::lower_program_with(&c, &name, &hooks, &tree) {
        Ok(ir) => Rc::new(ir),
        Err(e) => return format!("DIFF the IR does not lower: {e}"),
    };
    let sig = |hook: &str, i: usize| {
        c.languages
            .iter()
            .find_map(|l| l.hooks.iter().find(|h| h.name == hook))
            .and_then(|h| h.sig.params.get(i).map(|p| p.ty))
    };
    let Some(state_ty) = sig("step", 0).or_else(|| sig("text", 0)) else {
        return "DIFF the Program has no step or text taking the state".into();
    };
    let time_decl = match sig("step", 2).map(|t| c.types.kind(t).clone()) {
        Some(TyKind::Record(d)) => d,
        _ if steps == 0 => bench_check::DeclRef {
            file: bench_check::FileId(0),
            index: 0,
        },
        _ => return "DIFF the step's third port is not a Time record".into(),
    };
    let time = |n: u32| {
        Val::Record(Rc::new(bench_rt::value::Rec {
            decl: time_decl,
            index: 0,
            fields: vec![Val::F64(f64::from(n) * 0.25), Val::F64(0.25)],
        }))
    };
    COMPILER.with(|k| {
        let mut k = k.borrow_mut();
        let open = |k: &mut Compiler| k.session_open(ir.clone(), &hooks, Budget::default().depth);
        let id: SessionId = match open(&mut k) {
            Ok(id) => id,
            Err(why) => return format!("DIFF the session did not open: {why}"),
        };
        let p = tree.program_value(&name).cloned().unwrap_or(Val::Unit);
        let Ok(init) = tree.hook("init", vec![p.clone()]) else {
            return "DIFF bench-eval's init failed".into();
        };
        let Outcome::Value(mut st) = init.outcome else {
            return "DIFF bench-eval's init did not give a value".into();
        };
        // The steps run on bench-eval under the budget the session's steps get (its lets are
        // computed again under it, with no check run), so a cut budget traps in both.
        let Ok(mut stepper) = bench_eval::Program::new(&c, budget) else {
            return "DIFF bench-eval cannot start under the step budget".into();
        };
        let sp = stepper.program_value(&name).cloned().unwrap_or(Val::Unit);
        let ran = k.session_call(id, "init", vec![], Budget::default(), Some(&c));
        if let Err(e) = ran.result {
            return format!("DIFF init: {e:?}");
        }
        let mut live = Vec::new();
        for n in 0..steps {
            let want = stepper.hook("step", vec![st.clone(), sp.clone(), time(n)]);
            let got = k.session_call(id, "step", vec![time(n)], budget, Some(&c));
            match (want, got.result) {
                (Ok(w), Ok(_)) => {
                    st = w.inouts.into_iter().next().unwrap_or(Val::Unit);
                    let a = state_hash(&c, state_ty, &st);
                    let b = k.session_hash(id, &c, state_ty);
                    if a != b {
                        return format!("DIFF step {n}: hash {a:?} vs {b:?}");
                    }
                    live.push(k.session_live_blocks(id).unwrap_or(u32::MAX));
                }
                (Err(RunError::Trap(w)), Err(bench_lir::session::CallError::Run(RunError::Trap(g)))) => {
                    let (a, b) = (format!("{w:?}"), format!("{g:?}"));
                    if a != b {
                        return format!("DIFF trap at step {n}: {a} vs {b}");
                    }
                    let discarded = k.session_discarded(id);
                    if num(req, "stale", 0.0) > 0.0 {
                        // A discarded session's id, called or closed again, must not disturb a newer
                        // session on the module: it still runs, and a third opens beside it.
                        let b = open(&mut k);
                        let _ = k.session_call(id, "step", vec![time(n)], Budget::default(), Some(&c));
                        k.session_close(id);
                        let runs = b.as_ref().is_ok_and(|b| {
                            let init = k.session_call(*b, "init", vec![], Budget::default(), Some(&c));
                            let step = k.session_call(*b, "step", vec![time(0)], Budget::default(), Some(&c));
                            init.result.is_ok() && step.result.is_ok()
                        });
                        let third = open(&mut k);
                        return format!("stale b={} b_runs={runs} third={}", b.is_ok(), third.is_ok());
                    }
                    let after = k.session_call(id, "step", vec![time(n)], Budget::default(), Some(&c));
                    let refused = matches!(after.result, Err(bench_lir::session::CallError::Discarded));
                    let again = match open(&mut k) {
                        Ok(next) => {
                            let i = k
                                .session_call(next, "init", vec![], Budget::default(), Some(&c))
                                .result
                                .is_ok();
                            let s = k
                                .session_call(next, "step", vec![time(0)], Budget::default(), Some(&c))
                                .result
                                .is_ok();
                            k.session_close(next);
                            i && s
                        }
                        Err(_) => false,
                    };
                    return format!(
                        "trap {} step={n} discarded={discarded} refused={refused} next={again}",
                        w.kind.code()
                    );
                }
                (w, g) => return format!("DIFF step {n}: tree {:?} vs session {:?}", w.err(), g.err()),
            }
        }
        // A checkpoint: the tree's state written in reads back and hashes as it does.
        if k.session_set_state(id, &st) {
            let (a, b) = (state_hash(&c, state_ty, &st), k.session_hash(id, &c, state_ty));
            if a != b || format!("{:?}", k.session_state(id)) != format!("{:?}", Some(&st)) {
                return format!("DIFF checkpoint: {a:?} vs {b:?}");
            }
        } else {
            return "DIFF the checkpoint was not written".into();
        }
        // Generated states of the state's type, written in, hashed from memory and read back.
        for seed in 0..num(req, "generate", 0.0) as u32 {
            let v = values::Gen::new(&c, seed).value(state_ty, 0);
            if !k.session_set_state(id, &v) {
                return format!("DIFF generated state {seed} was not written");
            }
            let (a, b) = (state_hash(&c, state_ty, &v), k.session_hash(id, &c, state_ty));
            if a != b {
                return format!("DIFF generated state {seed}: {a:?} vs {b:?}");
            }
            if format!("{:?}", k.session_state(id)) != format!("{:?}", Some(&v)) {
                return format!("DIFF generated state {seed} did not read back");
            }
        }
        if !k.session_set_state(id, &st) {
            return "DIFF the tree's state was not written back".into();
        }
        let text_want = tree
            .hook("text", vec![st.clone(), p.clone()])
            .map(|h| format!("{:?}", h.outcome));
        let text_got = k
            .session_call(id, "text", vec![], budget, Some(&c))
            .result
            .map(|d| format!("Value({:?})", d.value));
        if text_want.as_deref().ok() != text_got.as_deref().ok() {
            return format!("DIFF text: {text_want:?} vs {text_got:?}");
        }
        if num(req, "bad_state", 0.0) > 0.0 {
            // A checkpoint that cannot be written (the wrong shape) is refused and discards the
            // session, whose region goes with whatever the write made; a new session runs.
            let refused = !k.session_set_state(id, &Val::Unit);
            let discarded = k.session_discarded(id);
            k.session_close(id);
            let next = open(&mut k).is_ok_and(|n| {
                let ok = k
                    .session_call(n, "init", vec![], Budget::default(), Some(&c))
                    .result
                    .is_ok()
                    && k.session_set_state(n, &st);
                k.session_close(n);
                ok
            });
            return format!(
                "bad_state refused={refused} discarded={discarded} next={next} sessions={}",
                k.open_sessions()
            );
        }
        let first = live.get(10).copied().unwrap_or(0);
        let steady = live.iter().skip(10).all(|n| *n == first);
        let hash = k.session_hash(id, &c, state_ty).map(hex).unwrap_or_default();
        k.session_close(id);
        format!("ok steps={steps} live={first} steady={steady} hash={hash}")
    })
}

/// The request's Program, checked: one `src`, or an `entry` among `files`, with `data` files and
/// `packages` (each a map of file names to text).
pub(crate) fn checked(req: &Value) -> Result<bench_check::Checked, String> {
    let text = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_string);
    if let Some(src) = text(req.get("src")) {
        return Ok(bench_check::check_source(&src));
    }
    let Some(entry) = text(req.get("entry")) else {
        return Err("DIFF the request lacks src or entry".into());
    };
    let pairs = |v: Option<&Value>| -> Vec<(String, String)> {
        object(v)
            .into_iter()
            .filter_map(|(k, v)| v.as_str().map(|t| (k, t.to_string())))
            .collect()
    };
    let mut m = bench_check::MemorySources::new();
    for (name, body) in pairs(req.get("files")) {
        m = m.with_file(&name, &body);
    }
    for (name, body) in pairs(req.get("data")) {
        m = m.with_data_file(&name, body.as_bytes());
    }
    for (pname, files) in object(req.get("packages")) {
        let owned = pairs(Some(files));
        let refs: Vec<(&str, &str)> = owned.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        m = m.with_package_files(&pname, &refs);
    }
    let Some(body) = text(req.get("files").and_then(|f| f.get(&entry))) else {
        return Err(format!("DIFF no file {entry}"));
    };
    Ok(bench_check::check(&entry, &body, &m))
}

/// The entries of a JSON object, or none.
fn object(v: Option<&Value>) -> Vec<(String, &Value)> {
    match v {
        Some(Value::Object(o)) => o.iter().map(|(k, v)| (k.clone(), v)).collect(),
        _ => Vec::new(),
    }
}

/// Two sessions of one module stepped alternately (A once, B twice a round), each held to its own
/// bench-eval state: a module's run block is a session's, so each must keep its own allocator
/// state and live count across the other's calls. Gives `ok live=<a>,<b>` or `DIFF ...`.
pub fn twin_case(req: &Value) -> String {
    let rounds = num(req, "rounds", 30.0) as u32;
    let c = match checked(req) {
        Ok(c) => c,
        Err(e) => return e,
    };
    if !c.ok() {
        return format!("DIFF the source does not check: {:?}", c.diagnostics);
    }
    let Ok(built) = bench_eval::Program::build(&c, Budget::default()) else {
        return "DIFF bench-eval cannot build the Program".into();
    };
    let mut tree = built.program;
    let name = tree.programs().remove(0);
    let hooks = ["clock", "init", "step", "text"];
    let ir = match bench_ir::lower_program_with(&c, &name, &hooks, &tree) {
        Ok(ir) => Rc::new(ir),
        Err(e) => return format!("DIFF the IR does not lower: {e}"),
    };
    let sig = |i: usize| {
        c.languages
            .iter()
            .find_map(|l| l.hooks.iter().find(|h| h.name == "step"))
            .and_then(|h| h.sig.params.get(i).map(|p| p.ty))
    };
    let (Some(state_ty), Some(time_ty)) = (sig(0), sig(2)) else {
        return "DIFF the step is not (state, p, Time)".into();
    };
    let TyKind::Record(time_decl) = c.types.kind(time_ty).clone() else {
        return "DIFF Time is not a record".into();
    };
    let time = |n: u32| {
        Val::Record(Rc::new(bench_rt::value::Rec {
            decl: time_decl,
            index: 0,
            fields: vec![Val::F64(f64::from(n) * 0.25), Val::F64(0.25)],
        }))
    };
    let p = tree.program_value(&name).cloned().unwrap_or(Val::Unit);
    COMPILER.with(|k| {
        let mut k = k.borrow_mut();
        let (a, b) = match (
            k.session_open(ir.clone(), &hooks, Budget::default().depth),
            k.session_open(ir.clone(), &hooks, Budget::default().depth),
        ) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(e), _) | (_, Err(e)) => return format!("DIFF a second session did not open: {e}"),
        };
        let mut states = Vec::new();
        for id in [a, b] {
            let Ok(init) = tree.hook("init", vec![p.clone()]) else {
                return "DIFF bench-eval's init failed".into();
            };
            let Outcome::Value(st) = init.outcome else {
                return "DIFF bench-eval's init did not give a value".into();
            };
            if let Err(e) = k.session_call(id, "init", vec![], Budget::default(), Some(&c)).result {
                return format!("DIFF init: {e:?}");
            }
            states.push(st);
        }
        let mut n = [0u32; 2];
        for round in 0..rounds {
            // A steps once, B twice: their states and live counts differ, so a shared run block would show.
            for (who, id) in [(0usize, a), (1, b), (1, b)] {
                let want = tree.hook("step", vec![states[who].clone(), p.clone(), time(n[who])]);
                let got = k.session_call(id, "step", vec![time(n[who])], Budget::default(), Some(&c));
                let (Ok(w), Ok(_)) = (want, got.result) else {
                    return format!("DIFF round {round}: session {who} did not step");
                };
                states[who] = w.inouts.into_iter().next().unwrap_or(Val::Unit);
                n[who] += 1;
                let (x, y) = (state_hash(&c, state_ty, &states[who]), k.session_hash(id, &c, state_ty));
                if x != y {
                    return format!("DIFF round {round}: session {who} hash {x:?} vs {y:?}");
                }
            }
        }
        let live = (k.session_live_blocks(a), k.session_live_blocks(b));
        // Closing one leaves the other running.
        k.session_close(a);
        let want = tree.hook("step", vec![states[1].clone(), p.clone(), time(n[1])]);
        let got = k.session_call(b, "step", vec![time(n[1])], Budget::default(), Some(&c));
        if want.is_err() || got.result.is_err() {
            return "DIFF the second session did not step after the first closed".into();
        }
        k.session_close(b);
        format!("ok live={},{}", live.0.unwrap_or(0), live.1.unwrap_or(0))
    })
}
