//! MODULES.md "Cases in a builder list" and the builder forms that take a union: each case of a
//! union-list field is a step, a case may declare names, and a name of one of several kinds.

use crate::common;

use bench_check::*;

/// Two kinds of name, a union with every kind of case, and the builders that hold it.
macro_rules! module {
    () => {
        concat!(
            "name Col\nname Src\n",
            "union Step {\n  add(by: Col),\n  sortBy(by: Col, descending: bool = false),\n  derive(c: new Col, f: (f64) -> f64),\n  keep((f64) -> bool),\n  several(names: [new Src]),\n  pair(made: [Col: (f64) -> f64])\n}\n",
            "union Ref { col(c: Col), src(s: Src) }\n",
            "pub builder T { step: [Step], target: Ref?, title: String }\n",
            "pub language T {}\n"
        )
    };
}

macro_rules! program {
    ($tail:literal) => {
        concat!(module!(), "pub let p = T().title(\"t\")", $tail)
    };
}

// ---- [builder.union-list] each case is a step; every call goes into the one list ----
ok!(
    union_list_ok,
    "builder.union-list",
    program!(".sortBy(by: a).derive(a, f: (v) => v).keep((v) => true).add(a)")
);
bad!(
    union_list_bad,
    "builder.union-list",
    codes::BUILDER_STEP,
    program!(".derive(a, f: (v) => v).nope(a)")
);
bad!(
    union_list_limit_bad,
    "builder.union-list",
    codes::BUILDER_COUNT,
    concat!(
        "name Col\nunion Step { add(by: Col), drop }\npub builder T { step: [Step max 1] }\npub language T {}\n",
        "pub let p = T().add(a).drop()"
    )
);

// ---- [case.new-name] a case's field typed `new <Name>` declares a name, written first ----
ok!(
    case_new_name_ok,
    "case.new-name",
    program!(".derive(a, f: (v) => v).sortBy(by: a).several([s1, s2])")
);
bad!(
    case_new_name_bad,
    "case.new-name",
    codes::NAME_DECLARED,
    program!(".derive(a, f: (v) => v).derive(a, f: (v) => v)")
);
bad!(
    case_new_name_label_bad,
    "case.new-name",
    codes::LABEL,
    program!(".derive(c: a, f: (v) => v)")
);

// ---- [case.name-map] a case's field typed [<Name>: <T>] declares one name per key ----
ok!(
    case_name_map_ok,
    "case.name-map",
    program!(".pair([a: (v) => v, b: (v) => v]).sortBy(by: b)")
);
bad!(
    case_name_map_bad,
    "case.name-map",
    codes::NAME_DECLARED,
    program!(".pair([\"a\": (v) => v])")
);

// The keys may be typed names, `[<Name><T>: <V>]`: each key still declares one name, of that type.
ok!(
    case_name_map_typed_key_ok,
    "case.name-map",
    "name Col<T in f64, String> shared\nrecord Cell { n: int = 0 }\nunion Step { text(label: String, cols: [Col<String>: Cell]), num(label: String, cols: [Col<f64>: Cell]) }\npub builder B { step: [Step], pick: [Col] }\nrecord St { x: int = 0 }\npub language B { fn init(p: B) -> St { return St() } }\npub let p = B().text(label: \"a\", cols: [d: Cell(), r: Cell()]).num(label: \"b\", cols: [u: Cell()]).pick(u).pick(d)"
);
bad!(
    case_name_map_typed_key_bad,
    "case.name-map",
    codes::NAME_DECLARED,
    "name Col<T in f64, String> shared\nrecord Cell { n: int = 0 }\nunion Step { text(label: String, cols: [Col<String>: Cell]) }\npub builder B { step: [Step] }\nrecord St { x: int = 0 }\npub language B { fn init(p: B) -> St { return St() } }\npub let p = B().text(label: \"a\", cols: [\"d\": Cell()])"
);

// A case's field that is a name union (`[arg.name-union]`) takes the bare name, labeled as any field of two or more.
ok!(
    case_name_union_field_ok,
    "arg.name-union",
    "name A\nname B\nunion From { a(x: A), b(y: B) }\nunion Step { mk(n: new A, from: From), mkb(n: new B) }\npub builder T { step: [Step] }\nrecord St { x: int = 0 }\npub language T { fn init(p: T) -> St { return St() } }\npub let p = T().mk(a1, from: a2).mk(a2, from: a1).mkb(b1).mk(a3, from: b1)"
);
bad!(
    case_name_union_field_unknown_bad,
    "arg.name-union",
    codes::NAME_UNKNOWN,
    "name A\nname B\nunion From { a(x: A), b(y: B) }\nunion Step { mk(n: new A, from: From) }\npub builder T { step: [Step] }\nrecord St { x: int = 0 }\npub language T { fn init(p: T) -> St { return St() } }\npub let p = T().mk(a1, from: nope)"
);

bad!(
    case_name_list_label_bad,
    "case.new-name",
    codes::LABEL,
    program!(".several(names: [s1, s2])"),
    "one field"
);
bad!(
    case_name_map_label_bad,
    "case.name-map",
    codes::LABEL,
    program!(".pair(made: [a: (v) => v])"),
    "one field"
);

#[test]
fn case_name_label_edit_removes_the_label() {
    let _rule: &str = "case.new-name";
    let src = concat!(
        module!(),
        "pub let p = T().title(\"t\").several(names: [s1, s2]).pair(made: [a: (v) => v])"
    );
    let fixed = common::fixes(src, codes::LABEL, &[]);
    assert!(
        fixed.contains(".several([s1, s2])") && fixed.contains(".pair([a: (v) => v])"),
        "{fixed}"
    );
}

// ---- [case.default] a case's field may have a default and a call may leave it out ----
ok!(
    case_default_ok,
    "case.default",
    program!(".derive(a, f: (v) => v).sortBy(by: a, descending: true).sortBy(by: a)")
);
bad!(
    case_default_bad,
    "case.default",
    codes::LABEL,
    program!(".sortBy(descending: true)")
);

// ---- [case.one-field-binder] a pattern on a one-field case binds under any name ----
ok!(
    case_binder_ok,
    "case.one-field-binder",
    concat!(
        module!(),
        "fn f(s: Step) -> int {\n return match s {\n .add(c) => 1\n .sortBy(by) => 2\n .derive(c, f) => 3\n .keep(t) => 4\n .several(n) => 5\n .pair(m) => 6\n }\n}"
    )
);
bad!(
    case_binder_bad,
    "case.one-field-binder",
    codes::BAD_PATTERN,
    concat!(
        module!(),
        "fn f(s: Step) -> int {\n return match s {\n .add(c) => 1\n .sortBy(zzz) => 2\n .derive(c, f) => 3\n .keep(t) => 4\n .several(n) => 5\n .pair(m) => 6\n }\n}"
    )
);

// ---- [case.type-var] a case may write <T> for a type its own fields fix together ----
ok!(
    case_type_var_ok,
    "case.type-var",
    concat!(
        "name Key<T in f64, String, bool> shared\ntype Bag = [Key<T>: T]\n",
        "union Step {\n  one(k: new Key<T>, make: (Bag) -> T),\n  many(made: [Key<T>: (Bag) -> T]),\n  keep((Bag) -> bool)\n}\n",
        "fn apply(steps: [Step], bag: Bag) -> Bag? {\n var out = bag\n for s in steps {\n match s {\n .one(k, make) => { out[k] = make(out) }\n .many(made) => { for (k, f) in made { out[k] = f(out) } }\n .keep(test) => { if !test(out) { return none } }\n }\n }\n return out\n}"
    )
);

// ---- [decide.case-type-var] the case's <T> must appear in a typed name among its fields ----
bad!(
    case_type_var_bad,
    "decide.case-type-var",
    codes::UNKNOWN_TYPE,
    "name Key<T in f64, String>\nunion Step { one(make: (int) -> T) }"
);

// ---- [arg.name-union] a name of one of several kinds is written bare; the kind picks the case ----
ok!(
    name_union_ok,
    "arg.name-union",
    program!(".derive(a, f: (v) => v).target(a)")
);
bad!(
    name_union_bad,
    "arg.name-union",
    codes::NAME_UNKNOWN,
    program!(".derive(a, f: (v) => v).target(zzz)")
);

// ---- [settle.name-union-shape] one field per case and kinds that differ; an ambiguous spelling is refused ----
ok!(
    name_union_shape_ok,
    "settle.name-union-shape",
    program!(".derive(a, f: (v) => v).target(a)")
);
bad!(
    name_union_case_form_bad,
    "settle.name-union-shape",
    codes::NAME_CASE,
    program!(".derive(a, f: (v) => v).target(.col(c: a))"),
    "bare name"
);
bad!(
    name_union_case_form_unlabeled_bad,
    "settle.name-union-shape",
    codes::NAME_CASE,
    program!(".derive(a, f: (v) => v).target(.col(a))")
);
#[test]
fn name_union_case_form_edit_writes_the_bare_name() {
    let _rule: &str = "settle.name-union-shape";
    let fixed = common::fixes(
        program!(".derive(a, f: (v) => v).target(.col(c: a))"),
        codes::NAME_CASE,
        &[],
    );
    assert!(fixed.contains(".target(a)"), "{fixed}");
}
bad!(
    name_union_shape_ambiguous_bad,
    "settle.name-union-shape",
    codes::NAME_AMBIGUOUS,
    program!(".derive(a, f: (v) => v).several([a]).target(a)")
);

// ---- [decide.function-holders] a value holding a function is treated as a function is ----
ok!(
    function_holders_ok,
    "decide.function-holders",
    concat!(
        module!(),
        "fn one(s: Step) -> int { return match s {\n .keep(t) => 1\n _ => 2\n }\n}\nfn all(xs: [Step], p: T) -> int {\n let ys = xs\n let q = p.step\n var n = 0\n for s in ys { n += one(s) }\n for s in q { let t = s\n n += one(t) }\n return n + one(xs[0])\n}\nfn bump(b: T) -> T { return b }"
    )
);
bad!(
    function_holders_var_bad,
    "decide.function-holders",
    codes::FN_VALUE,
    concat!(module!(), "fn f(s: Step) -> int {\n var t = s\n return 1\n}")
);
bad!(
    function_holders_var_list_bad,
    "decide.function-holders",
    codes::FN_VALUE,
    concat!(module!(), "fn f(p: T) -> int {\n var t = p.step\n return 1\n}")
);
bad!(
    function_holders_return_bad,
    "decide.function-holders",
    codes::FN_VALUE,
    concat!(module!(), "fn f(s: Step) -> Step { return s }")
);
bad!(
    function_holders_return_list_bad,
    "decide.function-holders",
    codes::FN_VALUE,
    concat!(module!(), "fn f(p: T) -> [Step] { return p.step }")
);
bad!(
    function_holders_top_let_bad,
    "decide.function-holders",
    codes::FN_VALUE,
    concat!(module!(), "let top: [Step] = []")
);
bad!(
    function_holders_record_field_bad,
    "decide.function-holders",
    codes::FN_VALUE,
    concat!(module!(), "record R { s: Step }")
);
bad!(
    function_holders_state_bad,
    "decide.function-holders",
    codes::FN_VALUE,
    concat!(module!(), "record R { s: [Step] = [] }")
);

// ---- [settle.builder-names] a step function or a union-list case named like a field clashes ----
bad!(
    builder_names_fn_bad,
    "settle.builder-names",
    codes::BUILDER_STEP,
    "builder B { a: int }\nfn a(b: B) -> B { return b }"
);
bad!(
    builder_names_case_bad,
    "settle.builder-names",
    codes::BUILDER_STEP,
    "union U { title(x: int) }\nbuilder B { title: String, steps: [U] }"
);
ok!(
    builder_names_ok,
    "settle.builder-names",
    "union U { add(x: int) }\nbuilder B { title: String, steps: [U] }\nfn other(b: B) -> B { return b }"
);

// ---- [settle.empty-case] a case with no fields is called with empty parentheses ----
ok!(
    empty_case_ok,
    "settle.empty-case",
    concat!(
        "union U { go, add(x: int) }\npub builder B { step: [U] }\npub language B {}\n",
        "pub let p = B().go().add(1)"
    )
);
bad!(
    empty_case_bad,
    "settle.empty-case",
    codes::ARITY,
    concat!(
        "union U { go, add(x: int) }\npub builder B { step: [U] }\npub language B {}\n",
        "pub let p = B().go(1)"
    )
);

// ---- [case.type-var] <T> must be fixed by a typed name among the case's own fields ----
bad!(
    case_type_var_unfixed_bad,
    "case.type-var",
    codes::UNKNOWN_TYPE,
    "name Key<T in f64, String>\nunion Step { one(k: new Key<f64>, make: (int) -> T) }"
);
ok!(
    case_type_var_fixed_ok,
    "decide.case-type-var",
    "name Key<T in f64, String>\nunion Step { one(k: new Key<T>, make: (int) -> T), many(made: [Key<T>: (int) -> T]) }"
);

// ---- [builder.union-list] the field's own name is no step: its cases are ----
#[test]
fn union_list_field_called_by_name_is_refused_with_its_cases_named() {
    let c = common::refuses(
        concat!(module!(), "pub let p = T().title(\"t\").step(a)"),
        codes::BUILDER_STEP,
    );
    let text = common::describe(&c);
    assert!(text.contains("`step`"), "{text}");
    for case in ["add", "sortBy", "derive", "keep", "several", "pair"] {
        assert!(text.contains(case), "the tip names the case `{case}`: {text}");
    }
}
#[test]
fn union_list_cases_still_work_beside_the_refused_field_name() {
    common::accepts(program!(".derive(a, f: (v) => v).add(a)"));
}

// A case's lambda may give `<T>?` (a cell may be empty): the name's type is still `<T>`.
ok!(
    case_type_var_optional_ok,
    "case.type-var",
    "name Key<T in f64, String> shared\ntype Bag = [Key<T>: T]\nunion Step { one(k: new Key<T>, make: (Bag) -> T?) }\npub builder B { step: [Step], keep: (Bag) -> bool }\npub language B {}\npub let p = B().one(a, make: (b) => 2.5).one(c, make: (b) => \"x\").keep((b) => (b[a] ?? 0.0) > 1.0)"
);
bad!(
    case_type_var_optional_bad,
    "case.type-var",
    codes::LITERAL_RANGE,
    "name Key<T in f64, String> shared\ntype Bag = [Key<T>: T]\nunion Step { one(k: new Key<T>, make: (Bag) -> T?) }\npub builder B { step: [Step] }\npub language B {}\npub let p = B().one(a, make: (b) => true)"
);
