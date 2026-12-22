//! HOST.md `[host.destination]`, MODULES.md `[decide.build-only-code]`: what `step` reaches is refused `reads`, `site`,
//! an `Endpoint` and a `Secret`, however it gets there; a value a top-level `let` built is only read.

use bench_check::*;

/// Build-time callers of the three helpers, so only `step`'s reach can refuse them: a function no build code calls is
/// refused whoever else calls it.
const BUILT: &str = "let builtN: int = colsOf(B())\nlet builtS: Site = where_(B())\nlet builtE: Endpoint = dest(\"https://built.example\")";

/// A Program with `decls` beside it whose `step` is `body`. `colsOf` calls `reads`, `where_` calls `site`, `dest` makes
/// an `Endpoint`.
fn program(decls: &str, body: &str) -> String {
    format!(
        "bench 1\nuse host {{ Endpoint, Fetch, Fetched, get }}\nname Col\n\
         fn colsOf(p: B) -> int {{ return reads(p.f, Col).count }}\n\
         fn where_(p: B) -> Site {{ return site(p.t) }}\n\
         fn dest(o: String) -> Endpoint {{ return Endpoint(origin: o) }}\n\
         {BUILT}\n{decls}\nrecord St {{ n: int = 0 }}\npub builder B {{ t: [int] = [1], f: (f64) -> f64 = (x) => x }}\n\
         pub language B {{\n  fn init(p: B) -> St {{ return St() }}\n  \
         fn step(st: inout St, p: B, asks: inout [Fetch max 1], got: [Fetched max 1]) {{\n{body}\n  }}\n}}\n\
         pub let prog = B()\n"
    )
}

#[track_caller]
fn refused(decls: &str, body: &str) {
    let text = program(decls, body);
    let c = check_source(&text);
    let codes: Vec<_> = c.diagnostics.iter().map(|d| d.diagnostic.code.to_string()).collect();
    assert!(
        codes == vec!["A070"; codes.len()] && !codes.is_empty(),
        "{codes:?} decls: {decls} body: {body}"
    );
}

#[track_caller]
fn ok(decls: &str, body: &str) {
    let text = program(decls, body);
    let c = check_source(&text);
    assert!(c.ok(), "{text}\n{:?}", c.diagnostics);
}

#[test]
fn the_helpers_alone_check() {
    ok("", "");
}

#[test]
fn step_is_refused_them_directly() {
    refused("", "st.n = reads(p.f, Col).count");
    refused("", "let s = site(p.t)");
}

#[test]
fn step_is_refused_them_through_a_helper() {
    refused("", "st.n = colsOf(p)");
    refused("", "let s = where_(p)");
    refused("", "let e = dest(\"https://b.example\")");
}

#[test]
fn step_is_refused_them_through_a_lambda() {
    refused("", "let g = () => colsOf(p)\n st.n = g()");
    refused("", "st.n = [1].map((x) => reads(p.f, Col).count).count");
    refused("", "let g = () => where_(p)\n let s = g()");
}

#[test]
fn step_is_refused_them_through_a_function_passed_as_a_value() {
    let apply = "fn apply(p: B, g: (B) -> int) -> int { return g(p) }";
    refused(apply, "st.n = apply(p, colsOf)");
    refused("", "let g = where_\n let s = g(p)");
    refused("", "let g = dest\n let e = g(\"https://b.example\")");
}

/// So a `let` carries a function into `step` in a builder's field or not at all (below).
#[test]
fn no_let_holds_a_function() {
    let text = program("let g: (B) -> int = colsOf", "st.n = g(p)");
    let c = check_source(&text);
    assert!(
        c.diagnostics.iter().any(|d| d.diagnostic.code == "A032"),
        "{:?}",
        c.diagnostics
    );
}

#[test]
fn a_let_that_calls_what_step_also_calls_is_refused() {
    refused("", "st.n = builtN + colsOf(p)");
}

#[test]
fn a_value_a_let_built_is_only_read() {
    ok(
        "let api: Endpoint = dest(\"https://a.example\")",
        "asks.push(api.get(\"/\", \"\"))",
    );
    ok(
        "record H { e: Endpoint }\nfn mk() -> H { return H(e: dest(\"https://a.example\")) }\nlet h: H = mk()",
        "asks.push(h.e.get(\"/\", \"\"))",
    );
}

/// A builder's field is the one place a function is stored, so a `let` of one carries it into `step`.
#[test]
fn reads_and_site_are_refused_through_a_builder_a_let_holds() {
    let c = "builder C { g: (B) -> int = (q) => 0, at: (B) -> Site = (q) => builtS }";
    refused(&format!("{c}\nlet cfg: C = C().g(colsOf)"), "st.n = cfg.g(p)");
    refused(&format!("{c}\nlet cfg: C = C().at(where_)"), "let s = cfg.at(p)");
    refused(
        &format!("{c}\nfn mk() -> C {{ return C().g((q) => colsOf(q)) }}\nlet cfg: C = mk()"),
        "st.n = cfg.g(p)",
    );
}

/// As before `Endpoint` was build-only: `step` reading a `let` that `reads` made is refused.
#[test]
fn a_let_that_reads_made_is_not_readable_by_step() {
    refused("", "st.n = builtN");
}
