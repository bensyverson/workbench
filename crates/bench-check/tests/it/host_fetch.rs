//! HOST.md `[host.fetch]`, `[host.destination]`, `[host.secret]`, `[host.started]`: an endpoint and a secret's name are
//! made by build-time code alone (A070), a `Fetch` pairs with `Fetched` as any request does, and `Started` is taken as
//! an event input.

use bench_check::*;

const USE: &str = "use host { Endpoint, Auth, Secret, Fetch, Fetched, Header, Started, get, Save, Saved }\n";

fn program(decls: &str, params: &str, body: &str) -> String {
    format!(
        "bench 1\n{USE}let api: Endpoint = Endpoint(origin: \"https://a.example\", auth: .bearer(key: Secret(name: \"k\")))\n\
         {decls}\nrecord St {{ e: Endpoint = api, said: String = \"\" }}\npub builder B {{ n: int = 1 }}\n\
         pub language B {{\n  fn init(p: B) -> St {{ return St() }}\n  fn step(st: inout St, p: B{params}) {{\n{body}\n  }}\n}}\n\
         pub let prog = B()\n"
    )
}

const PAIR: &str = ", asks: inout [Fetch max 2], got: [Fetched max 4]";

fn codes_of(text: &str) -> Vec<String> {
    check_source(text)
        .diagnostics
        .iter()
        .map(|d| d.diagnostic.code.to_string())
        .collect()
}

#[track_caller]
fn ok(decls: &str, params: &str, body: &str) {
    let text = program(decls, params, body);
    let c = check_source(&text);
    assert!(c.ok(), "{text}\n{:?}", c.diagnostics);
}

#[track_caller]
fn refused(code: &str, decls: &str, params: &str, body: &str) {
    let text = program(decls, params, body);
    let got = codes_of(&text);
    assert!(got.contains(&code.to_string()), "{code}: {got:?}\n{text}");
}

#[test]
fn a_program_pushing_a_fetch_checks_with_a_path_query_and_body_computed_at_run_time() {
    ok(
        "",
        PAIR,
        "let id = \"x{p.n}\"\n\
         asks.push(Fetch(to: api, method: .post, path: \"/v1/\" + id, query: [.(name: \"q\", value: id)], \
         headers: [.(name: \"accept\", value: id)], body: id.utf8, tag: id))\n\
         asks.push(api.get(\"/\" + id, id))\n\
         for a in got { match a { .done(request, response) => st.said = \"{response.status}\" + request.path\n\
         .refused(request, why) => st.said = \"{why}\"\n .failed(request, why) => st.said = why } }",
    );
}

#[test]
fn an_endpoint_made_in_step_is_a070() {
    refused(
        "A070",
        "",
        PAIR,
        "let e = Endpoint(origin: \"https://b.example\")\n asks.push(e.get(\"/\", \"\"))",
    );
}

#[test]
fn an_endpoint_written_as_an_anonymous_record_in_step_is_a070() {
    refused("A070", "", PAIR, "st.e = .(origin: \"https://b.example\")");
}

#[test]
fn a_field_of_an_endpoint_written_in_step_is_a070() {
    refused("A070", "", PAIR, "st.e.origin = \"https://b.example\"");
    refused(
        "A070",
        "",
        PAIR,
        "var e = api\n e.auth = .none\n asks.push(e.get(\"/\", \"\"))",
    );
}

#[test]
fn a_secret_made_in_step_is_a070() {
    refused("A070", "", PAIR, "let s = Secret(name: \"other\")");
    refused("A070", "", PAIR, "st.e.auth = .bearer(key: .(name: \"other\"))");
    refused(
        "A070",
        "let key: Secret = Secret(name: \"k\")",
        PAIR,
        "var s = key\n s.name = \"other\"",
    );
}

#[test]
fn a_secret_may_have_its_own_let_and_step_may_read_it() {
    ok(
        "let key: Secret = Secret(name: \"k\")\nlet other: Endpoint = Endpoint(origin: \"https://b.example\", auth: .header(name: \"x-key\", key: key))",
        PAIR,
        "st.said = key.name\n asks.push(other.get(\"/\", \"\"))\n for a in got {}",
    );
}

#[test]
fn the_constructor_is_the_one_way_to_name_a_secret() {
    let text = "bench 1\nuse host { secret }\npub let n: int = 1\n";
    assert!(!check_source(text).ok(), "{text}");
}

#[test]
fn a_helper_that_makes_an_endpoint_is_refused_when_step_calls_it_and_taken_from_a_let() {
    let mk = "fn mk(o: String) -> Endpoint { return Endpoint(origin: o) }";
    refused(
        "A070",
        mk,
        PAIR,
        "asks.push(mk(\"https://b.example\").get(\"/\", \"\"))",
    );
    ok(
        &format!("{mk}\nlet other: Endpoint = mk(\"https://b.example\")"),
        PAIR,
        "asks.push(other.get(\"/\", \"\"))\n for a in got {}",
    );
}

#[test]
fn a_lambda_in_a_programs_let_makes_no_endpoint() {
    refused(
        "A070",
        "record H { f: () -> Endpoint }\nlet h = H(f: () => Endpoint(origin: \"https://b.example\"))",
        PAIR,
        "asks.push(h.f().get(\"/\", \"\"))",
    );
}

#[test]
fn a_fetch_needs_its_outcome_as_save_does() {
    refused("A098", "", ", asks: inout [Fetch max 2]", "");
    refused("A099", "", ", wanted: [Fetch max 2]", "");
}

#[test]
fn two_outcome_unions_in_one_program_share_case_names() {
    ok(
        "",
        ", asks: inout [Fetch max 2], got: [Fetched max 4], files: inout [Save max 2], saved: [Saved max 4]",
        "",
    );
}

#[test]
fn started_is_taken_as_an_event_input() {
    ok("", ", s: [Started max 1]", "for x in s { st.said = \"started\" }");
}

#[test]
fn started_in_another_shape_or_twice_is_refused() {
    refused("A072", "", ", s: Started? = none", "");
    refused("A072", "", ", s: inout [Started max 1]", "");
    refused("A072", "", ", s: [Started max 1], t: [Started max 1]", "");
}
