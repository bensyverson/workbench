//! The PEG workload on the LIR engine (the lowering bench-wasm encodes): per size, wall time on the
//! LIR and IR interpreters, bridged calls per primitive and copy-on-write copies; once, the widest
//! LIR frames, the primitive table and the encoded module's size with and without its name
//! section. Writes the IR and LIR text beside the inputs.
//!
//!   peg-counters <dir> <variant> <n>...
//!
//! `<dir>` holds `peg-<variant>.bench` and `args-<n>.json`, as `variants.mjs` writes them.
use bench_lir::lower::LirEngine;
use bench_rt::{Budget, Engine};
use std::rc::Rc;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (dir, variant) = (&args[1], &args[2]);
    let src = std::fs::read_to_string(format!("{dir}/peg-{variant}.bench")).expect("the variant's source");
    let ck = bench_check::check_source(&src);
    let prog = bench_eval::Program::new(&ck, Budget::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let sig = prog.signature("pegWork").expect("pegWork");
    let ir = bench_ir::lower(&ck, &["pegWork"]).unwrap_or_else(|e| panic!("{e:?}"));
    std::fs::write(format!("{dir}/peg-{variant}.ir.txt"), bench_ir::print_program(&ir)).expect("write");
    let t0 = Instant::now();
    let mut lir = bench_lir::lower::lower_with(&ir, &["pegWork"], bench_lir::region::DATA_BASE, &[])
        .unwrap_or_else(|e| panic!("{e}"));
    let lower_ms = t0.elapsed().as_secs_f64() * 1e3;
    // The default pipeline, one pass at a time: its time and what it did to the program's size.
    // Reported, never gated.
    let s = bench_lir::pass::size(&lir);
    println!(
        "pass (none: the lowering)   funcs {} locals {} stmts {} widest {}",
        s.funcs, s.locals, s.stmts, s.widest
    );
    for pass in bench_lir::pass::default_pipeline() {
        let t = Instant::now();
        (pass.run)(&mut lir);
        let us = t.elapsed().as_secs_f64() * 1e6;
        let s = bench_lir::pass::size(&lir);
        println!(
            "pass {:<22} funcs {} locals {} stmts {} widest {}   {us:.0} us",
            pass.name, s.funcs, s.locals, s.stmts, s.widest
        );
    }
    let text = bench_lir::print::print_program(&lir);
    std::fs::write(format!("{dir}/peg-{variant}.lir.txt"), &text).expect("write");
    println!(
        "lower (IR to LIR) {lower_ms:.1} ms; {} LIR lines, {} functions, {} primitive table entries",
        text.lines().count(),
        lir.funcs.len(),
        lir.prims.len()
    );
    let mut fs: Vec<_> = lir
        .funcs
        .iter()
        .map(|f| {
            (
                f.locals.len(),
                f.blocks.iter().map(Vec::len).sum::<usize>(),
                f.name.clone(),
            )
        })
        .collect();
    fs.sort_by_key(|f| std::cmp::Reverse(f.0));
    println!("widest frames (locals, statements, function):");
    for f in fs.iter().take(6) {
        println!("  {:5} {:6} {}", f.0, f.1, f.2);
    }
    for p in &lir.prims {
        let tys: Vec<String> = p.args.iter().map(|a| format!("{:?}", a.0)).collect();
        println!("  prim {} ({})", p.name, tys.join(", "));
    }
    // The module the compiled engine would encode: the entry wrapper and the runtime's two exports.
    let rt = lir.runtime.clone().expect("the runtime");
    let wrapper = lir.find_func("entry$pegWork").expect("the entry wrapper");
    let entries = [wrapper, rt.alloc, rt.drop];
    let bare = bench_wasm::encode(&lir, &entries).expect("encodes");
    let named = bench_wasm::encode_named(&lir, &entries, bench_wasm::Strip::NONE).expect("encodes");
    println!(
        "module bytes: {} bare, {} with the name section (+{}, {:.1}%)",
        bare.len(),
        named.len(),
        named.len() - bare.len(),
        (named.len() - bare.len()) as f64 * 100.0 / bare.len() as f64
    );
    let budget = Budget {
        steps: 100_000_000_000,
        depth: 100,
        cells: 100_000_000_000,
    };
    let lir = Rc::new(lir);
    for n in &args[3..] {
        let json = std::fs::read_to_string(format!("{dir}/args-{n}.json")).expect("the size's arguments");
        let Ok(wb_base::Value::Array(given)) = wb_base::parse(&json) else {
            panic!("args-{n}.json is not an array")
        };
        let vals: Vec<_> = given
            .iter()
            .zip(&sig.params)
            .map(|(g, (_, ty))| bench_eval::json::json_to_val(&ck, *ty, g).expect("an argument"))
            .collect();
        let mut e = LirEngine::from_lowered(&ir, lir.clone()).with_checked(&ck);
        let t = Instant::now();
        let r = e.execute("pegWork", vals.clone(), budget);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let mut calls = e.bridge_calls();
        calls.sort_by_key(|c| std::cmp::Reverse(c.1));
        let total: u64 = calls.iter().map(|c| c.1).sum();
        println!(
            "n={n}: LIR interpreter {ms:.1} ms; steps {}, cells {}; copies {}; bridged calls {total} {calls:?}",
            r.counts.steps,
            r.counts.cells,
            e.copies()
        );
        let mut it = bench_ir::interp::Interp::new(&ir).expect("builds").with_checked(&ck);
        let t = Instant::now();
        let r2 = it.execute("pegWork", vals, budget);
        println!(
            "  IR interpreter {:.1} ms; same result and counts as the LIR: {}",
            t.elapsed().as_secs_f64() * 1e3,
            format!("{:?}", r2.result) == format!("{:?}", r.result) && r2.counts == r.counts
        );
    }
}
