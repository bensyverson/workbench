//! The primitive bridge (`env.rt_prim`): every bench-rt primitive the lowering does not lower
//! natively runs bench-rt's own code on values read from the region, so it counts and traps as
//! bench-eval does. Each program against bench-eval (value, trap kind and span, counts, and with
//! each budget cut one short) with zero live blocks after the result is read out.

use crate::lir_common;
use crate::run_common;

use bench_lir::lower::LirEngine;
use bench_lir::print::print_program;
use bench_rt::{Budget, Engine};
use lir_common::*;
use run_common::*;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

fn same(src: &str) -> String {
    same_program(src, B)
}

#[test]
fn string_primitives_run_through_the_bridge_as_bench_eval_runs_them() {
    bench_lir::lower::force_bridge(true);
    for src in [
        "fn main() -> [String] { return \"a,b,,c\".split(\",\") }",
        "fn main() -> String { let xs = \"x y z\".split(\" \")\nreturn xs.join(\"-\") }",
        "fn main() -> String { return \"  hi  \".trim() }",
        "fn main() -> String { return \"héllo\".slice(1, 3) }",
        "fn main() -> String { return \"ab\".repeat(3) }",
        "fn main() -> String { return \"a-b-c\".replace(\"-\", \"+\") }",
        "fn main() -> bool { return \"hello\".startsWith(\"he\") }",
        "fn main() -> int? { return \"42\".toInt() }",
        "fn main() -> int? { return \"4x2\".toInt() }",
        "fn main() -> [Char] { return \"abc\".chars }",
        "fn main() -> [String] { return \"one  two three\".words() }",
        "fn main() -> int? { return \"hello\".indexOf(\"l\") }",
        "fn main() -> String? { let xs = [\"p\", \"q\"]\nreturn xs.first }",
    ] {
        same(src);
    }
}

#[test]
fn show_and_format_of_numbers_run_through_the_bridge() {
    bench_lir::lower::force_bridge(true);
    for src in [
        "fn main() -> String { let x = 1.5\nreturn \"x = {x}\" }",
        "fn main() -> String { let x = 3\nreturn \"{x} items\" }",
        "fn main() -> String { let x = 2.0 / 3.0\nreturn \"{x:.2}\" }",
        "fn main() -> String { let n = 1234567\nreturn \"{n:,}\" }",
        "fn main() -> String { let b = true\nreturn \"{b}\" }",
    ] {
        same(src);
    }
}

#[test]
fn a_bridged_primitive_in_a_loop_and_in_a_called_function_frees_what_it_made() {
    bench_lir::lower::force_bridge(true);
    for src in [
        "fn parts(s: String) -> int { return s.split(\",\").count }\nfn main() -> int { var n = 0\nfor i in 0..<50 { n = n + parts(\"a,b,c\") }\nreturn n }",
        "fn main() -> String { var out = \"\"\nfor w in \"to be or not\".words() { out = out + w.trim() }\nreturn out }",
        "fn main() -> [String] { var xs: [String] = []\nfor i in 0..<5 { xs.push(\"{i}\") }\nreturn xs }",
    ] {
        same(src);
    }
}

#[test]
fn a_cells_trap_inside_split_reports_bench_evals_kind_and_span() {
    bench_lir::lower::force_bridge(true);
    let src = "fn main() -> int { let xs = \"a,b,c,d,e,f\".split(\",\")\nreturn xs.count }";
    // `same` cuts cells one short of what split charged; the trap must be split's, at its span.
    same(src);
    let tight = Budget { cells: 3, ..B };
    let got = same_program(src, tight);
    assert!(got.contains("trap cells"), "{got}");
}

#[test]
fn repeat_traps_cells_before_it_makes_the_text() {
    bench_lir::lower::force_bridge(true);
    let src = "fn main() -> int { let s = \"abc\".repeat(1000)\nreturn s.chars.count }";
    let got = same_program(src, Budget { cells: 100, ..B });
    assert!(got.contains("trap cells"), "{got}");
}

#[test]
fn the_lowered_program_names_the_bridge_import_and_its_primitive_table() {
    bench_lir::lower::force_bridge(true);
    let c = checked("fn main() -> String { return \"  hi \".trim() + \"a,b\".split(\",\").join(\"\") }");
    let p = lowered(&c, "main").expect("lowers to the IR");
    let e = LirEngine::new(&p, &["main"]).expect("compiles");
    let text = print_program(e.lir());
    assert!(
        text.contains("import i0 env.rt_prim(i32, i32, i32, i32) -> () status"),
        "{text}"
    );
    for name in ["trim", "split", "join"] {
        assert!(
            text.contains(&format!(" {name}(")),
            "no table entry for {name}:\n{text}"
        );
    }
    assert_eq!(e.lir().prims.len(), 3, "one table entry per primitive and types");
}

#[test]
fn a_program_with_no_bridged_primitive_imports_no_bridge() {
    bench_lir::lower::force_bridge(true);
    let c = checked("fn main() -> int { return 1 + 2 }");
    let p = lowered(&c, "main").expect("lowers to the IR");
    let e = LirEngine::new(&p, &["main"]).expect("compiles");
    assert!(e.lir().prims.is_empty());
    assert!(!print_program(e.lir()).contains("rt_prim"));
}

#[test]
fn the_bridge_counts_its_calls_per_primitive() {
    bench_lir::lower::force_bridge(true);
    let c = checked(
        "fn main() -> int { var n = 0\nfor i in 0..<7 { n = n + \"a b\".split(\" \").count }\nreturn n + \" x \".trim().chars.count }",
    );
    let p = lowered(&c, "main").expect("lowers to the IR");
    let mut e = LirEngine::new(&p, &["main"]).expect("compiles").with_checked(&c);
    let run = e.execute("main", Vec::new(), B);
    assert!(run.result.is_ok(), "{:?}", run.result);
    let calls = e.bridge_calls();
    assert!(calls.contains(&("split".to_string(), 7)), "{calls:?}");
    assert!(calls.contains(&("trim".to_string(), 1)), "{calls:?}");
}

#[test]
fn a_bridged_trap_leaves_the_engine_usable_for_the_next_call() {
    bench_lir::lower::force_bridge(true);
    let src = "fn main(n: int) -> int { return \"ab\".repeat(n).chars.count }";
    let c = checked(src);
    let p = lowered(&c, "main").expect("lowers to the IR");
    let mut e = LirEngine::new(&p, &["main"]).expect("compiles").with_checked(&c);
    let small = Budget { cells: 50, ..B };
    let trapped = e.execute("main", vec![bench_rt::Val::Int(100)], small);
    assert!(
        matches!(trapped.result, Err(bench_rt::RunError::Trap(_))),
        "{:?}",
        trapped.result
    );
    let ok = e.execute("main", vec![bench_rt::Val::Int(3)], small);
    let want = tree(&c, "main", vec![bench_rt::Val::Int(3)], small);
    assert!(agree_n(&want, &ok), "{} vs {}", account_n(&want), account_n(&ok));
    assert_eq!(e.live_blocks(), Some(0));
}
