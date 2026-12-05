//! MODULES.md "Cases in a builder list" and the builder forms that take a union: each case of a
//! union-list field is a step, a case may declare names, and a name of one of several kinds.

mod common;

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
        concat!(module!(), "let p = T().title(\"t\")", $tail)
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
        "let p = T().add(a).drop()"
    )
);

// ---- [case.new-name] a case's field typed `new <Name>` declares a name, written first ----
ok!(
    case_new_name_ok,
    "case.new-name",
    program!(".derive(a, f: (v) => v).sortBy(by: a).several(names: [s1, s2])")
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
    program!(".pair(made: [a: (v) => v, b: (v) => v]).sortBy(by: b)")
);
bad!(
    case_name_map_bad,
    "case.name-map",
    codes::NAME_DECLARED,
    program!(".pair(made: [\"a\": (v) => v])")
);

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
    program!(".derive(a, f: (v) => v).target(.col(c: a))")
);
bad!(
    name_union_shape_ambiguous_bad,
    "settle.name-union-shape",
    codes::NAME_AMBIGUOUS,
    program!(".derive(a, f: (v) => v).several(names: [a]).target(a)")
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
        "let p = B().go().add(1)"
    )
);
bad!(
    empty_case_bad,
    "settle.empty-case",
    codes::ARITY,
    concat!(
        "union U { go, add(x: int) }\npub builder B { step: [U] }\npub language B {}\n",
        "let p = B().go(1)"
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
