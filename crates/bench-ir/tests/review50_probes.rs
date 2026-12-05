//! Red probes from the independent review of commit 8bb5e109 (rev50-ir). Each test is one
//! finding, named for it; all fail today, for the reason in its doc comment.

use bench_check::check_source;
use bench_ir::*;

/// Lowers `entries` of `bench 1\n<body>` and returns the printed IR; panics if the source does not
/// check or lowering refuses it.
fn lowered(body: &str, entries: &[&str]) -> (Program, String) {
    let src = format!("bench 1\n{body}\n");
    let c = check_source(&src);
    assert!(c.ok(), "does not check: {:?}\n{src}", c.diagnostics);
    let p = match lower(&c, entries) {
        Ok(p) => p,
        Err(e) => panic!("lowering refused (internal: {}): {e}\n{src}", e.internal),
    };
    let text = print_program(&p);
    (p, text)
}

/// `lowered`, and the verifier finds nothing.
fn lowered_and_verified(body: &str, entries: &[&str]) -> String {
    let (p, text) = lowered(body, entries);
    let found: Vec<String> = verify(&p).iter().map(|f| f.to_string()).collect();
    assert!(found.is_empty(), "verifier: {found:?}\n{text}");
    text
}

/// A call to a failing function that is the call of a `?.` chain: `try o?.g()`. The chain's call
/// is lowered to `select(isnone(o), none, wrap(call g(..)))`, and the `TryCall` is made around that
/// whole select, not around a call. V501 (a failing call outside a TryCall) and V502 (the call of a
/// TryCall is not a Call) fire; the lowering emits IR its own verifier rejects. The right shape is a
/// `TryCall` inside the `else` arm of an `If` on `isnone(o)`, as `?.` links with statements get.
/// Cause: `chain_call` (crates/bench-ir/src/lower/call.rs) builds the call inside `short_link`'s
/// expression closure, but a failing call must be hoisted into a statement in the arm.
#[test]
fn a_failing_call_that_is_the_call_of_a_chain_lowers_to_verified_ir() {
    lowered_and_verified(
        "fn g(x: int) -> int fails { return x }\nfn f(o: int?) -> int? fails {\n  return try o?.g()\n}",
        &["f"],
    );
}

/// A unit-returning call as a `?.` chain statement: `o?.log()`. The chain's type is `unit?`, which
/// the IR cannot hold (V104: unit is only a function's result), and the `eval select(..)` has a
/// unit call as an operand. bench-eval runs `log` only when `o` is present and drops the result.
/// Cause: `chain_call` wraps the call's type in `Ty::Opt` whatever it is (call.rs); a unit call
/// needs an `If` with the call as a statement in the present arm.
#[test]
fn a_unit_call_in_a_chain_lowers_to_verified_ir() {
    lowered_and_verified("fn log(x: int) { }\nfn f(o: int?) {\n  o?.log()\n}", &["f"]);
}

/// `juC0fG` is closed for `if`/`match` results (they `Declare`), but a plain store into a map
/// still binds a placeholder for the entry's default (`index_step`, lower/place.rs, the
/// `default: None` arm), and a union whose only case holds itself has no placeholder: lowering
/// refuses with "no placeholder value for this type". The default is never read.
#[test]
fn a_plain_map_store_of_a_recursive_only_type_lowers() {
    lowered_and_verified(
        "union L { cons(h: int, t: L) }\nfn f(m: inout [String: L], x: L) { m[\"a\"] = x }",
        &["f"],
    );
}

/// The same gap for `let r: L` assigned later on every path (lower/stmt.rs `let_stmt`, the
/// `None =>` arm): it binds a placeholder where a `Declare` and V205 would serve.
#[test]
fn a_deferred_let_of_a_recursive_only_type_lowers() {
    lowered_and_verified(
        "union L { cons(h: int, t: L) }\nfn f(x: L, b: bool) -> L {\n  let r: L\n  if b { r = x } else { r = x }\n  return r\n}",
        &["f"],
    );
}

/// `placeholder_depth` (lower/fx.rs) gives up past depth 6, so a finite, ordinary type of eight
/// nested records (`A8 { a: A7 }` ... `A0 { x: int }`) cannot be the value of a plain map store
/// (or a deferred `let`), though it has a placeholder; the message blames "a recursive type".
#[test]
fn a_plain_map_store_of_a_finite_type_nested_eight_deep_lowers() {
    let mut body = String::from("record A0 { x: int }\n");
    for i in 1..=8 {
        body.push_str(&format!("record A{i} {{ a: A{} }}\n", i - 1));
    }
    body.push_str("fn f(m: inout [String: A8], x: A8) { m[\"a\"] = x }");
    lowered_and_verified(&body, &["f"]);
}

fn default_chain(n: usize) -> String {
    let mut s = String::from("bench 1\nrecord R0 { x: int = 0 }\n");
    for i in 1..=n {
        s.push_str(&format!("record R{i} {{ a: R{} = R{}() }}\n", i - 1, i - 1));
    }
    s.push_str(&format!("fn main() -> int {{\n  let r = R{n}()\n  return 0\n}}\n"));
    s
}

/// `STACK_BUDGET` is 768 KiB whatever stack the host really has. On a 512 KiB thread (a worker, a
/// test thread set small; bench-eval's own tests use 64 KiB ones) a long default chain overflows
/// the thread before the guard fires: SIGABRT, not a `LowerError`. The probe re-runs itself as a
/// child process so the abort is a failed assertion, not a dead test binary. (The check of the
/// source runs first and survives on that stack; the overflow is inside `lower`.) The wasm side is
/// not reproducible here: see the report (the guard reads the linear-memory shadow stack, 24 MiB
/// linked, while V8's engine stack of about 1 MB is a separate limit it cannot see).
#[test]
fn lowering_on_a_small_host_stack_is_refused_not_overflowed() {
    if std::env::var("REV50_CHILD").is_ok() {
        let h = std::thread::Builder::new()
            .stack_size(512 << 10)
            .spawn(|| {
                let c = check_source(&default_chain(3_000));
                assert!(c.ok());
                // The host knows its stack (512 KiB) and gives lowering less than that.
                let e = lower_in(&c, &["main"], 256 << 10).expect_err("past the depth limit");
                assert!(!e.internal && e.message.contains("deeply"), "{e}");
            })
            .unwrap();
        h.join().unwrap();
        return;
    }
    let me = std::env::current_exe().unwrap();
    let out = std::process::Command::new(me)
        .args([
            "--exact",
            "lowering_on_a_small_host_stack_is_refused_not_overflowed",
            "--nocapture",
        ])
        .env("REV50_CHILD", "1")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "the child on a 512 KiB stack died: {:?}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
}
