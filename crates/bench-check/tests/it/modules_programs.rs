//! MODULES.md "Names a Program declares": a bare identifier in a place typed `<Name>` is that
//! kind's name, inside one Program's `let` (its chain and its lambdas), and a name is a value.

use bench_check::*;

/// A module with two kinds of name and a builder that declares and reads one of them.
macro_rules! module {
    () => {
        concat!(
            "name Col\nname Src\n",
            "pub builder Tab { src: [new Src], col: [Col: (f64) -> f64], show: [Col] }\n",
            "pub language Tab {}\n",
            "fn pick(v: f64, c: Col) -> f64 { return v }\n"
        )
    };
}

macro_rules! program {
    ($tail:literal) => {
        concat!(module!(), "pub let p = Tab()", $tail)
    };
}

// ---- [name.place] a bare identifier in a place typed <Name> is that kind's name ----
ok!(
    name_place_ok,
    "name.place",
    concat!(
        module!(),
        "let x: f64 = 1.5\npub let p = Tab().col(x, (v) => pick(v, y)).col(y, (v) => v).show(x)"
    )
);
bad!(
    name_place_bad,
    "name.place",
    codes::NAME_UNKNOWN,
    program!(".col(x, (v) => pick(v, z))")
);
bad!(
    name_place_outside_bad,
    "name.place",
    codes::UNKNOWN_NAME,
    concat!(module!(), "fn f() -> f64 { return pick(1.0, x) }")
);

// ---- [settle.name-where] bare names resolve inside one Program's let only ----
ok!(
    name_where_ok,
    "settle.name-where",
    program!(".col(x, (v) => v).col(y, (v) => pick(v, x))")
);
bad!(
    name_where_fn_bad,
    "settle.name-where",
    codes::UNKNOWN_NAME,
    concat!(module!(), "fn f() -> [Col] { return [x] }")
);
bad!(
    name_where_let_bad,
    "settle.name-where",
    codes::UNKNOWN_NAME,
    concat!(module!(), "let c: Col = x")
);
// The 2026-12-14 dmg dogfood: a top-level `fn` naming a name this file's Program declares gets
// the A001 tip that names the Program, says only its chain's lambdas can name it, and points at
// the parameter pattern — not "declare it".
bad!(
    name_where_fn_program_who_bad,
    "settle.name-where",
    codes::UNKNOWN_NAME,
    concat!(
        module!(),
        "pub let p = Tab().col(x, (v) => v)\nfn f() -> [Col] { return [x] }"
    ),
    "The Program `p` in this file declares it"
);
bad!(
    name_where_fn_program_how_bad,
    "settle.name-where",
    codes::UNKNOWN_NAME,
    concat!(
        module!(),
        "pub let p = Tab().col(x, (v) => v)\nfn f() -> [Col] { return [x] }"
    ),
    "parameter of kind `Col`"
);
// A name no Program declares still gets the plain tip.
bad!(
    name_where_fn_plain_tip_bad,
    "settle.name-where",
    codes::UNKNOWN_NAME,
    concat!(module!(), "fn f() -> [Col] { return [x] }"),
    "Declare it with `let`"
);

// ---- [decide.name-vs-local] a local of the kind that fits wins; any other never hides a name ----
ok!(
    name_vs_local_ok,
    "decide.name-vs-local",
    program!(
        ".col(x, (v) => { var t = v\n let cs: [Col] = [x, y]\n for c in cs { t = pick(t, c) }\n return t }).col(y, (v) => v)"
    )
);
bad!(
    name_vs_local_bad,
    "decide.name-vs-local",
    codes::NAME_UNKNOWN,
    program!(".col(x, (v) => pick(v, v))")
);

// ---- [name.value] a name is a value: stored, keyed, compared with == and != ----
ok!(
    name_value_ok,
    "name.value",
    concat!(
        module!(),
        "record Pin { c: Col, on: bool }\nfn mk(c: Col) -> [Pin] { return [Pin(c: c, on: true)] }\nfn same(a: Col, b: Col) -> bool { return a == b && !(a != b) }\nfn keyed(c: Col) -> [Col: int] { var m: [Col: int] = []\n m[c] = 1\n return m }"
    )
);
bad!(
    name_value_order_bad,
    "name.value",
    codes::BAD_OPERAND,
    concat!(module!(), "fn lt(a: Col, b: Col) -> bool { return a < b }")
);
bad!(
    name_value_kinds_bad,
    "name.value",
    codes::MISMATCH,
    concat!(module!(), "fn eq(a: Col, b: Src) -> bool { return a == b }")
);

// ---- [settle.name-compare] == and != only; a name is never a String ----
ok!(
    name_compare_ok,
    "settle.name-compare",
    concat!(module!(), "fn s(a: Col) -> String { return String(a) }")
);
bad!(
    name_compare_string_bad,
    "settle.name-compare",
    codes::MISMATCH,
    concat!(module!(), "fn s(a: Col) -> String { return a }")
);

// ---- [name.text] a name prints as the identifier ----
ok!(
    name_text_ok,
    "name.text",
    concat!(module!(), "fn s(a: Col) -> String { return \"col {a}!\" + String(a) }")
);
bad!(
    name_text_format_bad,
    "name.text",
    codes::INTERP_TYPE,
    concat!(module!(), "fn s(a: Col) -> String { return \"{a:.2}\" }")
);

// A name in an optional builder field, tested with `!= none`, is a name: `String(p.<f>)` opens it as any use does.
ok!(
    name_text_narrowed_field_ok,
    "name.text",
    "name Col\npub builder B { col: Col?, tag: [new Col] }\npub language B {}\nfn s(p: B) -> String { if p.col != none { return String(p.col) }\n return \"\" }"
);
bad!(
    name_text_untested_field_bad,
    "name.text",
    codes::NOT_NARROWED,
    "name Col\npub builder B { col: Col?, tag: [new Col] }\npub language B {}\nfn s(p: B) -> String { return String(p.col) }"
);

// Declarations come in any order (`[mod.order]`): a read of a name map is plain when the `language` that makes
// its builder the root comes after the function that reads it.
ok!(
    name_read_language_last_ok,
    "mod.order",
    "name Tab\npub builder B { tab: [Tab: int] }\nfn f(p: B, t: Tab) -> int { return p.tab[t] }\nrecord St { x: int = 0 }\npub language B { fn init(p: B) -> St { return St() } }"
);

// ---- [name.read] reading by a name never fails when this is the only field that declares it ----
ok!(
    name_read_ok,
    "name.read",
    concat!(
        module!(),
        "fn rev(p: Tab, c: Col) -> f64 { let f = p.col[c]\n return f(1.0) }"
    )
);
bad!(
    name_read_own_map_bad,
    "name.read",
    codes::NOT_NARROWED,
    concat!(module!(), "fn rev(m: [Col: f64], c: Col) -> f64 { return m[c] }")
);

// ---- [decide.plain-read] plain only where the read is known to find the name ----
ok!(
    plain_read_ok,
    "decide.plain-read",
    concat!(
        module!(),
        "fn rev(p: Tab, c: Col) -> f64 { let f = p.col[c]\n return f(1.0) }"
    )
);
bad!(
    plain_read_two_fields_bad,
    "decide.plain-read",
    codes::NOT_NARROWED,
    concat!(
        "name Col\npub builder Tab { a: [Col: int], b: [Col: int] }\npub language Tab {}\n",
        "fn rev(p: Tab, c: Col) -> int { return p.a[c] }"
    )
);
bad!(
    plain_read_shared_bad,
    "decide.plain-read",
    codes::NOT_NARROWED,
    concat!(
        "name Col shared\npub builder Tab { a: [Col: int] }\npub language Tab {}\n",
        "fn rev(p: Tab, c: Col) -> int { return p.a[c] }"
    )
);
bad!(
    plain_read_nested_bad,
    "decide.plain-read",
    codes::NOT_NARROWED,
    concat!(
        "name Col\nbuilder Sub { a: [Col: int] }\npub builder Tab { s: [Sub] }\npub language Tab {}\n",
        "fn rev(p: Sub, c: Col) -> int { return p.a[c] }"
    )
);

// ---- [name.pub] another file of the package may use a pub kind; a private one is refused ----
ok_files!(
    name_pub_ok,
    "name.pub",
    "use \"kinds.bench\" { Col }\nfn f(c: Col) -> String { return String(c) }",
    &[("kinds.bench", "pub name Col")]
);
bad_files!(
    name_pub_bad,
    "name.pub",
    codes::USE_UNRESOLVED,
    "use \"kinds.bench\" { Col }\nfn f(c: Col) -> String { return String(c) }",
    &[("kinds.bench", "name Col")]
);

// ---- [pkg.kinds-nominal] two modules' kinds of one spelling are two kinds ----
ok_files!(
    kinds_nominal_ok,
    "pkg.kinds-nominal",
    "use \"a.bench\" { Col }\nfn f(c: Col) -> String { return String(c) }",
    &[("a.bench", "pub name Col")]
);
bad_files!(
    kinds_nominal_bad,
    "pkg.kinds-nominal",
    codes::MISMATCH,
    "use \"a.bench\" { Col as ACol }\nuse \"b.bench\" { Col as BCol }\nfn f(a: ACol, b: BCol) -> bool { return a == b }",
    &[("a.bench", "pub name Col"), ("b.bench", "pub name Col")]
);

// ---- [pkg.per-program] a name belongs to its Program and kind: it is no value of another kind ----
ok!(
    per_program_ok,
    "pkg.per-program",
    program!(".src(a).col(a, (v) => v).show(a)")
);
bad!(
    per_program_bad,
    "pkg.per-program",
    codes::NAME_UNKNOWN,
    program!(".src(a).col(b, (v) => v).show(a)")
);

// ---- [settle.program-def] only a top-level `pub let` of a language's root builder is a Program ----
ok!(
    program_def_ok,
    "settle.program-def",
    concat!(module!(), "pub let p = Tab().col(x, (v) => v).show(x)")
);
bad!(
    program_def_private_let_bad,
    "settle.program-def",
    codes::NAME_DECLARED,
    concat!(module!(), "let p = Tab().col(x, (v) => v)")
);
ok!(
    program_def_private_value_ok,
    "settle.program-def",
    concat!(module!(), "let p = Tab()")
);
