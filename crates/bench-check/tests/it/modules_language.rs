//! MODULES.md "The language block": the root builder, the six hooks and the shapes they have.
//! (The ports a `step` takes, `[port.*]`, are not built yet.)

use crate::common;

use bench_check::*;
use common::*;

/// A module with a root builder, a problem union and a state, then the hooks.
macro_rules! lang {
    ($hooks:literal) => {
        concat!(
            "name Op\nunion Problem { loop(at: int), empty }\npub builder B { title: String, op: [new Op] }\nrecord State { n: int, label: String = \"\" }\n",
            "pub language B {\n",
            $hooks,
            "\n}"
        )
    };
}

const ALL: &str = "fn check(p: B) -> [Problem] { return [] }\nfn describe(e: Problem) -> Report { return Report(message: \"x\") }\nfn clock(p: B) -> Clock { return .frame }\nfn init(p: B) -> State { return State(n: 0) }\nfn step(st: inout State, p: B) { st.n += 1 }\nfn text(st: State, p: B) -> String { return \"{st.n}{p.title}\" }";

#[test]
fn the_whole_block_checks() {
    let _rule = "lang.root";
    let c = run(&format!("{}\n{ALL}\n}}", lang!("").trim_end_matches("\n}")));
    assert!(c.ok(), "{}", describe(&c));
}

// ---- [lang.root] language <B> names the root builder ----
ok!(
    lang_root_ok,
    "lang.root",
    lang!("fn check(p: B) -> [Problem] { return [] }")
);
bad!(lang_root_bad, "lang.root", codes::LANGUAGE, "pub language Missing {\n}");

// ---- [lang.hooks] only these six, a misspelled one refused with the nearest ----
ok!(
    lang_hooks_ok,
    "lang.hooks",
    lang!("fn init(p: B) -> State { return State(n: 0) }\nfn text(st: State, p: B) -> String { return p.title }")
);
bad!(
    lang_hooks_bad,
    "lang.hooks",
    codes::LANGUAGE,
    lang!("fn ini(p: B) -> State { return State(n: 0) }"),
    "init"
);
bad!(
    lang_hooks_twice_bad,
    "lang.hooks",
    codes::LANGUAGE,
    lang!("fn init(p: B) -> State { return State(n: 0) }\nfn init(p: B) -> State { return State(n: 1) }")
);

// ---- [lang.optional] each hook is optional, but step needs init ----
ok!(
    lang_optional_ok,
    "lang.optional",
    "name Op\npub builder B { title: String }\npub language B {\n}"
);
bad!(
    lang_optional_bad,
    "lang.optional",
    codes::LANGUAGE,
    lang!("fn step(st: inout State, p: B) { st.n += 1 }")
);
bad!(
    lang_optional_text_bad,
    "lang.optional",
    codes::LANGUAGE,
    lang!("fn text(st: State, p: B) -> String { return \"\" }")
);

// ---- [lang.state] init makes the first state, and its return type is the run's state ----
ok!(
    lang_state_ok,
    "lang.state",
    lang!("fn init(p: B) -> State { return State(n: 0) }\nfn step(st: inout State, p: B) { st.n += 1 }")
);
bad!(
    lang_state_bad,
    "lang.state",
    codes::LANGUAGE,
    "record Other { k: int }\nname Op\npub builder B { title: String }\nrecord State { n: int }\npub language B {\nfn init(p: B) -> State { return State(n: 0) }\nfn step(st: inout Other, p: B) { st.k += 1 }\n}"
);

// ---- [lang.clock] ----
ok!(
    lang_clock_ok,
    "lang.clock",
    lang!("fn clock(p: B) -> Clock { return .tick(seconds: 0.5) }")
);
bad!(
    lang_clock_bad,
    "lang.clock",
    codes::LANGUAGE,
    lang!("fn clock(p: B) -> int { return 1 }")
);

// ---- [lang.text] ----
ok!(
    lang_text_ok,
    "lang.text",
    lang!(
        "fn init(p: B) -> State { return State(n: 0) }\nfn text(st: State, p: B) -> String { return \"n is {st.n}\" }"
    )
);
bad!(
    lang_text_bad,
    "lang.text",
    codes::LANGUAGE,
    lang!("fn init(p: B) -> State { return State(n: 0) }\nfn text(st: State, p: B) -> int { return st.n }")
);

// ---- [settle.hook-shapes] shapes fixed, parameter names free ----
ok!(
    hook_shapes_ok,
    "settle.hook-shapes",
    lang!(
        "fn check(program: B) -> [Problem] { return [] }\nfn describe(problem: Problem) -> Report { return Report(message: \"x\") }"
    )
);
bad!(
    hook_shapes_bad,
    "settle.hook-shapes",
    codes::LANGUAGE,
    lang!("fn check(p: B, q: B) -> [Problem] { return [] }")
);
bad!(
    hook_shapes_describe_bad,
    "settle.hook-shapes",
    codes::LANGUAGE,
    lang!("fn check(p: B) -> [Problem] { return [] }\nfn describe(e: Problem) -> String { return \"x\" }")
);

// ---- [settle.language-one] at most one language, written pub ----
ok!(
    language_one_ok,
    "settle.language-one",
    lang!("fn check(p: B) -> [Problem] { return [] }")
);
bad!(
    language_one_bad,
    "settle.language-one",
    codes::LANGUAGE,
    "pub builder B { title: String }\npub language B {\n}\npub language B {\n}"
);
bad!(
    language_pub_bad,
    "settle.language-one",
    codes::LANGUAGE,
    "pub builder B { title: String }\nlanguage B {\n}"
);

// ---- [settle.problem-type] check's list holds a union or an enum; describe needs check ----
ok!(
    problem_type_ok,
    "settle.problem-type",
    "enum Bad { loop, empty }\nname Op\npub builder B { title: String }\npub language B {\nfn check(p: B) -> [Bad] { return [] }\nfn describe(e: Bad) -> Report { return Report(message: \"x\") }\n}"
);
bad!(
    problem_type_bad,
    "settle.problem-type",
    codes::LANGUAGE,
    lang!("fn check(p: B) -> [int] { return [] }")
);
bad!(
    problem_type_describe_alone_bad,
    "settle.problem-type",
    codes::LANGUAGE,
    lang!("fn describe(e: Problem) -> Report { return Report(message: \"x\") }")
);

// ---- [settle.state-record] init's return type is a record ----
ok!(
    state_record_ok,
    "settle.state-record",
    lang!("fn init(p: B) -> State { return State(n: 1) }")
);
bad!(
    state_record_bad,
    "settle.state-record",
    codes::LANGUAGE,
    lang!("fn init(p: B) -> int { return 1 }")
);

// ---- the hooks' bodies are checked like any function ----
bad!(
    hook_body_checked_bad,
    "settle.hook-shapes",
    codes::MISMATCH,
    lang!("fn init(p: B) -> State { return State(n: \"zero\") }")
);
