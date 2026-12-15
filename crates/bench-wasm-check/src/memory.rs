//! The `memory` trap on the page's compiled engine, held to the LIR interpreter under the same limit
//! (C and wasmi are held to it natively, in bench-c's `tests/it`): the end, the trap's kind and site,
//! the counts and the value. The memory hash is not compared here: a run's memory holds absolute
//! addresses, and the compiled module's memory is the core's own, so its chunks are at other
//! addresses than the interpreter's.

use bench_lir::{Const, Machine, NoImports, lir};
use bench_rt::{Budget, Outcome, RunError, Val};
use bench_wasm::engine::{Compiler, Used};
use wb_base::Value;

const BUDGET: Budget = Budget {
    steps: 10_000_000,
    depth: 60,
    cells: 10_000_000,
};

/// How a run ended: a value, or a trap at a source range.
#[derive(Debug, PartialEq)]
enum End {
    Value(i64),
    Trap(bench_rt::TrapKind, (usize, usize)),
}

struct Record {
    end: End,
    /// steps, cells, peak depth
    counts: (u64, u64, u32),
}

/// The interpreter's run of `main` under `limit`, and the memory it used.
fn interpret(p: &bench_lir::Program, area: (u32, u32), limit: u32) -> Result<(Record, u32), String> {
    let (res_off, res_size) = area;
    let entry = p.find_func("entry$main").ok_or("no entry wrapper")?;
    let mut m = Machine::new(p).with_memory_limit(limit);
    m.begin(BUDGET);
    let base = m
        .region_mut()
        .chunk(res_off + res_size + 16)
        .ok_or("no room for the entry area")?;
    m.region_mut().write_u32(base, 0);
    let res_at = base + res_off;
    let args = [lir::Const::I32(base as i32), Const::I32(res_at as i32)];
    let ran = m.call(entry, &args, &mut NoImports);
    let region = m.region();
    let counts = region.counts();
    let size = region.chunks().last().map_or(0, |(at, len)| at + len);
    let end = match ran {
        Ok(_) => {
            let mut word = [0u8; 8];
            let bytes = region.bytes(res_at, res_size).ok_or("no result")?;
            word[..bytes.len().min(8)].copy_from_slice(&bytes[..bytes.len().min(8)]);
            End::Value(i64::from_le_bytes(word))
        }
        Err(bench_lir::LirError::Trap(_)) => {
            let (kind, site) = region.trap().ok_or("a trap with no record")?;
            let at = &p.sites.get(site.0 as usize).ok_or("no such site")?.at;
            End::Trap(kind, (at.range.start, at.range.end))
        }
        Err(e) => return Err(format!("the interpreter failed: {e:?}")),
    };
    let record = Record {
        end,
        counts: (counts.steps, counts.cells, counts.depth),
    };
    Ok((record, size))
}

fn compiled(k: &mut Compiler, c: &bench_check::Checked, ir: &bench_ir::Program) -> Result<Record, String> {
    let ran = k.run(c, ir, "main", vec![], BUDGET);
    if ran.used != Used::Compiled {
        return Err(format!("not compiled: {:?}", ran.used));
    }
    let counts = ran.execution.counts;
    let end = match ran.execution.result {
        Err(RunError::Trap(t)) => End::Trap(t.kind, (t.span.start, t.span.end)),
        Ok(Outcome::Value(Val::Int(n))) => End::Value(n),
        other => return Err(format!("the compiled run ended {other:?}")),
    };
    Ok(Record {
        end,
        counts: (counts.steps, counts.cells, counts.depth),
    })
}

/// `src`'s `main`, whose whole run needs more than the request's `limit`: at one byte under its need,
/// at its need and at `limit` the compiled run must end as the interpreter does, and the same
/// compiler with its limit taken away must run it to the end again.
pub fn memory_case(req: &Value) -> String {
    check(req).unwrap_or_else(|e| format!("DIFF {e}"))
}

fn check(req: &Value) -> Result<String, String> {
    let src = req.get("src").and_then(Value::as_str).ok_or("no src")?;
    let small = req.get("limit").and_then(Value::as_f64).ok_or("no limit")? as u32;
    let c = bench_check::check_source(src);
    if !c.ok() {
        return Err(format!("the source does not check: {:?}", c.diagnostics));
    }
    let ir = bench_ir::lower(&c, &["main"]).map_err(|e| e.to_string())?;
    let p = bench_lir::lower::lower(&ir, &["main"]).map_err(|e| e.to_string())?;
    let fid = ir.entries.iter().find(|(n, _)| n == "main").ok_or("no main")?.1;
    let abi = bench_lir::lower::entry_abi(&ir, fid).map_err(|e| e.to_string())?;
    let area = (abi.args_size.next_multiple_of(16), abi.result_size);
    let (roomy, need) = interpret(&p, area, bench_lir::region::DEFAULT_LIMIT)?;
    let mut k = crate::new_compiler();
    let mut traps = 0;
    for limit in [need - 1, need, small] {
        let (want, _) = interpret(&p, area, limit)?;
        k.set_memory_limit(Some(limit));
        let got = compiled(&mut k, &c, &ir)?;
        if (&got.end, got.counts) != (&want.end, want.counts) {
            return Err(format!(
                "at limit {limit}\n want {:?} {:?}\n got  {:?} {:?}",
                want.end, want.counts, got.end, got.counts
            ));
        }
        traps += u32::from(matches!(want.end, End::Trap(..)));
    }
    k.set_memory_limit(None);
    let free = compiled(&mut k, &c, &ir)?;
    if (&free.end, free.counts) != (&roomy.end, roomy.counts) {
        return Err(format!("with the limit taken away the run ended {:?}", free.end));
    }
    Ok(format!("ok need={need} traps={traps}"))
}
