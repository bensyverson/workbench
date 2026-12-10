//! The C spike's command line (README.md): `inspect`, `emit`, `parity`, `time`, `rank`.

mod child;
mod emit;
mod engine;
mod harness;
mod parity;
mod programs;
mod rank;
mod reference;
mod timing;

fn main() {
    // The front end recurses on the host stack, as wb's does (bench-rt's NATIVE_STACK_CAP).
    let t = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(run)
        .expect("thread");
    t.join().expect("the spike panicked");
}

fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("emit") => emit_cmd(&args),
        Some("parity") => parity_cmd(&args),
        Some("time") => time_cmd(&args),
        Some("rank") => {
            let n = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(120);
            if let Err(e) = rank::rank(n) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("inspect") => inspect(args.get(1).map(String::as_str).unwrap_or("fm")),
        _ => eprintln!("usage: c-spike inspect|emit|parity|time|rank ..."),
    }
}

fn inspect(name: &str) {
    let p = programs::by_name(name);
    let l = match programs::lowered(&p) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let lir = &l.lir;
    println!(
        "{name}: {} funcs, {} imports, {} sites, {} heaps, data {} bytes, params {}, prims {}",
        lir.funcs.len(),
        lir.imports.len(),
        lir.sites.len(),
        lir.heaps.len(),
        lir.data.len(),
        lir.params.len(),
        lir.prims.len()
    );
    for i in &lir.imports {
        println!(
            "  import {}.{} {:?} -> {:?} status={}",
            i.module, i.name, i.params, i.results, i.status
        );
    }
    for e in &lir.prims {
        println!("  prim {}", e.name);
    }
    let mut hist: std::collections::BTreeMap<String, usize> = Default::default();
    for f in &lir.funcs {
        for b in &f.blocks {
            for s in b {
                let key = match s {
                    bench_lir::Stmt::Set { op, .. } => match op {
                        bench_lir::Op::Move(_) => "set.move".to_string(),
                        bench_lir::Op::Un(k, t, _) => format!("set.un.{k:?}.{}", t.name()),
                        bench_lir::Op::Bin(k, t, _, _) => format!("set.bin.{k:?}.{}", t.name()),
                        bench_lir::Op::Convert { from, to, signed, .. } => {
                            format!("set.convert.{}->{}.{signed}", from.name(), to.name())
                        }
                        bench_lir::Op::Reinterpret { from, .. } => format!("set.reinterpret.{}", from.name()),
                        bench_lir::Op::Select { .. } => "set.select".to_string(),
                        bench_lir::Op::Load { mem, .. } => format!("set.load.{}", mem.name()),
                        bench_lir::Op::RunBlock => "set.runblock".to_string(),
                    },
                    bench_lir::Stmt::Store { mem, .. } => format!("store.{}", mem.name()),
                    other => format!("{other:?}")
                        .split(|c: char| !c.is_alphanumeric())
                        .next()
                        .unwrap_or("")
                        .to_string(),
                };
                *hist.entry(key).or_default() += 1;
            }
        }
    }
    for (k, n) in hist {
        println!("  {k} {n}");
    }
}

/// `emit <program> <out.c>`: the C for a program's entries.
fn emit_cmd(args: &[String]) {
    let (Some(name), Some(out)) = (args.get(1), args.get(2)) else {
        eprintln!("usage: c-spike emit <fm|optics> <out.c>");
        std::process::exit(2);
    };
    let p = programs::by_name(name);
    let l = programs::lowered(&p).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1)
    });
    match emit::emit(&l.lir, &l.ir, p.entries) {
        Ok(e) => {
            std::fs::write(out, &e.c).expect("write");
            println!(
                "{name}: {} bytes of C ({} in the functions)",
                e.c.len(),
                e.functions_bytes
            );
        }
        Err(r) => {
            eprintln!("{name}: {r}");
            std::process::exit(1);
        }
    }
}

/// `parity <fm|optics|all> [-O0|-O1|-O2] [--bounds]`
fn parity_cmd(args: &[String]) {
    let which = args.get(1).map(String::as_str).unwrap_or("all");
    let opt = args.iter().find(|a| a.starts_with("-O")).map_or("-O2", String::as_str);
    let bounds = args.iter().any(|a| a == "--bounds");
    let defines: &[&str] = if bounds { &["-DBOUNDS"] } else { &[] };
    let names: Vec<&str> = if which == "all" {
        vec!["fm", "optics"]
    } else {
        vec![which]
    };
    let mut bad = 0;
    for name in names {
        let built = harness::build(name, opt, defines, "-parity").unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(1)
        });
        let t = parity::run(&built, None).unwrap_or_else(|e| {
            eprintln!("{name}: {e}");
            std::process::exit(1)
        });
        println!(
            "{name} (cc {opt}{}): {} calls compared ({} ended in a trap), {} bridged calls served, {} MB of memory hashed",
            if bounds { ", bounds-checked" } else { "" },
            t.calls,
            t.traps,
            t.bridged,
            t.hashed_bytes / 1_000_000
        );
        for (k, n) in &t.by_class {
            println!("  {k}: {n}");
        }
        println!(
            "  memory differing only in NaN words (both a NaN, so equal under the canonical state hash): {} calls, {} words",
            t.nan_only, t.nan_words
        );
        println!("  mismatches: {}", t.mismatches.len());
        for m in t.mismatches.iter().take(10) {
            println!("    {m}");
        }
        bad += t.mismatches.len();
    }
    if bad > 0 {
        std::process::exit(1);
    }
}

/// `time compile | pipe | bridge | step <fm|optics> [-O2] [--bounds]`
fn time_cmd(args: &[String]) {
    let r = match args.get(1).map(String::as_str) {
        Some("compile") => timing::compile_times(),
        Some("pipe") => timing::pipe_times(),
        Some("bridge") => timing::bridge_times(),
        Some("step") => {
            let opt = args.iter().find(|a| a.starts_with("-O")).map_or("-O2", String::as_str);
            timing::step_times(
                args.get(2).map(String::as_str).unwrap_or("fm"),
                opt,
                args.iter().any(|a| a == "--bounds"),
            )
        }
        _ => Err("usage: c-spike time compile|pipe|bridge|step <fm|optics> [-O2] [--bounds]".into()),
    };
    if let Err(e) = r {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
