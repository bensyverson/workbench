//! MODULES.md "Checks and problems": `check` returns a list of problems, `describe` says each, a
//! problem is placed with `site(<path>)`, and `reads(<f>, <Name>)` is for build-time code.

mod common;

use bench_check::*;

/// A module with a problem union, a builder of numbers and a table of columns.
macro_rules! module {
    ($hooks:literal) => {
        concat!(
            "name Col\nrecord St { n: int }\nunion Problem { dup(n: int, at: Site), empty, odd(n: int) }\n",
            "pub builder B { t: [int], c: [Col: (f64) -> f64] }\n",
            "pub language B {\n",
            $hooks,
            "\n}\n"
        )
    };
}

// ---- [check.list] `check` lists every problem, not only the first ----
ok!(
    check_list_ok,
    "check.list",
    module!(
        "fn check(p: B) -> [Problem] {\n var found: [Problem] = []\n for (i, x) in p.t.indexed() {\n if x < 0 { found.push(.odd(n: x)) }\n if x == 0 { found.push(.empty) }\n }\n return found\n }"
    )
);
bad!(
    check_list_bad,
    "check.list",
    codes::LANGUAGE,
    module!("fn check(p: B) -> Problem { return .empty }")
);
bad!(
    check_list_one_arg_bad,
    "check.list",
    codes::LANGUAGE,
    module!("fn check(p: B, q: B) -> [Problem] { return [] }")
);

// ---- [check.describe] `describe` says each problem as a `Report` ----
ok!(
    check_describe_ok,
    "check.describe",
    module!(
        "fn check(p: B) -> [Problem] { return [] }\nfn describe(e: Problem) -> Report {\n return match e {\n .dup(n) => Report(message: \"twice: {n}\")\n .empty => Report(level: .warning, message: \"empty\", tip: \"add one\")\n .odd(n) => Report(message: \"odd {n}\")\n }\n }"
    )
);
bad!(
    check_describe_bad,
    "check.describe",
    codes::LANGUAGE,
    module!("fn check(p: B) -> [Problem] { return [] }\nfn describe(e: Problem) -> String { return \"x\" }")
);
bad!(
    check_describe_alone_bad,
    "check.describe",
    codes::LANGUAGE,
    module!("fn describe(e: Problem) -> Report { return Report(message: \"x\") }")
);

// ---- [check.site] `site(<path>)` is a path from a builder value ----
ok!(
    check_site_ok,
    "check.site",
    module!(
        "fn check(p: B) -> [Problem] {\n var found: [Problem] = []\n for (i, x) in p.t.indexed() {\n found.push(.dup(n: x, at: site(p.t[i])))\n }\n return found\n }"
    )
);
bad!(
    check_site_bad,
    "check.site",
    codes::SITE_PATH,
    module!("fn check(p: B) -> [Problem] {\n let n = 3\n return [.dup(n: n, at: site(n + 1))]\n }")
);
bad!(
    check_site_local_bad,
    "check.site",
    codes::SITE_PATH,
    module!("fn check(p: B) -> [Problem] {\n let xs = [1, 2]\n return [.dup(n: 1, at: site(xs[0]))]\n }")
);

// ---- [check.no-site] a problem with no place has no `at`, and its report shows at the `let` ----
ok!(
    check_no_site_ok,
    "check.no-site",
    module!(
        "fn check(p: B) -> [Problem] { return [.empty] }\nfn describe(e: Problem) -> Report {\n return match e {\n .dup(n, at) => Report(message: \"d\", at: at)\n .empty => Report(message: \"empty\")\n .odd(n) => Report(message: \"o\")\n }\n }"
    )
);
bad!(
    check_no_site_bad,
    "check.no-site",
    codes::LABEL,
    module!("fn check(p: B) -> [Problem] { return [.empty(at: site(p.t[0]))] }")
);

// ---- [check.at-copied] `describe` fills `at` itself, from the case's own field ----
ok!(
    check_at_copied_ok,
    "check.at-copied",
    module!(
        "fn describe(e: Problem) -> Report {\n return match e {\n .dup(n, at) => Report(message: \"d{n}\", at: at)\n .empty => Report(message: \"e\")\n .odd(n) => Report(message: \"o\")\n }\n }\nfn check(p: B) -> [Problem] { return [] }"
    )
);
bad!(
    check_at_copied_bad,
    "check.at-copied",
    codes::MISMATCH,
    module!(
        "fn describe(e: Problem) -> Report { return Report(message: \"d\", at: 3) }\nfn check(p: B) -> [Problem] { return [] }"
    )
);

// ---- [check.code] the case's name is the problem's code ----
ok!(
    check_code_ok,
    "check.code",
    module!("fn check(p: B) -> [Problem] { return [.dup(n: 1, at: site(p.t[0])), .empty] }")
);
bad!(
    check_code_bad,
    "check.code",
    codes::NO_MEMBER,
    module!("fn check(p: B) -> [Problem] { return [.duplicate(n: 1)] }")
);

// A case named like a kit code (`A012`, `E001`) is refused: those codes stay the kit's own.
ok!(
    check_code_own_name_ok,
    "check.code",
    "union Problem { duplicate(n: int), tooBig }\npub builder B { t: [int] }\npub language B {\nfn check(p: B) -> [Problem] { return [.tooBig] }\n}"
);
bad!(
    check_code_kit_shaped_bad,
    "check.code",
    codes::LANGUAGE,
    "union Problem { A012(n: int), tooBig }\npub builder B { t: [int] }\npub language B {\nfn check(p: B) -> [Problem] { return [.tooBig] }\n}"
);

// ---- [check.reads] `reads(<f>, <Name>)` gives the names of a kind a function reads ----
ok!(
    check_reads_ok,
    "check.reads",
    module!(
        "fn check(p: B) -> [Problem] {\n let used: [Col] = p.c.values.flatMap((f) => reads(f, Col))\n return if used.count > 5 { [.empty] } else { [] }\n }"
    )
);
bad!(
    check_reads_not_kind_bad,
    "check.reads",
    codes::NAME_KIND,
    module!("fn check(p: B) -> [Problem] {\n let used = p.c.values.flatMap((f) => reads(f, Problem))\n return []\n }")
);
bad!(
    check_reads_not_function_bad,
    "check.reads",
    codes::MISMATCH,
    module!("fn check(p: B) -> [Problem] {\n let used = reads(3, Col)\n return []\n }")
);

// ---- [check.build-only] only `check` and what it calls may call `reads` ----
ok!(
    check_build_only_ok,
    "check.build-only",
    concat!(
        "fn used(p: B) -> [Col] { return p.c.values.flatMap((f) => reads(f, Col)) }\n",
        module!("fn check(p: B) -> [Problem] {\n let u = used(p)\n return if u.count > 5 { [.empty] } else { [] }\n }")
    )
);
bad!(
    check_build_only_bad,
    "check.build-only",
    codes::BUILD_ONLY,
    concat!(
        "fn used(p: B) -> [Col] { return p.c.values.flatMap((f) => reads(f, Col)) }\n",
        module!("fn check(p: B) -> [Problem] { return [] }")
    )
);
bad!(
    check_build_only_hook_bad,
    "check.build-only",
    codes::BUILD_ONLY,
    module!(
        "fn check(p: B) -> [Problem] { return [] }\nfn init(p: B) -> St { return St(n: p.c.values.flatMap((f) => reads(f, Col)).count) }\nfn text(st: St, p: B) -> String { return \"x\" }"
    )
);

// ---- [check.patterns] in `describe` a pattern names the fields it binds, in any order ----
ok!(
    check_patterns_ok,
    "check.patterns",
    module!(
        "fn describe(e: Problem) -> Report {\n return match e {\n .dup(at, n) => Report(message: \"d{n}\", at: at)\n .empty => Report(message: \"e\")\n .odd => Report(message: \"o\")\n }\n }\nfn check(p: B) -> [Problem] { return [] }"
    )
);
bad!(
    check_patterns_bad,
    "check.patterns",
    codes::BAD_PATTERN,
    module!(
        "fn describe(e: Problem) -> Report {\n return match e {\n .dup(nope) => Report(message: \"d\")\n .empty => Report(message: \"e\")\n .odd => Report(message: \"o\")\n }\n }\nfn check(p: B) -> [Problem] { return [] }"
    )
);

// ---- [decide.build-only-code] `reads` and `site`: check, describe, a top-level let; never a run-time hook ----
ok!(
    build_only_code_ok,
    "decide.build-only-code",
    concat!(
        "fn where_(p: B) -> Site { return site(p.t[0]) }\n",
        module!(
            "fn check(p: B) -> [Problem] { return [.dup(n: 1, at: where_(p))] }\nfn describe(e: Problem) -> Report { return Report(message: \"x\") }"
        )
    )
);
bad!(
    build_only_code_run_hook_bad,
    "decide.build-only-code",
    codes::BUILD_ONLY,
    module!("fn init(p: B) -> St { return St(n: p.c.values.flatMap((f) => reads(f, Col)).count) }")
);
bad!(
    build_only_code_shared_bad,
    "decide.build-only-code",
    codes::BUILD_ONLY,
    concat!(
        "fn where_(p: B) -> Site { return site(p.t[0]) }\n",
        module!(
            "fn check(p: B) -> [Problem] { return [.dup(n: 1, at: where_(p))] }\nfn init(p: B) -> St { let s = where_(p)\n return St(n: 1) }"
        )
    )
);

// ---- [settle.site-paths] a path of fields and indexes that stops at a union item, tuple, lambda or param ----
ok!(
    site_paths_ok,
    "settle.site-paths",
    concat!(
        "fn at_col(p: B, k: Col) -> Site { return site(p.c[k]) }\n",
        module!(
            "fn check(p: B) -> [Problem] {\n var found: [Problem] = []\n for k in p.c.keys { found.push(.dup(n: 1, at: at_col(p, k))) }\n return found\n }"
        )
    )
);
ok!(
    site_paths_item_ok,
    "settle.site-paths",
    "union Problem { dup(n: int, at: Site) }\nunion Step { a(x: int), b }\npub builder B { f: (int) -> int, g: Param<f64>, s: [Step] }\npub language B { fn check(p: B) -> [Problem] { return [.dup(n: 1, at: site(p.f)), .dup(n: 2, at: site(p.g)), .dup(n: 3, at: site(p.s[0]))] } }"
);
bad!(
    site_paths_tuple_bad,
    "settle.site-paths",
    codes::SITE_PATH,
    "union Problem { dup(n: int, at: Site) }\npub builder B { pair: (int, int) }\npub language B { fn check(p: B) -> [Problem] { return [.dup(n: 1, at: site(p.pair.0))] } }"
);
bad!(
    site_paths_param_bad,
    "settle.site-paths",
    codes::SITE_PATH,
    "union Problem { dup(n: int, at: Site) }\npub builder B { g: Param<f64> }\npub language B { fn check(p: B) -> [Problem] { return [.dup(n: 1, at: site(p.g.value))] } }"
);

// A path may pass through an optional read (session 52): `Frame` is declared by two fields, so
// `p.source[f]` is optional ([decide.plain-read]), and a site is not a value.
macro_rules! two_fields {
    ($body:literal) => {
        concat!(
            "name Frame\nunion Problem { dup(n: int, at: Site) }\n",
            "pub builder Src { numbers: [int] }\npub builder B { source: [Frame: Src], table: [Frame: Src] }\n",
            "fn problems(p: B) -> [Problem] {\nvar found: [Problem] = []\nfor (f, s) in p.source {\n",
            $body,
            "\n}\nreturn found\n}\npub language B { fn check(p: B) -> [Problem] { return problems(p) } }\n"
        )
    };
}
ok!(
    site_path_through_optional_ok,
    "settle.site-paths",
    two_fields!(
        "found.push(.dup(n: 1, at: site(p.source[f].numbers[0])))\nfound.push(.dup(n: 2, at: site(p.source[f])))"
    )
);
bad!(
    site_path_value_read_still_refused_bad,
    "settle.site-paths",
    codes::NOT_NARROWED,
    two_fields!("let n = p.source[f].numbers[0]\nfound.push(.dup(n: n, at: site(p.source[f])))")
);

// ---- [settle.value-name] in a nested builder value, `name` is the Program's name ----
ok!(
    value_name_ok,
    "settle.value-name",
    "builder Tap { at: int }\nbuilder B { tap: Tap }\nfn label(t: Tap) -> String { return t.name }\npub let p = B().tap(Tap().at(1))"
);
bad!(
    value_name_record_bad,
    "settle.value-name",
    codes::NO_MEMBER,
    "record R { at: int }\nfn label(r: R) -> String { return r.name }"
);

// ---- [settle.kit-types] `Site` and `Rng` are opaque, `Time` is a record, `<rng>.next()` changes the Rng ----
ok!(
    kit_types_ok,
    "settle.kit-types",
    "union Problem { dup(n: int, at: Site) }\nrecord St { n: int }\npub builder B { t: [int] }\npub language B {\nfn check(p: B) -> [Problem] { return [.dup(n: 1, at: site(p.t[0]))] }\nfn init(p: B) -> St { return St(n: 0) }\nfn step(st: inout St, p: B, t: Time, rng: inout Rng) { let r = rng.next()\n st.n += if r < 0.5 && t.dt > 0.0 { 1 } else { 0 }\n }\n}"
);
bad!(
    kit_types_site_made_bad,
    "settle.kit-types",
    codes::KIT_OPAQUE,
    "fn f() -> Site { return Site(id: 1) }"
);
bad!(
    kit_types_rng_open_bad,
    "settle.kit-types",
    codes::KIT_OPAQUE,
    "fn f(r: Rng) -> u32 { return r.state }"
);
bad!(
    kit_types_rng_changed_bad,
    "settle.kit-types",
    codes::NOT_ASSIGNABLE,
    "fn f(r: Rng) -> f64 { return r.next() }"
);
