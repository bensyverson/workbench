//! The backend itself, without a Bench program: its chunks and regions, its instantiation and table,
//! its limits and its failure paths, through the `Backend` trait the engine drives, plus the end-to-end
//! behaviors that exist only here (a limit that stops compiled code, the imports of every math function).

use bench_lir::Mem;
use bench_wasm::engine::{Backend, Used, Why};
use bench_wasmi::{Limits, WasmiBackend};

fn backend() -> WasmiBackend {
    WasmiBackend::new(Limits::default())
}

fn small(memory_bytes: u64) -> WasmiBackend {
    WasmiBackend::new(Limits {
        memory_bytes,
        ..Limits::default()
    })
}

// ---- chunks ----

#[test]
fn chunks_are_zeroed_aligned_distinct_and_writable() {
    let mut b = backend();
    let a = b.state_alloc(100).expect("a state chunk");
    let r = b.run_chunk(64 << 10).expect("a run chunk");
    // The arena starts at 16, the interpreter's null guard (arena::BASE), so no chunk is below it.
    assert!(a >= 16 && r >= 16 && a.is_multiple_of(16) && r.is_multiple_of(16));
    assert!(a + 112 <= r || r + (64 << 10) <= a, "ranges overlap: {a} {r}");
    assert_eq!(b.read_bytes(a, 100), Some(vec![0; 100]));
    b.write_bytes(a, &[7; 100]).unwrap();
    assert_eq!(b.read_bytes(a, 100), Some(vec![7; 100]));
    b.store(Mem::I64, r, 0x0102_0304_0506_0708).unwrap();
    assert_eq!(b.load(Mem::I64, r), Some(0x0102_0304_0506_0708));
    assert_eq!(b.read_bytes(r, 2), Some(vec![8, 7]), "little-endian, as wasm");
}

#[test]
fn a_freed_chunk_is_reused_and_comes_back_zeroed() {
    let mut b = backend();
    let a = b.state_alloc(256).unwrap();
    b.write_bytes(a, &[9; 256]).unwrap();
    b.state_free(a);
    let again = b.state_alloc(256).unwrap();
    assert_eq!(again, a, "the freed range is the first that fits");
    assert_eq!(
        b.read_bytes(again, 256),
        Some(vec![0; 256]),
        "reuse must not leak the old bytes"
    );
}

#[test]
fn run_free_frees_the_runs_chunks_and_not_a_modules_state() {
    let mut b = backend();
    let state = b.state_alloc(64).unwrap();
    b.write_bytes(state, &[5; 64]).unwrap();
    let run = b.run_chunk(1 << 16).unwrap();
    b.run_free();
    assert_eq!(b.read_bytes(state, 64), Some(vec![5; 64]), "state survives a run's end");
    assert_eq!(b.run_chunk(1 << 16), Some(run), "the run's range is free again");
}

#[test]
fn a_regions_chunks_outlive_every_run_free_until_the_region_is_freed() {
    let mut b = backend();
    let id = b.region_open();
    assert!(id > 0, "a backend with regions answers a nonzero id");
    assert_ne!(b.region_open(), id);
    b.region_select(id);
    let kept = b.run_chunk(1 << 16).unwrap();
    b.write_bytes(kept, &[3; 32]).unwrap();
    b.region_select(0);
    let plain = b.run_chunk(1 << 16).unwrap();
    b.run_free();
    assert_eq!(
        b.read_bytes(kept, 32),
        Some(vec![3; 32]),
        "the region's chunk survives run_free"
    );
    assert_eq!(b.run_chunk(1 << 16), Some(plain), "the run's own was freed");
    b.run_free();
    b.region_free(id);
    assert_eq!(
        b.run_chunk(1 << 16),
        Some(kept.min(plain)),
        "the region's range is free after region_free"
    );
}

#[test]
fn memory_grows_for_big_chunks_and_a_request_past_the_limit_is_refused_without_harm() {
    let mut b = small(4 << 20);
    let big = b.run_chunk(3 << 20).expect("grows past the starting 2 MiB");
    b.store(Mem::I32, big + (3 << 20) - 4, 0xdead_beef).unwrap();
    assert_eq!(b.load(Mem::I32, big + (3 << 20) - 4), Some(0xdead_beef));
    assert_eq!(b.run_chunk(2 << 20), None, "past the 4 MiB limit");
    assert_eq!(
        b.state_alloc(u32::MAX),
        None,
        "a length that cannot be rounded is refused"
    );
    assert!(b.run_chunk(512 << 10).is_some(), "a refusal leaves the arena usable");
    b.run_free();
    assert!(b.run_chunk(3 << 20).is_some(), "freed memory is available again");
}

#[test]
fn reads_and_writes_outside_the_memory_are_refused_not_wrapped() {
    let mut b = backend();
    let end = 32 * 65_536;
    assert_eq!(b.load(Mem::I32, end - 2), None);
    assert_eq!(
        b.read_bytes(u32::MAX - 1, 8),
        None,
        "an address plus a length that overflows u32"
    );
    assert_eq!(b.write_bytes(end - 1, &[1, 2]), None);
    assert_eq!(b.store(Mem::I64, end - 4, 1), None);
    assert_eq!(
        b.read_bytes(end - 4, 4),
        Some(vec![0; 4]),
        "the last bytes are readable"
    );
}

// ---- modules, by hand ----

/// `(module (import "env" "memory" (memory 0)) (import "env" <second> (global i32)) (func (export "e") (param i32 i32) (result i32) <body>))`.
fn module(second_import: &str, body: &[u8]) -> Vec<u8> {
    assert_eq!(second_import.len(), 5);
    let mut m = vec![0, 0x61, 0x73, 0x6d, 1, 0, 0, 0];
    m.extend([1, 7, 1, 0x60, 2, 0x7f, 0x7f, 1, 0x7f]);
    m.extend([2, 28, 2, 3]);
    m.extend(b"env");
    m.push(6);
    m.extend(b"memory");
    m.extend([2, 0, 0, 3]);
    m.extend(b"env");
    m.push(5);
    m.extend(second_import.as_bytes());
    m.extend([3, 0x7f, 0]);
    m.extend([3, 2, 1, 0]);
    m.extend([7, 5, 1, 1, b'e', 0, 0]);
    let mut code = vec![0];
    code.extend(body);
    code.push(0x0b);
    m.extend([10, code.len() as u8 + 2, 1, code.len() as u8]);
    m.extend(code);
    m
}

/// Returns its first argument.
fn identity() -> Vec<u8> {
    module("block", &[0x20, 0])
}

#[test]
fn a_module_instantiates_into_the_table_and_its_entry_runs() {
    let mut b = backend();
    let slot = b.instantiate(&identity(), 4096).expect("instantiates");
    assert_eq!(b.call_entry(slot, 41, 0), Some(41));
}

#[test]
fn released_slots_are_reused_by_the_next_module_and_a_stale_slot_answers_nothing() {
    let mut b = backend();
    let first = b.instantiate(&identity(), 4096).unwrap();
    let second = b.instantiate(&identity(), 4096).unwrap();
    assert_eq!(second, first + 1);
    b.release(first, 1);
    assert_eq!(b.call_entry(first, 1, 0), None, "a released slot calls nothing");
    assert_eq!(b.instantiate(&identity(), 4096), Ok(first), "the hole is reused");
    assert_eq!(b.call_entry(first, 2, 0), Some(2));
    b.release(second, 1);
    b.release(first, 1);
    assert_eq!(
        b.instantiate(&identity(), 4096),
        Ok(0),
        "a table with nothing in it starts over"
    );
    assert_eq!(b.call_entry(99, 0, 0), None, "a slot never made");
}

#[test]
fn a_module_that_wants_an_import_the_host_lacks_is_refused_as_missing_and_bad_bytes_as_a_failure() {
    let mut b = backend();
    assert_eq!(b.instantiate(&module("blork", &[0x20, 0]), 0), Err(-2));
    assert_eq!(b.instantiate(b"not wasm", 0), Err(-1));
    let mut cut = identity();
    cut.truncate(cut.len() - 3);
    assert_eq!(b.instantiate(&cut, 0), Err(-1), "a module that does not validate");
    assert!(
        b.instantiate(&identity(), 0).is_ok(),
        "refusals leave the backend usable"
    );
}

#[test]
fn a_trap_is_a_none_and_the_next_call_runs() {
    let mut b = backend();
    let boom = b.instantiate(&module("block", &[0x00]), 0).unwrap();
    let fine = b.instantiate(&identity(), 0).unwrap();
    assert_eq!(b.call_entry(boom, 1, 2), None, "unreachable traps");
    assert_eq!(b.call_entry(fine, 5, 0), Some(5));
}

#[test]
fn the_call_depth_limit_stops_runaway_recursion_as_a_trap() {
    // (func (param i32 i32) (result i32) local.get 0 local.get 1 call 0)
    let mut b = WasmiBackend::new(Limits {
        call_depth: 100,
        ..Limits::default()
    });
    let forever = b
        .instantiate(&module("block", &[0x20, 0, 0x20, 1, 0x10, 0]), 0)
        .unwrap();
    let fine = b.instantiate(&identity(), 0).unwrap();
    assert_eq!(b.call_entry(forever, 1, 2), None);
    assert_eq!(
        b.call_entry(fine, 8, 0),
        Some(8),
        "wasmi's stack is reset after the trap"
    );
}

// ---- end to end ----

/// A depth the engine's depth rule lets run compiled, on a backend whose own stack is cut short: wasmi traps, the
/// engine calls that a throw (as V8's `RangeError`), reruns on the IR interpreter and answers as bench-eval does; the
/// next program still runs compiled.
#[test]
fn a_run_that_hits_the_backends_stack_limit_reruns_on_the_ir_interpreter() {
    let src = "bench 1\nfn down(n: int) -> int { if n == 0 { return 0 }\nreturn down(n - 1) + 1 }\nfn main() -> int { return down(300) }\nfn two() -> int { return 2 }\n";
    let c = bench_check::check_source(src);
    assert!(c.ok());
    let budget = bench_rt::Budget::default();
    let want = {
        use bench_rt::Engine;
        let mut p = bench_eval::Program::new(&c, budget).unwrap();
        p.execute("main", vec![], budget)
    };
    let mut k = bench_wasmi::compiler_with(Limits {
        call_depth: 40,
        ..Limits::default()
    });
    let ir = bench_ir::lower(&c, &["main", "two"]).unwrap();
    let ran = k.run(&c, &ir, "main", vec![], budget);
    assert_eq!(ran.used, Used::Interpreted(Why::Threw));
    assert_eq!(format!("{:?}", ran.execution.result), format!("{:?}", want.result));
    assert_eq!(ran.execution.counts, want.counts);
    let again = k.run(&c, &ir, "two", vec![], budget);
    assert_eq!(again.used, Used::Compiled, "the backend is usable after a trap");
}

/// A heap bigger than the memory the host will give: the allocator's refusal is the trap `memory`, at the
/// site of the Bench operation that wanted the memory (here a native `repeat`), not a fallback to the
/// interpreter, and the same compiler runs the next program. The tree walker has no memory model, so it is
/// excused from this one trap: it runs the program to the end. (The page's memory grows to 4 GiB before this
/// happens; the default here is 2 GiB, so a program that needs between the two differs: see the README.)
#[test]
fn a_program_that_outgrows_the_memory_limit_traps_memory_at_its_site_and_the_compiler_lives_on() {
    let src = "bench 1\nfn main() -> int { let s = \"abcdefgh\".repeat(300000)\nif s == \"\" { return 0 }\nreturn 7 }\nfn two() -> int { return 2 }\n";
    let c = bench_check::check_source(src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let ir = bench_ir::lower(&c, &["main", "two"]).unwrap();
    let budget = bench_rt::Budget {
        steps: 100_000_000,
        cells: 100_000_000,
        ..bench_rt::Budget::default()
    };
    let mut k = bench_wasmi::compiler_with(Limits {
        memory_bytes: 2 << 20,
        ..Limits::default()
    });
    let ran = k.run(&c, &ir, "main", vec![], budget);
    assert_eq!(ran.used, Used::Compiled);
    let Err(bench_rt::RunError::Trap(t)) = &ran.execution.result else {
        panic!("a memory trap: {:?}", ran.execution.result);
    };
    let needle = "\"abcdefgh\".repeat(300000)";
    let start = src.find(needle).unwrap();
    assert_eq!(
        (t.kind, t.span.start, t.span.end, t.function.as_str()),
        (bench_rt::TrapKind::Memory, start, start + needle.len(), "main")
    );
    let after = k.run(&c, &ir, "two", vec![], budget);
    assert_eq!(
        (after.used, format!("{:?}", after.execution.result)),
        (Used::Compiled, "Ok(Value(Int(2)))".to_string())
    );
    let roomy = bench_wasmi::compiler().run(&c, &ir, "main", vec![], budget);
    assert_eq!(roomy.used, Used::Compiled);
    assert_eq!(format!("{:?}", roomy.execution.result), "Ok(Value(Int(7)))");
    // The exception, and only it: bench-eval has no memory model.
    let tree = {
        use bench_rt::Engine;
        bench_eval::Program::new(&c, budget)
            .unwrap()
            .execute("main", vec![], budget)
    };
    assert_eq!(format!("{:?}", tree.result), "Ok(Value(Int(7)))");
}

/// Every function bench-math brings runs through its import and agrees with bench-eval (the page's `bench_math_*` exports).
#[test]
fn every_math_import_is_defined_and_agrees_with_bench_eval() {
    let src = "bench 1\nfn f(x: f64, y: f64) -> (f64, f64, f64, f64, f64, f64, f64, f64, f64, f64, f64, f64, f64, f64, f64, f64, f64) {\n  return (exp(x), log(y), sin(x), cos(x), tan(x), sign(x - y), roundHalfUp(x - 2.5), roundHalfAway(x - 2.5), roundHalfEven(x - 2.5), atan2(x, y), pow(x, y), hypot(x, y), hypot(x, y, 2.0), x % y, asin(x / 8.0), acos(x / 8.0), cbrt(y))\n}\n";
    for args in ["[0.5, 3.0]", "[3.5, 1.25]", "[-2.5, 7.0]", "[1e300, 3.0]"] {
        let got = crate::common::ask(src, "f", &format!("\"args\": {args}"));
        assert!(got.starts_with("ok compiled"), "{args}: {got}");
    }
}
