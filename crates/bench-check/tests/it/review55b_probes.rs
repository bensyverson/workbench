//! rev55b's regressions for 3f837d40 (workbench handles, frames, tags): the handle machinery must
//! not change an ordinary Bench file.

use crate::common;

use bench_check::*;
use common::*;

/// Only a handle, a part or a slider picks a union's case bare (`[wb.bare-handles]`); any other
/// value stays a mismatch, as in every Bench file before handles. (It was accepted in a list, a
/// `let` annotation and a `return`, and a bare literal evaluated to the wrong value.)
#[test]
fn r01_a_plain_value_never_picks_a_union_case() {
    let s = MemorySources::new();
    for t in [
        "bench 1\nunion U { a(x: f64), b }\nfn f(us: [U]) -> int { return 1 }\nfn g() -> int { return f([2.5, 1.0]) }\n",
        "bench 1\nunion U { a(x: f64), b }\nfn g() -> int { let u: U = 2.5\nreturn 1 }\n",
        "bench 1\nunion U { a(x: f64), b }\nfn g() -> U { return 2.5 }\n",
        "bench 1\nunion U { a(x: f64), b }\nfn g(v: f64) -> U { return v }\n",
    ] {
        let c = check("main.bench", t, &s);
        assert!(
            c.diagnostics.iter().any(|d| d.diagnostic.code == "A007"),
            "expected A007 for:\n{t}\ngot {}",
            describe(&c)
        );
    }
}

/// The handle types are the kit's, written only in a workbench file or the `workbench` package;
/// elsewhere `Value`, `Field`, `Frame`, `In`, `Out` and `Part` are unknown types, so a forgotten
/// declaration is still refused.
#[test]
fn r02_handle_type_names_are_unknown_outside_workbench_files() {
    let s = MemorySources::new();
    for t in [
        "bench 1\nfn f(r: Value) -> int { return 1 }\n",
        "bench 1\nrecord R { p: Part }\n",
        "bench 1\nfn f(r: In) -> int { return 1 }\n",
        "bench 1\nfn f(r: Out) -> int { return 1 }\n",
        "bench 1\nfn f(r: Frame) -> int { return 1 }\n",
        "bench 1\nfn f(r: Field<f64>) -> int { return 1 }\n",
    ] {
        let c = check("main.bench", t, &s);
        assert!(
            c.diagnostics
                .iter()
                .any(|d| d.diagnostic.code == "A002" || d.diagnostic.code == "A059"),
            "expected A002 (no such type) or A059 (not a typed kind) for:\n{t}\ngot {}",
            describe(&c)
        );
    }
    // In a workbench file they are the kit's.
    let c = check(
        "main.bench",
        "bench 1\nuse \"workbench\" { Workbench }\nfn f(r: Frame) -> int { return 1 }\n",
        &s,
    );
    assert!(
        !c.diagnostics.iter().any(|d| d.diagnostic.code == "A002"),
        "{}",
        describe(&c)
    );
}
