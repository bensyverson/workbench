//! HOST.md `[host.model]`, `[host.ask]`, `[host.destination]`: a `Model` is made by build-time code alone (A070), and an
//! `Ask` pairs with `Answered` as any request does.

use bench_check::*;

const USE: &str = "use host { Model, Tier, Ask, Answer, Answered, Message, Speaker, Format, Source }\n";

fn program(decls: &str, params: &str, body: &str) -> String {
    format!(
        "bench 1\n{USE}let ai: Model = Model()\n{decls}\nrecord St {{ m: Model = ai, said: String = \"\" }}\n\
         pub builder B {{ n: int = 1 }}\npub language B {{\n  fn init(p: B) -> St {{ return St() }}\n  \
         fn step(st: inout St, p: B{params}) {{\n{body}\n  }}\n}}\npub let prog = B()\n"
    )
}

const PAIR: &str = ", asks: inout [Ask max 2], got: [Answered max 4]";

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
fn a_program_pushing_an_ask_checks_with_its_words_computed_at_run_time() {
    ok(
        "let deep: Model = Model(tier: .best, search: true)",
        PAIR,
        "let words = \"x{p.n}\"\n\
         asks.push(Ask(to: ai, messages: [Message(from: .user, text: words)]))\n\
         asks.push(Ask(to: deep, system: words, messages: [.(from: .user, text: words), .(from: .assistant, text: words)], \
         format: .json, tag: words))\n\
         for a in got { match a {\n\
         .done(request, answer) => { st.said = answer.text + answer.model + \"{answer.truncated} {answer.tier}\"\n\
         for s in answer.sources { st.said = s.title + s.url }\n let t = answer.tokensIn ?? 0\n let u = answer.tokensOut ?? 0 }\n\
         .refused(request, why) => st.said = \"{why}\" + request.tag\n .failed(request, why) => st.said = why } }",
    );
}

#[test]
fn a_model_made_or_changed_in_step_is_a070() {
    refused("A070", "", PAIR, "st.m = Model(tier: .best)");
    refused("A070", "", PAIR, "st.m = .(search: true)");
    refused("A070", "", PAIR, "st.m.tier = .best");
    refused("A070", "", PAIR, "var m = ai\n m.search = true");
    refused(
        "A070",
        "record Cfg { m: Model = Model(tier: .best) }",
        PAIR,
        "let c = Cfg()\n st.m = c.m",
    );
}

#[test]
fn a_model_from_a_let_or_a_builder_field_still_works_in_step() {
    ok(
        "",
        PAIR,
        "st.m = ai\n asks.push(Ask(to: st.m, messages: [.(from: .user, text: \"hi\")]))\n for a in got {}",
    );
}

#[test]
fn an_ask_needs_its_outcome_input() {
    refused("A098", "", ", asks: inout [Ask max 2]", "");
}
