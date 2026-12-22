//! HOST.md `[host.tool]`, `[host.invoke]`: a `Tool` is made by build-time code alone (A070), and an `Invoke` pairs with
//! `Invoked` as any request does.

use bench_check::*;

const USE: &str = "use host { Tool, Effect, Invoke, Invoked, ToolResult, Limit }\n";

fn program(decls: &str, params: &str, body: &str) -> String {
    format!(
        "bench 1\n{USE}let filer: Tool = Tool(server: \"<server>\", name: \"<name>\")\n{decls}\n\
         record St {{ t: Tool = filer, said: String = \"\" }}\n\
         pub builder B {{ n: int = 1 }}\npub language B {{\n  fn init(p: B) -> St {{ return St() }}\n  \
         fn step(st: inout St, p: B{params}) {{\n{body}\n  }}\n}}\npub let prog = B()\n"
    )
}

const PAIR: &str = ", calls: inout [Invoke max 2], got: [Invoked max 4]";

#[track_caller]
fn ok(decls: &str, params: &str, body: &str) {
    let text = program(decls, params, body);
    let c = check_source(&text);
    assert!(c.ok(), "{text}\n{:?}", c.diagnostics);
}

#[track_caller]
fn refused(code: &str, decls: &str, params: &str, body: &str) {
    let text = program(decls, params, body);
    let got: Vec<String> = check_source(&text)
        .diagnostics
        .iter()
        .map(|d| d.diagnostic.code.to_string())
        .collect();
    assert!(got.contains(&code.to_string()), "{code}: {got:?}\n{text}");
}

#[test]
fn a_program_pushing_an_invoke_checks_with_its_input_computed_at_run_time() {
    ok(
        "let finder: Tool = Tool(server: \"<server>\", name: \"<other>\", effect: .reads, limit: Limit(perHour: 2))",
        PAIR,
        "let words = \"x{p.n}\"\n\
         calls.push(Invoke(to: filer))\n\
         calls.push(Invoke(to: finder, input: words, tag: words))\n\
         for a in got { match a {\n\
         .done(request, result) => { for t in result.texts { st.said = st.said + t }\n \
         st.said = st.said + \"{result.left}\" + request.input + request.tag }\n\
         .refused(request, why) => st.said = \"{why}\" + request.to.name\n\
         .failed(request, why) => st.said = why } }",
    );
}

#[test]
fn a_tool_made_or_changed_in_step_is_a070() {
    refused("A070", "", PAIR, "st.t = Tool(server: \"<server>\", name: \"<name>\")");
    refused("A070", "", PAIR, "st.t.effect = .reads");
    refused("A070", "", PAIR, "var t = filer\n t.name = \"<other>\"");
}

#[test]
fn a_tool_from_a_let_still_works_in_step() {
    ok(
        "",
        PAIR,
        "st.t = filer\n calls.push(Invoke(to: st.t))\n for a in got {}",
    );
}

#[test]
fn an_invoke_needs_its_outcome_input() {
    refused("A098", "", ", calls: inout [Invoke max 2]", "");
}
