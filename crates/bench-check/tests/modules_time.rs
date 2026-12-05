//! MODULES.md "Programs" (`program.file`, `program.no-kind-import`) and "Build time and run time"
//! (`time.pure`, `time.frozen`, `time.capture-module`): the parts a check can see. What happens
//! when (`time.build`, `time.run`) and what a lambda copies in (`time.capture`) are the lowering's
//! and the build-time evaluator's.

mod common;

use bench_check::*;

/// A module with a builder of numbers and one name kind.
const MODULE: &str =
    "name Col\npub builder B { t: [int], f: (int) -> int, c: [Col: (f64) -> f64] }\npub language B {}\n";

// ---- [program.file] one file may hold several Programs, and the lets and functions they use ----
ok_files!(
    program_file_ok,
    "program.file",
    "use \"m.bench\" { B }\nlet K: int = 3\nfn double(x: int) -> int { return x * 2 }\npub let a = B().t(1).f((x) => double(x))\npub let b = B().t(K).f((x) => x + K)",
    &[("m.bench", MODULE)]
);
bad_files!(
    program_file_bad,
    "program.file",
    codes::DUPLICATE_DECL,
    "use \"m.bench\" { B }\npub let a = B().t(1).f((x) => x)\npub let a = B().t(2).f((x) => x)",
    &[("m.bench", MODULE)]
);

// ---- [program.no-kind-import] a Program writes its names bare, importing only the builder ----
ok_files!(
    program_no_kind_import_ok,
    "program.no-kind-import",
    "use \"m.bench\" { B }\npub let a = B().c(x, (v) => v).c(y, (v) => v * 2.0).t(1).f((n) => n)",
    &[("m.bench", MODULE)]
);
bad_files!(
    program_no_kind_import_bad,
    "program.no-kind-import",
    codes::UNKNOWN_NAME,
    "use \"m.bench\" { B }\nlet x0 = x\npub let a = B().t(1).f((n) => n)",
    &[("m.bench", MODULE)]
);

// ---- [time.pure] a lambda changes nothing outside itself: it returns what it would change ----
ok!(
    time_pure_ok,
    "time.pure",
    "builder B { f: (int) -> int }\npub let p = B().f((x) => x + 1)"
);
bad!(
    time_pure_bad,
    "time.pure",
    codes::ASSIGN_CAPTURED,
    "fn f() -> int {\n  var total = 0\n  let add = (x: int) => { total += x }\n  add(1)\n  return total\n}"
);

// ---- [time.frozen] a builder value never changes once built ----
ok!(
    time_frozen_ok,
    "time.frozen",
    "builder B { t: [int] }\nfn first(p: B) -> int { return p.t[0] }\npub let p = B().t(1)"
);
bad!(
    time_frozen_bad,
    "time.frozen",
    codes::NOT_ASSIGNABLE,
    "builder B { t: [int] }\nfn f(p: B) { p.t.push(2) }"
);

// ---- [time.capture-module] a module function's lambda reads whatever is in scope there ----
ok!(
    time_capture_module_ok,
    "time.capture-module",
    "fn keep(xs: [int], lo: int) -> [int] { return xs.filter((x) => x > lo) }"
);
bad!(
    time_capture_module_bad,
    "time.capture-module",
    codes::UNKNOWN_NAME,
    "fn keep(xs: [int]) -> [int] { return xs.filter((x) => x > lo) }"
);
