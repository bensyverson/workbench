//! Review probe (revA84): an allocating primitive under every small call-depth limit and recursion depth.

use bench_rt::Engine;
use bench_wasmi::Limits;

/// A primitive that allocates, at the bottom of a recursion, under a grid of call-depth limits and recursion
/// depths: its allocator calls can be the ones that trip wasmi's limit. Whatever happens, the answer is the tree
/// walker's.
#[test]
fn a_depth_limit_tripping_inside_a_primitive_still_answers_as_the_tree_walker() {
    let src = "bench 1\nfn down(n: int, s: String) -> int { if n == 0 { return s.split(\",\").count }\nreturn down(n - 1, s) }\nfn top(n: int) -> int { return down(n, \"a,b,c\") }\n";
    let c = bench_check::check_source(src);
    assert!(c.ok());
    let budget = bench_rt::Budget::default();
    let ir = bench_ir::lower(&c, &["top"]).unwrap();
    let mut fell = 0;
    let mut ran_compiled = 0;
    for n in 0..30i64 {
        let args = || vec![bench_rt::Val::Int(n)];
        let want = {
            let mut p = bench_eval::Program::new(&c, budget).unwrap();
            p.execute("top", args(), budget)
        };
        for depth in 1..60 {
            let mut k = bench_wasmi::compiler_with(Limits {
                call_depth: depth,
                ..Limits::default()
            });
            let ran = k.run(&c, &ir, "top", args(), budget);
            match ran.used {
                bench_wasm::engine::Used::Compiled => ran_compiled += 1,
                _ => fell += 1,
            }
            assert_eq!(
                format!("{:?}", ran.execution.result),
                format!("{:?}", want.result),
                "n {n} depth {depth}: {:?}",
                ran.used
            );
            assert_eq!(ran.execution.counts, want.counts, "n {n} depth {depth}");
        }
    }
    eprintln!("compiled {ran_compiled}, fell back {fell}");
}

/// An ill-typed body: the module parses but must not validate, so it is refused and never run.
#[test]
fn an_ill_typed_module_is_refused_not_run() {
    use bench_wasm::engine::Backend;
    let mut m = vec![0, 0x61, 0x73, 0x6d, 1, 0, 0, 0];
    m.extend([1, 7, 1, 0x60, 2, 0x7f, 0x7f, 1, 0x7f]);
    m.extend([3, 2, 1, 0]);
    m.extend([7, 5, 1, 1, b'e', 0, 0]);
    // f64.const 1.0 ; end (an f64 where i32 is declared)
    let body = [0x00, 0x44, 0, 0, 0, 0, 0, 0, 0xf0, 0x3f, 0x0b];
    m.extend([10, body.len() as u8 + 2, 1, body.len() as u8]);
    m.extend(body);
    let mut b = bench_wasmi::WasmiBackend::new(Limits::default());
    assert_eq!(b.instantiate(&m, 0), Err(-1));
}
