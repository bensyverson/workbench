//! Every corpus program the lowering compiles, encoded to wasm: each must encode, and the LIR
//! interpreter's answer for its entry wrapper (status, trap record, counts, the result area's
//! bytes) is what `tests/lowered/run.mjs` holds the module to in node. The hand-built cases of
//! `node_goldens.rs` never see lowered code; this is the only run of a lowered program in an
//! engine. `LOWERED_OUT=<path> cargo test -p bench-wasm --test lowered_corpus` writes the JSON,
//! then `node crates/bench-wasm/tests/lowered/run.mjs <path>`.

#[path = "../../bench-ir/tests/run_common/mod.rs"]
mod run_common;

use bench_lir::lower::{entry_abi, lower};
use bench_lir::{Const, Import, Imports, LirError, Machine, Returned, align_up};
use bench_rt::Budget;
use run_common::*;

fn has_main(c: &bench_check::Checked) -> bool {
    c.file(bench_check::FileId(0))
        .parsed
        .file
        .decls
        .iter()
        .any(|d| matches!(d, bench_syntax::ast::Decl::Fn(f) if f.head.name == "main"))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The one host function this test serves: `fmod`, which is Rust's and JavaScript's `%`.
struct Fmod;

impl Imports for Fmod {
    fn call(&mut self, import: &Import, args: &[Const]) -> Result<Vec<Const>, String> {
        match (import.name.as_str(), args) {
            ("fmod", [Const::F64(x), Const::F64(y)]) => Ok(vec![Const::F64(x % y)]),
            _ => Err(format!("no import {}", import.name)),
        }
    }
}

#[test]
fn every_lowered_corpus_program_encodes_and_runs_as_the_interpreter_runs_it() {
    let (mut out, mut encoded, mut ran) = (Vec::new(), 0, 0);
    for Case { name, src, budget } in corpus() {
        let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
        if !c.ok() || !has_main(&c) {
            continue;
        }
        let Ok(p) = lowered(&c, "main") else { continue };
        let Ok(prog) = lower(&p, &["main"]) else { continue };
        let fid = p.entries.iter().find(|(n, _)| n == "main").expect("main").1;
        let abi = entry_abi(&p, fid).expect("abi");
        let wrapper = prog.find_func("entry$main").expect("wrapper");
        let bytes = bench_wasm::encode(&prog, &[wrapper]).expect("encodes");
        encoded += 1;
        // Math functions other than `fmod` are bench-math's and `rt_prim` is the core's bridge;
        // the node runner has neither, so such a program is validated and not called.
        let servable = prog.imports.iter().all(|i| i.name == "rt_chunk" || i.name == "fmod");
        let counts = tree(&c, "main", Vec::new(), budget).counts;
        let cuts = [
            budget,
            Budget {
                steps: counts.steps.saturating_sub(1),
                ..budget
            },
            Budget {
                depth: counts.depth.saturating_sub(1),
                ..budget
            },
        ];
        let mut calls = Vec::new();
        for b in cuts.into_iter().filter(|_| servable) {
            let mut m = Machine::new(&prog);
            m.begin(b);
            let res_off = align_up(abi.args_size, 16);
            let area = res_off + abi.result_size + 16;
            let base = m.region_mut().chunk(area).expect("chunk");
            let res_at = base + res_off;
            m.region_mut().write_u32(base, 0);
            let run = m.call(
                wrapper,
                &[Const::I32(base as i32), Const::I32(res_at as i32)],
                &mut Fmod,
            );
            let (code, kind, site) = match &run {
                Ok(Returned::Value(_)) => (0, 0, 0),
                Ok(Returned::Failed(_)) => (1, 0, 0),
                Err(LirError::Trap(_)) => {
                    let (k, s) = m.region().trap().expect("a trap record");
                    (2, bench_lir::run_block::trap_code(k), s.0)
                }
                Err(e) => panic!("{name}: {e:?}"),
            };
            let n = m.region().counts();
            let result = m.region().bytes(res_at, abi.result_size).map(hex).unwrap_or_default();
            ran += 1;
            calls.push(format!(
                "{{\"budget\":[{},{},{}],\"base\":{base},\"area\":{area},\"res_at\":{res_at},\"res_len\":{},\"code\":{code},\"kind\":{kind},\"site\":{site},\"steps\":{},\"cells\":{},\"peak\":{},\"result\":\"{result}\"}}",
                b.steps, b.depth, b.cells, abi.result_size, n.steps, n.cells, n.depth
            ));
        }
        out.push(format!(
            "{{\"name\":{name:?},\"hex\":\"{}\",\"data\":\"{}\",\"data_base\":{},\"calls\":[{}]}}",
            hex(&bytes),
            hex(&prog.data),
            bench_lir::region::DATA_BASE,
            calls.join(",")
        ));
    }
    println!("encoded {encoded}, ran {ran} calls in the interpreter");
    assert!(encoded >= 260 && ran >= 600, "{encoded} {ran}");
    if let Ok(path) = std::env::var("LOWERED_OUT") {
        std::fs::write(path, format!("[{}]", out.join(",\n"))).expect("writes");
    }
}
