//! The main thread's rulings added to LANGUAGE.md after the checker landed
//! (2026-12-04): each has a passing and a refusing test, as tests/coverage.rs requires.

mod common;

use bench_check::*;

ok!(
    inference_arguments_float_literal_settles_call_ok,
    "decide.inference-arguments",
    "fn f() -> f64 {\nlet b: f64 = min(1, 2.5)\nlet a: f64 = sqrt(2)\nreturn a + b\n}"
);
bad!(
    inference_arguments_float_literal_settles_call_bad,
    "decide.inference-arguments",
    codes::MISMATCH,
    "fn f() -> int {\nlet b: int = min(1, 2.5)\nreturn b\n}"
);

ok!(
    try_needs_failure_ok,
    "decide.try-needs-failure",
    "fn g(x: int) -> int fails {\nif x < 0 { fail(\"negative\") }\nreturn x\n}\nfn f(x: int) -> int fails {\nreturn try g(x)\n}"
);
bad!(
    try_needs_failure_bad,
    "decide.try-needs-failure",
    codes::FAIL_CONTEXT,
    "fn g(x: int) -> int { return x }\nfn f(x: int) -> int fails {\nreturn try g(x)\n}"
);

ok!(
    count_is_a_property_ok,
    "decide.count-is-a-property",
    "fn f(xs: [int]) -> int { return xs.count }"
);
bad!(
    count_is_a_property_bad,
    "decide.count-is-a-property",
    codes::PROPERTY_CALLED,
    "fn f(xs: [int]) -> int { return xs.count() }"
);
