//! One compiled Bench function on the LIR interpreter (the program bench-wasm encodes, after the
//! default pass pipeline), counted: how many times each LIR function is entered, and how many
//! times each `dup`, `drop`, `alloc` and `unique` statement of the generated code runs, by
//! function, heap type and site, with what made the value a site counts.
//!
//!   lir-counts <file.bench> <fn> <args JSON | @file> [--per N] [--top N] [--lowering] [--print <file>]
//!
//! `--lowering` leaves `inline-rc` out of the pipeline, so the counts are of the `dup`, `drop` and
//! `unique` statements the lowering emits (after inline-rc they are inline code, not statements).
//! `--print <file>` also writes the counted program's LIR text there.
//!
//! It counts by instrumenting a copy of the lowered program: a call of a counting import before
//! each counted statement and at each function's entry. The run is checked against the
//! uninstrumented program on bench-lir's own `LirEngine` (same result, same counts), so the
//! instrumentation is shown to change nothing the program does.
use bench_lir::codec::{Codec, write_params};
use bench_lir::interp::{Imports, Returned};
use bench_lir::layout::align_up;
use bench_lir::lower::{LirEngine, entry_abi};
use bench_lir::{Callee, Const, FuncId, Import, Machine, Op, Operand, Program, ScalarTy, Stmt};
use bench_rt::{Budget, Engine};
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Kind {
    Dup,
    Drop,
    Alloc,
    Unique,
}

struct Site {
    func: usize,
    kind: Kind,
    heap: Option<u32>,
    made_by: String,
}

struct Host<'b> {
    bridge: Option<&'b bench_lir::bridge::Bridge>,
    hits: Vec<u64>,
    /// Per counted id: how many times the value was null, and how many times it pointed into the
    /// constants image (immortal: `dup` and `drop` return at once on both).
    null: Vec<u64>,
    immortal: Vec<u64>,
    data: std::ops::Range<i64>,
}

impl Imports for Host<'_> {
    fn bridge(&self) -> Option<&bench_lir::bridge::Bridge> {
        self.bridge
    }
    fn call(&mut self, import: &Import, args: &[Const]) -> Result<Vec<Const>, String> {
        if import.name == "lir_count" {
            let [Const::I32(i), Const::I32(v)] = args else {
                return Err("lir_count takes two i32s".into());
            };
            let i = *i as usize;
            self.hits[i] += 1;
            if *v == 0 {
                self.null[i] += 1;
            } else if self.data.contains(&(*v as u32 as i64)) {
                self.immortal[i] += 1;
            }
            return Ok(vec![]);
        }
        // bench-math's imports, as bench-lir's `host_math` (private to its lowering) serves them.
        use bench_math as m;
        let x: Vec<f64> = args
            .iter()
            .map(|c| match c {
                Const::F64(v) => *v,
                _ => f64::NAN,
            })
            .collect();
        let r = match (import.name.as_str(), x.as_slice()) {
            ("fmod", [x, y]) => x % y,
            ("exp", [x]) => m::exp(*x),
            ("log", [x]) => m::log(*x),
            ("sin", [x]) => m::sin(*x),
            ("cos", [x]) => m::cos(*x),
            ("tan", [x]) => m::tan(*x),
            ("sign", [x]) => m::sign(*x),
            ("roundHalfUp", [x]) => m::round_half_up(*x),
            ("roundHalfAway", [x]) => m::round_half_away(*x),
            ("roundHalfEven", [x]) => m::round_half_even(*x),
            ("atan2", [x, y]) => m::atan2(*x, *y),
            ("pow", [x, y]) => m::pow(*x, *y),
            ("hypot", [x, y]) => m::hypot(*x, *y),
            ("hypot3", [x, y, z]) => m::hypot3(*x, *y, *z),
            _ => return Err(format!("lir-counts serves no import {}", import.name)),
        };
        Ok(vec![Const::F64(r)])
    }
}

/// What wrote local `l` last before `pos` in `block`, as a short phrase; "outside" when the block
/// has no write (a parameter, an enclosing block's local, a loop's carried value).
fn made_by(p: &Program, block: &[Stmt], pos: usize, l: &Operand) -> String {
    let Operand::Local(l) = l else {
        return "a constant".into();
    };
    for s in block[..pos].iter().rev() {
        match s {
            Stmt::Set { dst, op } if dst == l => {
                return match op {
                    Op::Load { offset, .. } => format!("load +{offset}"),
                    Op::Move(Operand::Local(m)) => format!("move l{}", m.0),
                    Op::Move(_) => "move const".into(),
                    Op::Select { .. } => "select".into(),
                    _ => "arith".into(),
                };
            }
            Stmt::Call { dsts, callee, .. } if dsts.contains(l) => {
                return match callee {
                    Callee::Func(f) => format!("call {}", p.funcs[f.0 as usize].name),
                    Callee::Import(i) => format!("import {}", p.imports[i.0 as usize].name),
                };
            }
            Stmt::Alloc { dst, .. } if dst == l => return "alloc".into(),
            Stmt::Unique { dst, .. } if dst == l => return "unique".into(),
            _ => {}
        }
    }
    format!("outside (l{})", l.0)
}

/// A copy of `p` with a counting call at each generated (non-`rt_`) function's entry and before
/// each counted statement of one; returns the sites, indexed after the functions. A runtime
/// function (`rt_`) is counted where it is called (a `Call`, or the `dup`, `drop`, `alloc` and
/// `unique` statements that are calls of it), never at its entry: the codec runs `rt_alloc` with
/// no imports while it writes the arguments, so a count inside the allocator would fail there.
fn instrument(p: &Program) -> (Program, Vec<Site>) {
    let mut q = p.clone();
    let counter = q.add_import(Import {
        module: "env".into(),
        name: "lir_count".into(),
        params: vec![ScalarTy::I32, ScalarTy::I32],
        results: vec![],
        status: false,
    });
    let nf = q.funcs.len();
    // `v` is the pointer a `dup` or `drop` is given, else -1.
    let count_of = |i: usize, v: Operand| Stmt::Call {
        dsts: vec![],
        callee: Callee::Import(counter),
        args: vec![Operand::Const(Const::I32(i as i32)), v],
    };
    let none = Operand::Const(Const::I32(-1));
    let count = |i: usize| count_of(i, none);
    let rt = p.runtime.clone().expect("the runtime");
    let is_rt = |f: usize| p.funcs[f].name.starts_with("rt_");
    let mut sites = Vec::new();
    for fi in 0..nf {
        let generated = !is_rt(fi);
        // The allocator's own calls run under the codec, with no imports.
        let quiet = fi == rt.alloc.0 as usize || fi == rt.alloc_raw.0 as usize;
        let body = q.funcs[fi].body.0 as usize;
        for bi in 0..q.funcs[fi].blocks.len() {
            let old = std::mem::take(&mut q.funcs[fi].blocks[bi]);
            let mut new = Vec::with_capacity(old.len() + 1);
            if bi == body && generated {
                new.push(count(fi));
            }
            for (pos, s) in old.iter().enumerate() {
                let callee = match s {
                    Stmt::Call {
                        callee: Callee::Func(f),
                        ..
                    } if is_rt(f.0 as usize) => Some(*f),
                    Stmt::Dup(_) => Some(rt.dup),
                    Stmt::Drop { .. } => Some(rt.drop),
                    Stmt::Alloc { .. } => Some(rt.alloc),
                    Stmt::Unique { heap, .. } => rt.unique.get(heap.0 as usize).copied(),
                    _ => None,
                };
                let ptr = match s {
                    Stmt::Dup(v) | Stmt::Drop { value: v, .. } => *v,
                    _ => none,
                };
                if let (false, Some(f)) = (quiet, callee) {
                    new.push(count_of(f.0 as usize, ptr));
                }
                let hit = match s {
                    Stmt::Dup(v) => Some((Kind::Dup, None, made_by(p, &old, pos, v))),
                    Stmt::Drop { value, heap } => Some((Kind::Drop, Some(heap.0), made_by(p, &old, pos, value))),
                    Stmt::Alloc { .. } => Some((Kind::Alloc, None, String::new())),
                    Stmt::Unique { value, heap, .. } => {
                        Some((Kind::Unique, Some(heap.0), made_by(p, &old, pos, value)))
                    }
                    _ => None,
                };
                if let (true, Some((kind, heap, made_by))) = (generated, hit) {
                    new.push(count_of(nf + sites.len(), ptr));
                    sites.push(Site {
                        func: fi,
                        kind,
                        heap,
                        made_by,
                    });
                }
                new.push(s.clone());
            }
            q.funcs[fi].blocks[bi] = new;
        }
    }
    (q, sites)
}

fn flag(args: &mut Vec<String>, name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    let v = args.get(i + 1).cloned();
    args.drain(i..(i + 2).min(args.len()));
    v
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let per: f64 = flag(&mut args, "--per").map_or(1.0, |v| v.parse().expect("--per N"));
    let top: usize = flag(&mut args, "--top").map_or(25, |v| v.parse().expect("--top N"));
    let print_to = flag(&mut args, "--print");
    let lowering = match args.iter().position(|a| a == "--lowering") {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    };
    let [file, name, given] = &args[..] else {
        eprintln!(
            "usage: lir-counts <file.bench> <fn> <args JSON | @file> [--per N] [--top N] [--lowering] [--print <file>]"
        );
        std::process::exit(2);
    };
    let src = std::fs::read_to_string(file).expect("the Bench file");
    let given = match given.strip_prefix('@') {
        Some(path) => std::fs::read_to_string(path).expect("the args file"),
        None => given.clone(),
    };
    let ck = bench_check::check_source(&src);
    let prog = bench_eval::Program::new(&ck, Budget::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let sig = prog.signature(name).expect("the function");
    let Ok(wb_base::Value::Array(given)) = wb_base::parse(&given) else {
        panic!("the arguments are not a JSON array")
    };
    let vals: Vec<_> = given
        .iter()
        .zip(&sig.params)
        .map(|(g, (_, ty))| bench_eval::json::json_to_val(&ck, *ty, g).expect("an argument"))
        .collect();
    let ir = bench_ir::lower(&ck, &[name.as_str()]).unwrap_or_else(|e| panic!("{e:?}"));
    let pipeline: Vec<_> = bench_lir::pass::default_pipeline()
        .into_iter()
        .filter(|p| !lowering || p.name != bench_lir::pass::INLINE_RC.name)
        .collect();
    let lir = bench_lir::lower::lower_with(&ir, &[name.as_str()], bench_lir::region::DATA_BASE, &pipeline)
        .unwrap_or_else(|e| panic!("{e}"));
    let budget = Budget {
        steps: 100_000_000_000,
        depth: 372,
        cells: 100_000_000_000,
    };

    if let Some(path) = &print_to {
        std::fs::write(path, bench_lir::print::print_program(&lir)).expect("the --print file");
    }
    // The reference: the uninstrumented program on bench-lir's own engine.
    let lir = Rc::new(lir);
    let mut e = LirEngine::from_lowered(&ir, lir.clone()).with_checked(&ck);
    let want = e.execute(name, vals.clone(), budget);

    // The instrumented run, driven as LirEngine drives the entry wrapper.
    let (q, sites) = instrument(&lir);
    let fid = ir.entries.iter().find(|(n, _)| n == name).expect("an entry").1;
    let abi = entry_abi(&ir, fid).expect("the entry's ABI");
    let wrapper = q.find_func(&format!("entry${name}")).expect("the wrapper");
    let codec = Codec {
        types: &ir.types,
        params: &ir.params,
    };
    let bridge = (!q.prims.is_empty()).then(|| bench_lir::bridge::Bridge::new(&ir, &q));
    let mut host = Host {
        bridge: bridge.as_ref(),
        hits: vec![0; q.funcs.len() + sites.len()],
        null: vec![0; q.funcs.len() + sites.len()],
        immortal: vec![0; q.funcs.len() + sites.len()],
        data: {
            let lo = bench_lir::region::DATA_BASE as i64;
            lo..lo + q.data.len() as i64
        },
    };
    let mut m = Machine::new(&q);
    m.begin(budget);
    write_params(&mut m, &q.params, &[]).expect("params");
    let res_off = align_up(abi.args_size, 16);
    let base = m.region_mut().chunk(res_off + abi.result_size + 16).expect("a chunk");
    let res_at = base + res_off;
    m.region_mut().write_u32(base, vals.len() as u32);
    for (v, (ty, off)) in vals.iter().zip(&abi.params) {
        codec.write(&mut m, *ty, v, base + off).expect("an argument written");
    }
    let run = m.call(
        wrapper,
        &[Const::I32(base as i32), Const::I32(res_at as i32)],
        &mut host,
    );
    let got = match &run {
        Ok(Returned::Value(_)) => format!("{:?}", codec.read(&m, abi.result.0, res_at + abi.result.1)),
        other => format!("{other:?}"),
    };
    let same_value = matches!(&want.result, Ok(bench_rt::Outcome::Value(v)) if format!("{:?}", Some(v)) == got);
    let same_counts = m.region().counts() == want.counts;
    println!(
        "{file} {name}: steps {}, cells {}",
        want.counts.steps, want.counts.cells
    );
    println!(
        "instrumented run agrees with LirEngine: value {same_value}, counts {same_counts}{}",
        if same_value && same_counts {
            ""
        } else {
            "   <-- the figures below are not trustworthy"
        }
    );
    let nf = q.funcs.len();
    let hits = &host.hits;
    let scale = |n: u64| n as f64 / per;
    let heap_name = |h: Option<u32>| match h {
        Some(h) => format!("h{h} {}", ir.types.show(lir.heaps[h as usize].ty)),
        None => "-".into(),
    };

    let rt = lir.runtime.clone().expect("the runtime");
    let named = |f: FuncId| hits[f.0 as usize];
    let total = |k: Kind| -> u64 {
        sites
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind == k)
            .map(|(i, _)| hits[nf + i])
            .sum()
    };
    println!("\nper {per} unit(s):");
    println!(
        "  generated code: dup {:.1}, drop {:.1}, alloc {:.1}, unique {:.1}",
        scale(total(Kind::Dup)),
        scale(total(Kind::Drop)),
        scale(total(Kind::Alloc)),
        scale(total(Kind::Unique))
    );
    println!(
        "  runtime entries: rt_dup {:.1}, rt_drop {:.1}, rt_alloc {:.1}, rt_free {:.1}, rt_grow {:.1}",
        scale(named(rt.dup)),
        scale(named(rt.drop)),
        scale(named(rt.alloc)),
        scale(named(rt.free)),
        scale(named(rt.grow)),
    );
    if let Some(rel) = lir.find_func("rt_release") {
        println!(
            "  rt_release {:.1} (from rt_drop and the rt_kids_ walks)",
            scale(named(rel))
        );
    }
    for (what, f) in [("rt_dup", rt.dup), ("rt_drop", rt.drop)] {
        let i = f.0 as usize;
        println!(
            "  {what} given null {:.1}, an immortal constant {:.1}, a counted block {:.1}",
            scale(host.null[i]),
            scale(host.immortal[i]),
            scale(hits[i] - host.null[i] - host.immortal[i])
        );
    }

    println!("\nfunctions by calls (a generated one at its entry, a runtime one at its call sites; top {top}):");
    let mut fs: Vec<(u64, usize)> = (0..nf).map(|i| (hits[i], i)).filter(|x| x.0 > 0).collect();
    fs.sort_by(|a, b| b.cmp(a));
    for (n, i) in fs.iter().take(top) {
        println!("  {:>12.1}  {}", scale(*n), q.funcs[*i].name);
    }

    println!("\ndup and drop by function and heap type (top {top}):");
    println!(
        "  {:>12}  {:>8} {:>8}  kind   function / heap type",
        "count", "null", "immortal"
    );
    let mut by: BTreeMap<(usize, Kind, Option<u32>), (u64, u64, u64)> = BTreeMap::new();
    for (i, s) in sites.iter().enumerate() {
        if matches!(s.kind, Kind::Dup | Kind::Drop) {
            let e = by.entry((s.func, s.kind, s.heap)).or_default();
            e.0 += hits[nf + i];
            e.1 += host.null[nf + i];
            e.2 += host.immortal[nf + i];
        }
    }
    let mut by: Vec<_> = by.into_iter().filter(|x| x.1.0 > 0).collect();
    by.sort_by(|a, b| b.1.0.cmp(&a.1.0));
    for ((f, k, h), (n, z, c)) in by.iter().take(top) {
        println!(
            "  {:>12.1}  {:>8.1} {:>8.1}  {:<6} {:<28} {}",
            scale(*n),
            scale(*z),
            scale(*c),
            format!("{k:?}"),
            q.funcs[*f].name,
            heap_name(*h)
        );
    }

    println!("\ndup and drop by what made the value (top {top}):");
    let mut why: BTreeMap<(Kind, String), u64> = BTreeMap::new();
    for (i, s) in sites.iter().enumerate() {
        if matches!(s.kind, Kind::Dup | Kind::Drop) {
            let made = s.made_by.split(" (").next().unwrap_or("").to_string();
            *why.entry((s.kind, made)).or_default() += hits[nf + i];
        }
    }
    let mut why: Vec<_> = why.into_iter().filter(|x| x.1 > 0).collect();
    why.sort_by(|a, b| b.1.cmp(&a.1));
    for ((k, made), n) in why.iter().take(top) {
        println!("  {:>12.1}  {:<6} {made}", scale(*n), format!("{k:?}"));
    }

    println!("\nhottest sites (top {top}): count, null, immortal, kind, function#site, heap type, made by");
    let mut hot: Vec<(u64, usize)> = (0..sites.len())
        .map(|i| (hits[nf + i], i))
        .filter(|x| x.0 > 0)
        .collect();
    hot.sort_by(|a, b| b.cmp(a));
    for (n, i) in hot.iter().take(top) {
        let s = &sites[*i];
        println!(
            "  {:>12.1}  {:>8.1} {:>8.1}  {:<6} {}#{} {}  {}",
            scale(*n),
            scale(host.null[nf + *i]),
            scale(host.immortal[nf + *i]),
            format!("{:?}", s.kind),
            q.funcs[s.func].name,
            i,
            heap_name(s.heap),
            s.made_by
        );
    }
}
