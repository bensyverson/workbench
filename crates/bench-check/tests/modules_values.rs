//! MODULES.md "Builders" ▸ what a finished chain is: its fields read as plain values, `name`,
//! the function fields it holds, and what `==` and an optional list field may not be.

mod common;

use bench_check::*;

/// A root builder with one field of each kind the hooks read.
macro_rules! module {
    () => {
        concat!(
            "name Op\nrecord Env { attack: f64, release: f64 = 0.5 }\n",
            "pub builder B {\n  title: String,\n  gain: f64 = 0.5,\n  note: String?,\n  tag: [String],\n  op: [new Op],\n  amp: [Op: Env],\n  curve: (f64) -> f64\n}\n",
            "pub language B {}\n"
        )
    };
}

// ---- [value.fields] a finished chain's fields read as plain values ----
ok!(
    value_fields_ok,
    "value.fields",
    concat!(
        module!(),
        "fn f(p: B) -> f64 {\n var t = p.gain + p.curve(1.0)\n if p.note != none { t += 1.0 }\n for o in p.op { t += p.amp[o]?.attack ?? 0.0 }\n return t + f64(p.tag.count) + f64(p.title.chars.count)\n}"
    )
);
bad!(
    value_fields_optional_bad,
    "value.fields",
    codes::NOT_NARROWED,
    concat!(module!(), "fn f(p: B) -> int { return p.note.chars.count }")
);
bad!(
    value_fields_unknown_bad,
    "value.fields",
    codes::NO_MEMBER,
    concat!(module!(), "fn f(p: B) -> int { return p.nope }")
);

// ---- [value.name] every builder value has `name: String` ----
ok!(
    value_name_ok,
    "value.name",
    concat!(module!(), "fn f(p: B) -> String { return p.name }")
);
bad!(
    value_name_bad,
    "value.name",
    codes::MISMATCH,
    concat!(module!(), "fn f(p: B) -> int { return p.name }")
);

// ---- [value.holds-functions] the hooks call a lambda field as `<p>.<f>(<args>)` ----
ok!(
    value_holds_functions_ok,
    "value.holds-functions",
    concat!(module!(), "fn f(p: B, x: f64) -> f64 { return p.curve(x) }")
);
bad!(
    value_holds_functions_bad,
    "value.holds-functions",
    codes::MISMATCH,
    concat!(module!(), "fn f(p: B) -> f64 { return p.curve(\"x\") }")
);

// An optional lambda field, `((f64) -> f64)?`, is tested with `!= none` and then called as any lambda field
// is (`[value.fields]`); an untested call is refused as any optional use is.
ok!(
    value_optional_lambda_field_ok,
    "value.fields",
    "pub builder B { curve: ((f64) -> f64)?, step: f64 }\npub language B {}\nfn f(p: B, x: f64) -> f64 {\n if p.curve != none { return p.curve(x) }\n return x\n}\nfn g(p: B, x: f64) -> f64 { return if p.curve != none { p.curve(x) } else { x } }"
);
bad!(
    value_optional_lambda_field_untested_bad,
    "value.fields",
    codes::NOT_NARROWED,
    "pub builder B { curve: ((f64) -> f64)?, step: f64 }\npub language B {}\nfn f(p: B, x: f64) -> f64 { return p.curve(x) }"
);

// ---- [settle.builder-equality] `==` on a builder value is refused ----
ok!(
    builder_equality_ok,
    "settle.builder-equality",
    concat!(module!(), "fn f(p: B, q: B) -> bool { return p.title == q.title }")
);
bad!(
    builder_equality_bad,
    "settle.builder-equality",
    codes::BAD_OPERAND,
    concat!(module!(), "fn f(p: B, q: B) -> bool { return p == q }")
);

// ---- [settle.optional-list] a list or map field is never optional ----
ok!(
    optional_list_ok,
    "settle.optional-list",
    "pub builder B { tag: [String], note: String? }\npub language B {}"
);
bad!(
    optional_list_bad,
    "settle.optional-list",
    codes::BUILDER_STEP,
    "pub builder B { tag: [String]? }\npub language B {}"
);
bad!(
    optional_map_bad,
    "settle.optional-list",
    codes::BUILDER_STEP,
    "name Op\npub builder B { amp: [Op: int]? }\npub language B {}"
);
