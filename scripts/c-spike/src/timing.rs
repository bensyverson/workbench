//! `time`: the compile, the pipe, a step and a bridged round trip, each a median over repeats.

use crate::child;
use crate::engine::CEngine;
use crate::harness::{self, Built};
use crate::parity::big;
use crate::reference::Reference;
use bench_rt::Val;
use std::time::{Duration, Instant};

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v[v.len() / 2]
}

fn pct(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v[((v.len() as f64 - 1.0) * p) as usize]
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

/// `time compile`: the front end, the emitter and `cc` at each level, five repeats.
pub fn compile_times() -> Result<(), String> {
    println!("| step | fm | optics |");
    println!("|---|---|---|");
    let mut rows: Vec<(String, Vec<String>)> = Vec::new();
    let mut c_bytes = Vec::new();
    let mut lens = Vec::new();
    let mut lower = Vec::new();
    let mut emit = Vec::new();
    let mut per_opt: Vec<(String, Vec<String>)> = ["-O0", "-O1", "-O2"]
        .iter()
        .map(|o| ((*o).to_string(), Vec::new()))
        .collect();
    for name in ["fm", "optics"] {
        let mut l = Vec::new();
        let mut e = Vec::new();
        let mut last: Option<Built> = None;
        for _ in 0..5 {
            let b = harness::build(name, "-O2", &[], "-compile")?;
            l.push(ms(b.lower_time));
            e.push(ms(b.emit_time));
            last = Some(b);
        }
        let b = last.ok_or("no build")?;
        lower.push(format!("{:.1}", median(&mut l)));
        emit.push(format!("{:.1}", median(&mut e)));
        c_bytes.push(format!(
            "{} KB ({} KB of it the functions)",
            b.emitted.c.len() / 1000,
            b.emitted.functions_bytes / 1000
        ));
        lens.push(format!(
            "{} funcs, {} LIR statements",
            b.lowered.lir.funcs.len(),
            stmts(&b)
        ));
        let cpath = harness::work_dir().join(format!("{name}-compile.c"));
        for (opt, cells) in &mut per_opt {
            let mut t = Vec::new();
            for _ in 0..5 {
                let out = harness::work_dir().join(format!("{name}-time-exe"));
                t.push(ms(child::compile(&cpath, &out, opt, &[])?));
            }
            let (min, med) = (t.iter().cloned().fold(f64::MAX, f64::min), median(&mut t));
            cells.push(format!("{med:.0} (min {min:.0})"));
        }
    }
    rows.push(("LIR".into(), lens));
    rows.push(("C emitted".into(), c_bytes));
    rows.push((
        "front end: check, bench-ir, LIR, passes (ms, median of 5)".into(),
        lower,
    ));
    rows.push(("emit the C (ms, median of 5)".into(), emit));
    for (o, cells) in per_opt {
        rows.push((format!("`cc -std=c11 {o} -ffp-contract=off` (ms, median of 5)"), cells));
    }
    // the compiler's own start-up, for scale
    let empty = harness::work_dir().join("empty.c");
    std::fs::write(&empty, "int main(void) { return 0; }\n").map_err(|e| e.to_string())?;
    let out = harness::work_dir().join("empty-exe");
    let mut t = Vec::new();
    for _ in 0..5 {
        t.push(ms(child::compile(&empty, &out, "-O2", &[])?));
    }
    rows.push((
        "`cc -O2` of `int main(void){return 0;}` (ms, median of 5)".into(),
        vec![format!("{:.0}", median(&mut t)), "same".into()],
    ));
    for (k, cells) in rows {
        println!("| {k} | {} |", cells.join(" | "));
    }
    Ok(())
}

fn stmts(b: &Built) -> usize {
    b.lowered
        .lir
        .funcs
        .iter()
        .map(|f| f.blocks.iter().map(Vec::len).sum::<usize>())
        .sum()
}

/// `time pipe`: a round trip of an N-byte ping.
pub fn pipe_times() -> Result<(), String> {
    let b = harness::build("fm", "-O2", &[], "-time")?;
    let reference = Reference::new(&b.lowered.ir, &b.lowered.lir);
    let proc = harness::spawn(&b.exe)?;
    let mut ce = CEngine {
        proc,
        lir: &b.lowered.lir,
        bridge: reference.bridge.as_ref(),
    };
    println!("| payload | median | p99 | max |");
    println!("|---|---|---|---|");
    for n in [8usize, 256, 4096, 65536] {
        let payload = vec![7u8; n];
        for _ in 0..200 {
            ce.ping(&payload)?;
        }
        let reps = if n > 4096 { 3000 } else { 20000 };
        let mut t = Vec::with_capacity(reps);
        for _ in 0..reps {
            let s = Instant::now();
            ce.ping(&payload)?;
            t.push(s.elapsed().as_secs_f64() * 1e6);
        }
        let mx = t.iter().cloned().fold(0.0, f64::max);
        println!(
            "| {n} bytes | {:.1} us | {:.1} us | {:.0} us |",
            median(&mut t.clone()),
            pct(&mut t, 0.99),
            mx
        );
    }
    ce.proc.quit();
    Ok(())
}

struct Row {
    label: String,
    entry: &'static str,
    args: Vec<Val>,
    reps: usize,
}

fn step_rows(program: &str) -> Vec<Row> {
    let f = Val::F64;
    let voice = |label: &str, samples: f64, reps: usize| Row {
        label: label.into(),
        entry: "voice",
        args: vec![f(440.0), f(samples / 44100.0), f(44100.0)],
        reps,
    };
    if program == "fm" {
        vec![
            voice("voice, 0 samples (the call alone)", 0.0, 2000),
            voice("voice, 128 samples (an audio block at 44.1 kHz: 2.9 ms)", 128.0, 1000),
            voice("voice, 441 samples (10 ms)", 441.0, 500),
            voice("voice, 44100 samples (1 s)", 44100.0, 9),
        ]
    } else {
        vec![
            Row {
                label: "bridgeNone (the call alone)".into(),
                entry: "bridgeNone",
                args: vec![],
                reps: 2000,
            },
            Row {
                label: "dgSpot(7, 0.15)".into(),
                entry: "dgSpot",
                args: vec![Val::Int(7), f(0.15)],
                reps: 30,
            },
            Row {
                label: "dgRaw(17, 0.1)".into(),
                entry: "dgRaw",
                args: vec![Val::Int(17), f(0.1)],
                reps: 60,
            },
        ]
    }
}

/// `time step <fm|optics> [-O2] [--bounds]`: the interpreter's call, the child's call, and the
/// parent's whole round trip, for several sizes.
pub fn step_times(program: &str, opt: &str, bounds: bool) -> Result<(), String> {
    let defs: &[&str] = if bounds { &["-DBOUNDS"] } else { &[] };
    let b = harness::build(program, opt, defs, "-step")?;
    let reference = Reference::new(&b.lowered.ir, &b.lowered.lir);
    let proc = harness::spawn(&b.exe)?;
    let mut ce = CEngine {
        proc,
        lir: &b.lowered.lir,
        bridge: reference.bridge.as_ref(),
    };
    println!(
        "{program}, cc {opt}{}",
        if bounds { ", every access bounds-checked" } else { "" }
    );
    println!(
        "| call | LIR interpreter | C child, the entry call less waiting on callbacks | C child, whole round trip | callbacks |"
    );
    println!("|---|---|---|---|---|");
    for row in step_rows(program) {
        let k = b.entry_index(row.entry);
        let (_, args) = reference.run(row.entry, &row.args, big(), false)?;
        let (mut ti, mut tc, mut tw) = (Vec::new(), Vec::new(), Vec::new());
        let mut cbs = 0;
        for i in 0..row.reps + 3 {
            let (r, _) = reference.run(row.entry, &row.args, big(), false)?;
            let s = Instant::now();
            let (c, cb) = ce.call(k, &args, big(), false)?;
            let wall = s.elapsed().as_nanos() as f64;
            cbs = cb.count;
            if i >= 3 {
                ti.push(r.ns as f64);
                tc.push(c.ns.saturating_sub(c.cb_ns) as f64);
                tw.push(wall);
            }
        }
        println!(
            "| {} | {} | {} | {} | {cbs} |",
            row.label,
            show(median(&mut ti)),
            show(median(&mut tc)),
            show(median(&mut tw))
        );
    }
    ce.proc.quit();
    Ok(())
}

fn show(ns: f64) -> String {
    if ns >= 1e6 {
        format!("{:.2} ms", ns / 1e6)
    } else {
        format!("{:.1} us", ns / 1e3)
    }
}

/// `time bridge`: a call with one bridged primitive against the same call with none, and
/// `dgBuild`'s many.
pub fn bridge_times() -> Result<(), String> {
    let b = harness::build("optics", "-O2", &[], "-bridge")?;
    let reference = Reference::new(&b.lowered.ir, &b.lowered.lir);
    let proc = harness::spawn(&b.exe)?;
    let mut ce = CEngine {
        proc,
        lir: &b.lowered.lir,
        bridge: reference.bridge.as_ref(),
    };
    println!(
        "| call | LIR interpreter | C child, round trip | callbacks | bytes up | bytes down | parent: the bridge | parent: pages and diff |"
    );
    println!("|---|---|---|---|---|---|---|---|");
    for entry in ["bridgeNone", "bridgeOne", "dgBuild"] {
        let k = b.entry_index(entry);
        let (_, args) = reference.run(entry, &[], big(), false)?;
        let (mut ti, mut tw, mut br, mut sy) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut last = Default::default();
        let reps = if entry == "dgBuild" { 200 } else { 2000 };
        for i in 0..reps + 5 {
            let (r, _) = reference.run(entry, &[], big(), false)?;
            let s = Instant::now();
            let (_, cb) = ce.call(k, &args, big(), false)?;
            let wall = s.elapsed().as_nanos() as f64;
            if i >= 5 {
                ti.push(r.ns as f64);
                tw.push(wall);
                br.push(cb.bridge_ns as f64);
                sy.push(cb.sync_ns as f64);
            }
            last = cb;
        }
        println!(
            "| {entry} | {} | {} | {} | {} | {} | {} | {} |",
            show(median(&mut ti)),
            show(median(&mut tw)),
            last.count,
            last.bytes_up,
            last.bytes_down,
            show(median(&mut br)),
            show(median(&mut sy)),
        );
    }
    ce.proc.quit();
    Ok(())
}
