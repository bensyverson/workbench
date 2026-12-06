//! The flow pass inside a `language` block: every hook body gets narrowing, definite assignment
//! and `try` marking, as a top-level function does (chk53, HuGXBr).

use crate::common;

use bench_check::*;
use common::*;

const HEAD: &str = "name Op\nunion Problem { loop(at: int), empty }\npub builder B { title: String, op: [new Op] }\nrecord State { n: int, label: String = \"\" }\nfn risky(n: int) -> int fails { if n < 0 { fail(\"neg\") }\nreturn n }\n";

/// The six hooks, each with its own `{<hook>}` slot for statements run before its result.
fn block(hook: &str, stmts: &str) -> String {
    let slot = |name: &str| if name == hook { stmts } else { "" };
    format!(
        "{HEAD}pub language B {{\nfn check(p: B) -> [Problem] {{ {c}\nreturn [] }}\nfn describe(e: Problem) -> Report {{ {d}\nreturn Report(message: \"x\") }}\nfn clock(p: B) -> Clock {{ {k}\nreturn .frame }}\nfn init(p: B) -> State {{ {i}\nreturn State(n: 0) }}\nfn step(st: inout State, p: B) {{ {s}\nst.n += 1 }}\nfn text(st: State, p: B) -> String {{ {t}\nreturn p.title }}\n}}",
        c = slot("check"),
        d = slot("describe"),
        k = slot("clock"),
        i = slot("init"),
        s = slot("step"),
        t = slot("text"),
    )
}

const NARROW_BAD: &str = "let x: int? = none\nlet y: int = x";
const NARROW_OK: &str = "let x: int? = none\nif x != none { let y: int = x }";
const DEFINITE_BAD: &str = "let z: int\nlet w = z + 1";
const DEFINITE_OK: &str = "let z: int\nz = 1\nlet w = z + 1";
const TRY_BAD: &str = "let v = risky(1)";
const MISSING_OK: &str = "let v = 1";

macro_rules! per_hook {
    ($($name:ident: $hook:literal,)*) => {
        $(
            mod $name {
                use super::*;

                #[test]
                fn narrowing_refused() {
                    let _rule = "absent.narrowing";
                    refuses(&block($hook, NARROW_BAD), codes::NOT_NARROWED);
                    accepts(&block($hook, NARROW_OK));
                }

                #[test]
                fn definite_assignment_refused() {
                    let _rule = "settle.definite";
                    refuses(&block($hook, DEFINITE_BAD), codes::NOT_ASSIGNED);
                    accepts(&block($hook, DEFINITE_OK));
                }

                #[test]
                fn try_marking_refused() {
                    let _rule = "fail.must-mark";
                    refuses(&block($hook, TRY_BAD), codes::UNMARKED_FAILURE);
                    accepts(&block($hook, MISSING_OK));
                }
            }
        )*
    };
}

per_hook! {
    in_check: "check",
    in_describe: "describe",
    in_clock: "clock",
    in_init: "init",
    in_step: "step",
    in_text: "text",
}

// A hook's local ids follow the hooks before it: a finding in a later hook names its own local.
#[test]
fn a_later_hook_is_not_confused_by_an_earlier_ones_locals() {
    let _rule = "absent.narrowing";
    let c = refuses(&block("text", NARROW_BAD), codes::NOT_NARROWED);
    assert_eq!(
        c.diagnostics
            .iter()
            .filter(|d| d.diagnostic.code == codes::NOT_NARROWED)
            .count(),
        1
    );
}
