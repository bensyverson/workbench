//! MODULES.md "Builders", "Arguments" and "Programs", for the field forms built so far: a Program's
//! chain is checked against its builder (`once`, `optional`, `list`, `names`, `map`, `new`,
//! `lambda`, and a nested builder), names are declared and read in one scope per Program.

use crate::common;

use bench_check::*;
use common::*;

/// A module with one field of each form.
macro_rules! module {
    () => {
        concat!(
            "name Op\nrecord Env { attack: f64, release: f64 = 0.5 }\nrecord Cap { level: int }\n",
            "builder Tap { at: int }\n",
            "pub builder Patch {\n  title: String,\n  gain: f64 in 0...1 = 0.5,\n  note: String?,\n  tag: [String max 3],\n  op: [new Op],\n  link: [Op],\n  amp: [Op: Env],\n  curve: (f64) -> f64,\n  pair: (int, int)?,\n  cap: Cap?,\n  tap: Tap?,\n  voice: [Tap min 1 max 2]\n}\npub language Patch {}\n"
        )
    };
}

/// The module and a Program: `let p = Patch()` and the chain after it.
macro_rules! program {
    ($tail:literal) => {
        concat!(module!(), "pub let p = Patch()", $tail)
    };
}

// ---- [builder.decl] a builder is a record whose fields are steps; a hook reads the fields ----
ok!(
    builder_decl_ok,
    "builder.decl",
    "name Op\nbuilder B { title: String, op: [new Op], gain: f64 = 1.0, note: String? }\nfn read(p: B) -> String { return p.title + \"{p.op.count}{p.gain}\" }"
);
bad!(
    builder_decl_bad,
    "builder.decl",
    codes::DUPLICATE_DECL,
    "builder B { title: String, title: int }"
);

// ---- [builder.once] required, exactly once ----
ok!(
    builder_once_ok,
    "builder.once",
    program!(".title(\"a\").curve((x) => x).voice(Tap().at(1))")
);
bad!(
    builder_once_bad,
    "builder.once",
    codes::BUILDER_COUNT,
    program!(".title(\"a\").title(\"b\").curve((x) => x).voice(Tap().at(1))")
);

// A step never called says which one and how to call it: a param by its value, a plain field by its type
// (leaf 6pMpyq: the generic tip left Lens Bench's author to find the field's name and form).
#[test]
fn a_required_step_never_called_names_it_and_how_to_call_it() {
    let source = "bench 1\nbuilder Lens { sensor: Param<f64>, title: String, curve: (f64) -> f64 }\npub let a = Lens().title(\"x\").curve((x) => x)\n";
    let c = check_source(source);
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::BUILDER_COUNT)
        .unwrap_or_else(|| panic!("{}", describe(&c)));
    assert!(d.diagnostic.message.contains("`sensor`"), "{}", d.diagnostic.message);
    assert!(
        d.diagnostic.tip.contains(".sensor(param(<value>, in: <lo>...<hi>))"),
        "{}",
        d.diagnostic.tip
    );
    assert!(d.diagnostic.tip.contains("param("), "{}", d.diagnostic.tip);
    let plain = "bench 1\nbuilder Lens { sensor: Param<f64>, title: String }\npub let a = Lens().sensor(param(1.0, in: 0.0...2.0))\n";
    let c = check_source(plain);
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::BUILDER_COUNT)
        .unwrap_or_else(|| panic!("{}", describe(&c)));
    assert!(d.diagnostic.tip.contains(".title(<String>)"), "{}", d.diagnostic.tip);
    assert!(!d.diagnostic.tip.contains("param("), "{}", d.diagnostic.tip);
}

// ---- [builder.optional] at most once ----
ok!(
    builder_optional_ok,
    "builder.optional",
    program!(".title(\"a\").note(\"n\").gain(0.25).curve((x) => x).voice(Tap().at(1))")
);
bad!(
    builder_optional_bad,
    "builder.optional",
    codes::BUILDER_COUNT,
    program!(".title(\"a\").note(\"n\").note(\"m\").curve((x) => x).voice(Tap().at(1))")
);

ok!(
    builder_optional_function_ok,
    "builder.optional",
    "builder B { title: String, cb: ((int) -> int)? }\npub let a = B().title(\"a\")\npub let b = B().title(\"a\").cb((x) => x + 1)"
);
ok!(
    builder_optional_default_lambda_ok,
    "builder.optional",
    "builder B { title: String, wrap: (int) -> int = (x) => x }\npub let a = B().title(\"a\")\npub let b = B().title(\"a\").wrap((x) => x * 2)"
);
bad!(
    builder_optional_function_bad,
    "builder.optional",
    codes::BUILDER_COUNT,
    "builder B { title: String, cb: ((int) -> int)? }\npub let p = B().title(\"a\").cb((x) => x).cb((x) => x)"
);
bad!(
    builder_optional_default_lambda_bad,
    "builder.optional",
    codes::MISMATCH,
    "builder B { title: String, wrap: (int) -> int = (x) => \"s\" }\npub let a = B().title(\"a\")"
);
bad!(
    builder_optional_function_type_bad,
    "builder.optional",
    codes::MISMATCH,
    "builder B { title: String, cb: ((int) -> int)? }\npub let p = B().title(\"a\").cb((x) => \"s\")"
);

// ---- [builder.list] any number of times, one item per call, limits in the brackets ----
ok!(
    builder_list_ok,
    "builder.list",
    program!(".title(\"a\").tag(\"x\").tag(\"y\").curve((x) => x).voice(Tap().at(1))")
);
bad!(
    builder_list_bad,
    "builder.list",
    codes::BUILDER_COUNT,
    program!(".title(\"a\").tag(\"x\").tag(\"y\").tag(\"z\").tag(\"w\").curve((x) => x).voice(Tap().at(1))")
);
bad!(
    builder_list_min_bad,
    "builder.list",
    codes::BUILDER_COUNT,
    program!(".title(\"a\").curve((x) => x)")
);

// ---- [builder.one-item-per-call] there is no step that takes a whole list ----
bad!(
    one_item_per_call_bad,
    "builder.one-item-per-call",
    codes::MISMATCH,
    program!(".title(\"a\").tag([\"x\", \"y\"]).curve((x) => x).voice(Tap().at(1))")
);
ok!(
    one_item_per_call_ok,
    "builder.one-item-per-call",
    program!(".title(\"a\").tag(\"x\").tag(\"y\").curve((x) => x).voice(Tap().at(1))")
);

// ---- [builder.new] each call declares one name ----
ok!(
    builder_new_ok,
    "builder.new",
    program!(".title(\"a\").op(carrier).op(mod).curve((x) => x).voice(Tap().at(1))")
);
bad!(
    builder_new_bad,
    "builder.new",
    codes::NAME_DECLARED,
    program!(".title(\"a\").op(\"carrier\").curve((x) => x).voice(Tap().at(1))")
);

// ---- [builder.names] each call names one declared name ----
ok!(
    builder_names_ok,
    "builder.names",
    program!(".title(\"a\").op(a).op(b).link(a).link(b).curve((x) => x).voice(Tap().at(1))")
);
bad!(
    builder_names_bad,
    "builder.names",
    codes::NAME_UNKNOWN,
    program!(".title(\"a\").op(a).link(b).curve((x) => x).voice(Tap().at(1))")
);

// ---- [builder.map] each call's first argument declares a new name ----
ok!(
    builder_map_ok,
    "builder.map",
    program!(".title(\"a\").amp(x, attack: 0.1).amp(y, attack: 0.2, release: 0.9).curve((x) => x).voice(Tap().at(1))")
);
bad!(
    builder_map_bad,
    "builder.map",
    codes::ARITY,
    program!(".title(\"a\").amp().curve((x) => x).voice(Tap().at(1))")
);

// ---- [builder.lambda] once, with a lambda ----
ok!(
    builder_lambda_ok,
    "builder.lambda",
    program!(".title(\"a\").curve((x) => x * 2.0).voice(Tap().at(1))")
);
bad!(
    builder_lambda_bad,
    "builder.lambda",
    codes::MISMATCH,
    program!(".title(\"a\").curve((x) => \"s\").voice(Tap().at(1))")
);

// ---- [builder.nested] a chain of another builder as the argument ----
ok!(
    builder_nested_ok,
    "builder.nested",
    program!(".title(\"a\").tap(Tap().at(3)).curve((x) => x).voice(Tap().at(1)).voice(Tap().at(2))")
);
bad!(
    builder_nested_bad,
    "builder.nested",
    codes::BUILDER_COUNT,
    program!(".title(\"a\").tap(Tap()).curve((x) => x).voice(Tap().at(1))")
);

// ---- [arg.labels] a record item passes its fields by label, defaults fill the rest ----
ok!(
    arg_labels_ok,
    "arg.labels",
    "record Env { attack: f64, release: f64 = 0.5 }\nbuilder B { env: Env }\npub let p = B().env(release: 0.2, attack: 0.1)"
);
bad!(
    arg_labels_bad,
    "arg.labels",
    codes::LABEL,
    "record Env { attack: f64, release: f64 = 0.5 }\nbuilder B { env: Env }\npub let p = B().env(0.1, 0.2)"
);

// ---- [arg.one-field] a one-field record takes its field with no label ----
ok!(
    arg_one_field_ok,
    "arg.one-field",
    program!(".title(\"a\").cap(3).curve((x) => x).voice(Tap().at(1))")
);
bad!(
    arg_one_field_bad,
    "arg.one-field",
    codes::MISMATCH,
    program!(".title(\"a\").cap(\"three\").curve((x) => x).voice(Tap().at(1))")
);

// ---- [decide.one-field-label] the label is refused, with an edit that removes it ----
bad!(
    one_field_label_bad,
    "decide.one-field-label",
    codes::LABEL,
    program!(".title(\"a\").cap(level: 3).curve((x) => x).voice(Tap().at(1))")
);
ok!(
    one_field_label_ok,
    "decide.one-field-label",
    program!(".title(\"a\").cap(3).curve((x) => x).voice(Tap().at(1))")
);

// ---- [arg.name-first] a step that declares a name takes the name first ----
ok!(
    arg_name_first_ok,
    "arg.name-first",
    program!(".title(\"a\").amp(x, attack: 0.1).curve((x) => x).voice(Tap().at(1))")
);
bad!(
    arg_name_first_bad,
    "arg.name-first",
    codes::NAME_DECLARED,
    program!(".title(\"a\").amp(0.1, attack: 0.1).curve((x) => x).voice(Tap().at(1))")
);

// ---- [arg.tuple] a tuple item's parts go by position ----
ok!(
    arg_tuple_ok,
    "arg.tuple",
    program!(".title(\"a\").pair(1, 2).curve((x) => x).voice(Tap().at(1))")
);
bad!(
    arg_tuple_bad,
    "arg.tuple",
    codes::ARITY,
    program!(".title(\"a\").pair(1).curve((x) => x).voice(Tap().at(1))")
);

// ---- [arg.single] a single value is the one argument ----
ok!(
    arg_single_ok,
    "arg.single",
    program!(".title(\"a\").gain(0.5).curve((x) => x).voice(Tap().at(1))")
);
bad!(
    arg_single_bad,
    "arg.single",
    codes::ARITY,
    program!(".title(\"a\", \"b\").curve((x) => x).voice(Tap().at(1))")
);

// ---- [name.kind] a Program declares each name by writing it bare in a declaring field ----
ok!(
    name_kind_ok,
    "name.kind",
    program!(".title(\"a\").op(a).link(a).curve((x) => x).voice(Tap().at(1))")
);
bad!(
    name_kind_bad,
    "name.kind",
    codes::NAME_UNKNOWN,
    program!(".title(\"a\").op(a).link(aa).curve((x) => x).voice(Tap().at(1))")
);

// ---- [name.scope] names may be used before the call that declares them ----
ok!(
    name_scope_ok,
    "name.scope",
    program!(".title(\"a\").link(a).op(a).curve((x) => x).voice(Tap().at(1))")
);
bad!(
    name_scope_bad,
    "name.scope",
    codes::NAME_UNKNOWN,
    program!(".title(\"a\").link(a).curve((x) => x).voice(Tap().at(1))")
);

// ---- [name.once] each name is declared once in a Program ----
ok!(
    name_once_ok,
    "name.once",
    program!(".title(\"a\").op(a).op(b).curve((x) => x).voice(Tap().at(1))")
);
bad!(
    name_once_bad,
    "name.once",
    codes::NAME_DECLARED,
    program!(".title(\"a\").op(a).op(a).curve((x) => x).voice(Tap().at(1))")
);

// ---- [decide.did-you-mean] a refused name gives the nearest, and all when 20 or fewer ----
#[test]
fn did_you_mean_names_the_nearest_and_all() {
    let _rule = "decide.did-you-mean";
    let c = run(program!(
        ".title(\"a\").op(carrier).op(modulator).link(carier).curve((x) => x).voice(Tap().at(1))"
    ));
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::NAME_UNKNOWN)
        .expect("the typo");
    assert!(d.diagnostic.tip.contains("`carrier`"), "{}", d.diagnostic.tip);
    assert!(d.diagnostic.tip.contains("modulator"), "{}", d.diagnostic.tip);
}
ok!(
    did_you_mean_ok,
    "decide.did-you-mean",
    program!(".title(\"a\").op(carrier).link(carrier).curve((x) => x).voice(Tap().at(1))")
);
bad!(
    did_you_mean_bad,
    "decide.did-you-mean",
    codes::NAME_UNKNOWN,
    program!(".title(\"a\").op(carrier).link(carier).curve((x) => x).voice(Tap().at(1))"),
    "carrier"
);

// ---- [name.shared-spelling] names of different kinds may share a spelling ----
ok!(
    name_shared_spelling_ok,
    "name.shared-spelling",
    "name Src\nname Col\npub builder B { src: [new Src], col: [new Col], use: [Col] }\npub let p = B().src(n).col(n).use(n)\npub language B {}"
);
bad!(
    name_shared_spelling_bad,
    "name.shared-spelling",
    codes::NAME_UNKNOWN,
    "name Src\nname Col\nbuilder B { src: [new Src], col: [new Col], use: [Col] }\npub let p = B().src(n).use(n)"
);

// ---- [program.let] the let needs no type; a type may be written ----
ok!(
    program_let_ok,
    "program.let",
    "builder B { title: String }\npub let p = B().title(\"a\")\npub let q: B = B().title(\"b\")"
);
bad!(program_let_bad, "program.let", codes::NEEDS_TYPE, "let p = 5");
// A chain that starts at a qualified builder needs no type either.
#[test]
fn program_let_qualified_ok() {
    let _rule = "program.let";
    common::program_accepts(
        "use \"lib.bench\"\npub let p = lib.B().title(\"a\")",
        &[("lib.bench", "pub builder B { title: String }")],
    );
}
#[test]
fn program_let_qualified_unknown_still_needs_a_type() {
    let _rule = "program.let";
    common::program_refuses(
        "use \"lib.bench\"\npub let p = lib.Nope().title(\"a\")",
        &[("lib.bench", "pub builder B { title: String }")],
        codes::NEEDS_TYPE,
    );
}

// ---- [settle.builder-start] a chain starts with <B>() and nothing else makes one ----
ok!(
    builder_start_ok,
    "settle.builder-start",
    "builder B { title: String }\npub let p = B().title(\"a\")"
);
bad!(
    builder_start_bad,
    "settle.builder-start",
    codes::BUILDER_STEP,
    "builder B { title: String }\npub let p = B(title: \"a\")"
);
bad!(
    builder_step_unknown_bad,
    "settle.builder-start",
    codes::BUILDER_STEP,
    "builder B { title: String }\npub let p = B().titel(\"a\")"
);

// ---- [settle.required-missing] a required step never called, or called too often ----
ok!(
    required_missing_ok,
    "settle.required-missing",
    "builder B { title: String, note: String? }\npub let p = B().title(\"a\")"
);
bad!(
    required_missing_bad,
    "settle.required-missing",
    codes::BUILDER_COUNT,
    "builder B { title: String, note: String? }\npub let p = B().note(\"a\")"
);

// ---- [settle.builder-names] a builder may not declare a field called `name` ----
ok!(
    builder_names_field_ok,
    "settle.builder-names",
    "builder B { title: String }\npub let p = B().title(\"a\")"
);
bad!(
    builder_names_field_bad,
    "settle.builder-names",
    codes::BUILDER_STEP,
    "builder B { name: String }"
);

#[test]
fn the_one_field_label_edit_removes_it() {
    let body = program!(".title(\"a\").cap(level: 3).curve((x) => x).voice(Tap().at(1))");
    let c = run(body);
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::LABEL)
        .expect("the refusal");
    let fixed = apply_edits(&src(body), &d.diagnostic.edits);
    assert!(fixed.contains(".cap(3)"), "{fixed}");
    assert!(check_source(&fixed).ok(), "{}", describe(&check_source(&fixed)));
}

#[test]
fn an_optional_builder_field_may_write_its_none_default() {
    let src = "pub builder B { keep: f64 in 1...6? = none, gain: f64? = none }
fn f(p: B) -> f64 { return (p.keep ?? 1.0) + (p.gain ?? 1.0) }
pub let a = B().keep(2.0)
pub let b = B().keep(none).gain(none)";
    let c = crate::common::run(src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    // a field with no `?` still takes no `none`
    let c = crate::common::run("pub builder B { gain: f64 = none }");
    assert_eq!(c.diagnostics[0].diagnostic.code, codes::MISMATCH, "{:?}", c.diagnostics);
}

#[test]
fn a_narrowed_optional_ranged_value_is_used_as_its_base() {
    for ty in ["f64", "int"] {
        let src = format!(
            "fn takes(v: {ty}) -> {ty} {{ return v }}
fn f(keep: {ty} in 1...6?, x: {ty}) -> String {{
  if keep != none {{
    if keep < x {{ return \"{{keep}}\" }}
    let sum = keep + x
    return \"{{takes(keep)}} {{sum}} {{keep == x}}\"
  }}
  return \"\"
}}
record R {{ at: {ty} in 1...6? }}
fn g(r: R) -> {ty} in 1...6? {{
  if r.at != none {{
    if r.at > 2 {{ return r.at }}
  }}
  return r.at
}}"
        );
        let c = crate::common::run(&src);
        assert!(c.ok(), "{ty}: {:?}", c.diagnostics);
    }
    // the test is still needed
    let c = crate::common::run("fn f(k: f64 in 1...6?, x: f64) -> bool { return k < x }");
    assert!(!c.ok(), "an untested optional is not compared");
}
