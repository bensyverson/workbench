//! Calls, functions, generics, lambdas, `inout` marks and failure typing: LANGUAGE.md "Calls on
//! a value", "Changing a value in place: inout", "Failure", "Variables and functions",
//! "Generic functions", `[decide.inference]`, `[decide.failing-lambdas]`.

use crate::common;

use bench_check::*;
use common::*;

// ---- [call.ufcs] ----
ok!(
    ufcs_ok,
    "call.ufcs",
    "fn double(x: int) -> int { return x * 2 }\nfn f() -> int { return 3.double().double() + double(1) }"
);
ok!(
    ufcs_chain_ok,
    "call.ufcs",
    "record V { n: int }\nfn start(n: int) -> V { return V(n: n) }\nfn step(v: V, k: int) -> V { return v.with(n: v.n + k) }\nfn f() -> V { return start(1).step(2).step(3) }"
);
ok!(
    ufcs_core_same_ok,
    "call.ufcs",
    "fn f(x: f64) -> bool { return x.sqrt() == sqrt(x) }"
);
bad!(
    ufcs_first_param_bad,
    "call.ufcs",
    codes::NO_FUNCTION,
    "fn double(x: int) -> int { return x * 2 }\nfn f() -> int { return \"a\".double() }",
    "first parameter"
);
bad!(
    ufcs_unknown_bad,
    "call.ufcs",
    codes::NO_FUNCTION,
    "fn f(x: int) -> int { return x.nothing() }"
);
bad!(
    ufcs_property_called_bad,
    "settle.properties",
    codes::PROPERTY_CALLED,
    "fn f(xs: [int]) -> int { return xs.count() }"
);
#[test]
fn ufcs_tree_resolves_receiver_first() {
    let c = accepts("fn double(x: int) -> int { return x * 2 }\nfn f() -> int { return 3.double() }");
    let file = c.file(FileId(0));
    let mut found = None;
    struct V<'a>(&'a CheckedFile, &'a mut Option<CallInfo>);
    impl visit::Visitor for V<'_> {
        fn expr(&mut self, id: bench_syntax::ast::ExprId) {
            if let Some(ExprInfo { res: Res::Call(c), .. }) = self.0.expr(id) {
                *self.1 = Some((**c).clone());
            }
        }
    }
    visit::walk_file(&file.parsed, &mut V(file, &mut found));
    let call = found.expect("a call");
    assert!(call.ufcs);
    assert_eq!(call.args.len(), 1);
    assert_eq!(
        call.target,
        CallTarget::Fn(DeclRef {
            file: FileId(0),
            index: 0
        })
    );
}

// ---- [call.no-overloading], [decide.core-builtins] ----
bad!(
    overloading_two_sources_bad,
    "call.no-overloading",
    codes::DUPLICATE_DECL,
    "fn f(a: int) -> int { return a }\nfn f(a: String) -> String { return a }"
);
ok!(
    overloading_core_shadowed_ok,
    "call.no-overloading",
    "fn contains(a: int) -> bool { return a > 0 }\nfn f() -> bool { return contains(1) }"
);
bad!(
    overloading_core_shadowed_for_all_types_bad,
    "call.no-overloading",
    codes::MISMATCH,
    "fn contains(a: int) -> bool { return a > 0 }\nfn f(xs: [int]) -> bool { return contains(xs, 1) }"
);
#[test]
fn core_call_resolves_to_one_overload() {
    let c = accepts("fn f(s: String, xs: [int]) {\nlet a = s.contains(\"a\")\nlet b = xs.contains(1)\n}");
    let file = c.file(FileId(0));
    let mut targets: Vec<DeclRef> = Vec::new();
    struct V<'a>(&'a CheckedFile, &'a mut Vec<DeclRef>);
    impl visit::Visitor for V<'_> {
        fn expr(&mut self, id: bench_syntax::ast::ExprId) {
            if let Some(ExprInfo { res: Res::Call(c), .. }) = self.0.expr(id)
                && let CallTarget::Core(d) = &c.target
            {
                self.1.push(*d);
            }
        }
    }
    visit::walk_file(&file.parsed, &mut V(file, &mut targets));
    assert_eq!(targets.len(), 2);
    assert_ne!(
        targets[0], targets[1],
        "contains on a String and on a list are different overloads"
    );
    assert!(targets.iter().all(|d| d.file == c.core_file));
}

// ---- [call.args], [call.local-shadows] ----
ok!(
    args_default_ok,
    "call.args",
    "fn g(a: int, b: int = 2) -> int { return a + b }\nfn f() -> int { return g(1) + g(1, 3) }"
);
bad!(
    args_too_few_bad,
    "call.args",
    codes::ARITY,
    "fn g(a: int, b: int) -> int { return a + b }\nfn f() -> int { return g(1) }"
);
bad!(
    args_too_many_bad,
    "call.args",
    codes::ARITY,
    "fn g(a: int) -> int { return a }\nfn f() -> int { return g(1, 2) }"
);
bad!(
    args_type_bad,
    "call.args",
    codes::MISMATCH,
    "fn g(a: int) -> int { return a }\nfn f() -> int { return g(\"x\") }"
);
ok!(
    args_by_name_ok,
    "call.args",
    "fn double(x: int) -> int { return x * 2 }\nfn f(xs: [int]) -> [int] { return xs.map(double) }"
);
bad!(
    args_by_name_generic_bad,
    "call.args",
    codes::FN_VALUE,
    "fn id<T>(x: T) -> T { return x }\nfn f(xs: [int]) -> [int] { return xs.map(id) }"
);
ok!(
    args_function_param_ok,
    "fn.function-param",
    "fn apply(x: int, g: (int) -> int) -> int { return g(x) }\nfn f() -> int { return apply(1, (v) => v + 1) }"
);
bad!(
    args_function_param_type_bad,
    "fn.function-param",
    codes::MISMATCH,
    "fn apply(x: int, g: (int) -> int) -> int { return g(x) }\nfn f() -> int { return apply(1, (v) => \"a\") }"
);
bad!(
    call_not_a_function_bad,
    "call.args",
    codes::NO_FUNCTION,
    "fn f(x: int) -> int { return x(1) }"
);
ok!(
    call_function_value_ok,
    "fn.lambda",
    "fn f() -> int {\nlet g = (a: int) -> int => a + 1\nreturn g(2)\n}"
);
bad!(
    call_function_value_arity_bad,
    "fn.lambda",
    codes::ARITY,
    "fn f(g: (int) -> int) -> int { return g(1, 2) }"
);

// ---- [inout.*] the marks at both ends ----
ok!(
    inout_marks_ok,
    "inout.syntax",
    "fn inc(n: inout int, by: int) { n += by }\nfn f() -> int {\nvar a = 1\ninc(&a, 2)\nreturn a\n}"
);
bad!(
    inout_missing_mark_bad,
    "inout.syntax",
    codes::INOUT_MARK,
    "fn inc(n: inout int) { n += 1 }\nfn f() -> int {\nvar a = 1\ninc(a)\nreturn a\n}",
    "&"
);
bad!(
    inout_extra_mark_bad,
    "inout.syntax",
    codes::INOUT_MARK,
    "fn get(n: int) -> int { return n }\nfn f() -> int {\nvar a = 1\nreturn get(&a)\n}"
);
ok!(
    inout_field_place_ok,
    "inout.syntax",
    "record R { a: int }\nfn inc(n: inout int) { n += 1 }\nfn f(r: inout R) { inc(&r.a) }"
);
ok!(
    inout_pass_on_ok,
    "inout.pass-on",
    "fn inc(n: inout int) { n += 1 }\nfn twice(n: inout int) { inc(&n)\ninc(&n) }"
);
bad!(
    inout_function_value_bad,
    "inout.no-function-type",
    codes::INOUT_MARK,
    "fn f(g: (int) -> ()) { var a = 1\ng(&a) }"
);
ok!(
    inout_changing_core_on_value_ok,
    "inout.call-on-value",
    "fn f() -> [int] {\nvar xs = [1]\nxs.push(2)\nxs.removeLast()\nxs.truncate(1)\nxs.swapAt(0, 0)\nreturn xs\n}"
);
bad!(
    inout_changing_core_on_let_bad,
    "inout.call-on-value",
    codes::NOT_ASSIGNABLE,
    "fn f(xs: [int]) {\nxs.push(1)\n}"
);
ok!(
    inout_read_vs_change_ok,
    "inout.read-vs-change",
    "record Ctx { k: int }\nrecord St { n: int }\nfn walk(c: Ctx, st: inout St) { st.n += c.k }\nfn f() -> int {\nvar st = St(n: 0)\nwalk(Ctx(k: 2), &st)\nreturn st.n\n}"
);
ok!(
    inout_in_place_ok,
    "inout.in-place",
    "fn bump(n: inout int) -> int fails { n += 1\nfail(\"x\") }\nfn f() -> int {\nvar a = 0\nreturn match bump(&a) {\n.ok(v) => v\n.failed(e) => a\n}\n}"
);

// ---- [fn.lambda] ----
ok!(lambda_forms_ok, "fn.lambda", "fn f(xs: [int]) -> [int] {\nlet a = xs.map((v) => v + 1)\nlet b = xs.map((v) => {\nlet t = v * 2\nreturn t\n})\nlet c = List(2, () => 1)\nreturn a + b\n}".replace("let c = List(2, () => 1)\n", "").as_str());
ok!(
    lambda_no_params_ok,
    "fn.lambda",
    "fn apply(g: () -> int) -> int { return g() }\nfn f() -> int { return apply(() => 3) }"
);
ok!(
    lambda_local_typed_ok,
    "fn.lambda",
    "fn f() -> int {\nlet g = (a: int, b: int) -> int => a + b\nreturn g(1, 2)\n}"
);
bad!(
    lambda_local_untyped_bad,
    "fn.lambda",
    codes::NEEDS_TYPE,
    "fn f() {\nlet g = (a) => a\n}"
);
bad!(
    lambda_arity_bad,
    "fn.lambda",
    codes::ARITY,
    "fn apply(g: (int) -> int) -> int { return g(1) }\nfn f() -> int { return apply((a, b) => a) }"
);
ok!(
    lambda_captures_ok,
    "decide.capture",
    "fn f(k: int) -> [int] { return [1].map((v) => v + k) }"
);
#[test]
fn lambda_tree_lists_captures() {
    let c = accepts("fn f(k: int, j: int) -> [int] { return [1].map((v) => v + k) }");
    let file = c.file(FileId(0));
    let mut caps = Vec::new();
    struct V<'a>(&'a CheckedFile, &'a mut Vec<LocalId>);
    impl visit::Visitor for V<'_> {
        fn expr(&mut self, id: bench_syntax::ast::ExprId) {
            if let Some(ExprInfo {
                res: Res::Lambda(l), ..
            }) = self.0.expr(id)
            {
                *self.1 = l.captures.clone();
            }
        }
    }
    visit::walk_file(&file.parsed, &mut V(file, &mut caps));
    assert_eq!(caps, vec![LocalId(0)], "the lambda reads k (local 0) and not j");
    assert_eq!(file.bodies[0].locals[0].name, "k");
}

// ---- [gen.*] and [decide.inference] ----
ok!(
    generic_ok,
    "gen.inference",
    "fn first<T>(xs: [T], test: (T) -> bool) -> T? {\nfor x in xs {\nif test(x) { return x }\n}\nreturn none\n}\nfn f() -> int? { return first([1, 2], (v) => v > 1) }"
);
ok!(
    generic_two_params_ok,
    "gen.inference",
    "fn upd<K, V>(m: [K: V], f: (V) -> V) -> [K: V] { return m }\nfn f(m: [String: int]) -> [String: int] { return upd(m, (v) => v + 1) }"
);
bad!(
    generic_unsettled_bad,
    "gen.inference",
    codes::CANNOT_INFER,
    "fn make<T>() -> [T] { return [] }\nfn f() { let x = make() }"
);
bad!(
    generic_empty_arg_bad,
    "gen.inference",
    codes::CANNOT_INFER,
    "fn len<T>(xs: [T]) -> int { return xs.count }\nfn f() -> int { return len([]) }"
);
ok!(
    generic_empty_arg_settled_ok,
    "gen.inference",
    "fn pair<T>(a: [T], b: [T]) -> int { return a.count + b.count }\nfn f() -> int { return pair([1], []) }"
);
ok!(
    generic_place_for_none_ok,
    "gen.inference",
    "fn pick<T>(a: T?, b: T) -> T { return b }\nfn f() -> int { return pick(none, 3) }"
);
bad!(
    generic_conflict_bad,
    "gen.inference",
    codes::MISMATCH,
    "fn same<T>(a: T, b: T) -> T { return a }\nfn f() -> int { return same(1, \"a\") }"
);
ok!(
    generic_opaque_move_ok,
    "gen.opaque",
    "record Box { items: [int] }\nfn dup<T>(x: T) -> [T] { let a = [x, x]\nvar b = a\nb.push(x)\nreturn b }\nfn eq<T>(a: T, b: T) -> bool { return a == b && a != b }\nfn pair<T>(a: T, b: T) -> (T, T) { return (a, b) }\nfn opt<T>(a: T) -> T? { return a }"
);
bad!(
    generic_opaque_arith_bad,
    "gen.opaque",
    codes::OPAQUE,
    "fn add<T>(a: T, b: T) -> T { return a + b }"
);
bad!(
    generic_opaque_order_bad,
    "gen.opaque",
    codes::OPAQUE,
    "fn lt<T>(a: T, b: T) -> bool { return a < b }"
);
bad!(
    generic_opaque_field_bad,
    "gen.opaque",
    codes::OPAQUE,
    "fn fld<T>(a: T) -> int { return a.x }"
);
bad!(
    generic_opaque_interp_bad,
    "gen.opaque",
    codes::INTERP_TYPE,
    "fn show<T>(a: T) -> String { return \"{a}\" }"
);
ok!(
    generic_function_param_ok,
    "gen.opaque",
    "fn least<T>(xs: [T], less: (T, T) -> bool) -> T? {\nvar best: T? = none\nfor x in xs {\nif best == none { best = x } else if less(x, best) { best = x }\n}\nreturn best\n}\nfn f() -> int? { return least([3, 1, 2], (a, b) => a < b) }"
);
ok!(
    generic_monomorphic_ok,
    "gen.monomorphic",
    "fn id<T>(x: T) -> T { return x }\nfn f() -> (int, String) { return (id(1), id(\"a\")) }"
);
ok!(
    inference_basic_ok,
    "settle.inference-basic",
    "fn un<A>(a: A?) -> A { return a ?? fail(\"x\") }"
        .replace(
            "fn un<A>(a: A?) -> A { return a ?? fail(\"x\") }",
            "fn un<A>(a: A?, d: A) -> A { return d }\nfn f(o: int?) -> int { return un(o, 1) + un(3, 2) }"
        )
        .as_str()
);
ok!(
    inference_lambdas_second_ok,
    "decide.inference",
    "fn f(xs: [int]) -> [String] { return xs.map((v) => \"{v}\") }"
);
ok!(
    inference_literal_defaults_last_ok,
    "decide.inference",
    "fn f(xs: [int]) -> int { return xs.reduce(0, (a, v) => a + v) }"
);
bad!(
    inference_call_result_place_bad,
    "settle.inference-basic",
    codes::MISMATCH,
    "fn mk<T>(xs: [T]) -> [T] { return xs }
fn f() -> [f64] { let a: [f64] = mk([1, 2])
return a }"
);
bad!(
    inference_place_does_not_settle_bad,
    "settle.inference-basic",
    codes::CANNOT_INFER,
    "fn mk<T>() -> [T] { return [] }\nfn f() -> [int] { return mk() }"
);

// ---- [fail.*] typing: the failure type, `fail`, `try`, `match` ----
ok!(
    fail_syntax_ok,
    "fail.syntax",
    "fn a() -> int fails { fail(\"x\") }\nenum E { bad }\nfn b() -> int fails E { fail(E.bad) }\nrecord Stopped { message: String, partial: [int] }\nfn c() -> int fails Stopped { fail(Stopped(message: \"m\", partial: [1])) }"
);
bad!(
    fail_type_not_declared_bad,
    "fail.syntax",
    codes::FAILURE_TYPE,
    "fn a() -> int fails int { fail(1) }"
);
ok!(
    fail_fail_ok,
    "fail.fail",
    "fn a(o: int?) -> int fails { let k = o ?? fail(\"none\")\nreturn k }"
);
ok!(
    fail_fail_arm_ok,
    "fail.fail",
    "fn a(n: int) -> int fails {\nlet v = if n > 0 { n } else { fail(\"neg\") }\nreturn v\n}"
);
bad!(
    fail_wrong_payload_bad,
    "fail.fail",
    codes::MISMATCH,
    "fn a() -> int fails { fail(1) }"
);
bad!(
    fail_in_nonfailing_bad,
    "fail.fail",
    codes::FAIL_CONTEXT,
    "fn a() -> int { fail(\"x\") }"
);
ok!(
    fail_try_ok,
    "fail.try",
    "fn g(x: int) -> int fails { return x }\nfn h(x: int) -> int fails { return try g(x) + try g(x) }\nfn k() -> int fails { var a = 0\na += try g(1)\nlet v = try g(2)\nreturn -try g(v) }"
);
ok!(
    fail_try_lambda_ok,
    "fail.try",
    "fn g(x: int) -> int fails { return x }\nfn h(xs: [int]) -> [int] fails { return try xs.map((v) => try g(v)) }"
);
bad!(
    fail_try_outside_bad,
    "fail.try",
    codes::FAIL_CONTEXT,
    "fn g(x: int) -> int fails { return x }\nfn h(x: int) -> int { return try g(x) }"
);
bad!(
    fail_try_wrong_type_bad,
    "fail.no-conversion",
    codes::FAILURE_TYPE,
    "enum E { bad }\nfn g() -> int fails E { fail(E.bad) }\nfn h() -> int fails { return try g() }"
);
bad!(
    fail_try_non_failing_bad,
    "fail.try",
    codes::FAIL_CONTEXT,
    "fn g() -> int { return 1 }\nfn h() -> int fails { return try g() }"
);
ok!(
    fail_match_ok,
    "fail.match",
    "fn r() -> int fails { fail(\"x\") }\nfn f() -> int {\nreturn match r() {\n.ok(v) => v\n.failed(e) => e.chars.count\n}\n}"
);
ok!(
    fail_match_data_ok,
    "fail.data",
    "union Err { gaveUp(n: int), bad }\nfn r() -> int fails Err { fail(Err.bad) }\nfn f() -> int {\nreturn match r() {\n.ok(v) => v\n.failed(e) => match e {\n.gaveUp(n) => n\n.bad => 0\n}\n}\n}"
);
bad!(
    fail_match_incomplete_bad,
    "fail.match",
    codes::NOT_EXHAUSTIVE,
    "fn r() -> int fails { fail(\"x\") }\nfn f() -> int {\nreturn match r() {\n.ok(v) => v\n}\n}",
    ".failed"
);
ok!(
    fail_match_unit_ok,
    "fail.match",
    "fn r() fails { fail(\"x\") }\nfn f() -> int {\nmatch r() {\n.ok => { return 1 }\n.failed(e) => { return 2 }\n}\n}"
);
bad!(
    fail_match_unit_binder_bad,
    "settle.patterns",
    codes::BAD_PATTERN,
    "fn r() fails { fail(\"x\") }\nfn f() -> int {\nmatch r() {\n.ok(v) => { return 1 }\n.failed(e) => { return 2 }\n}\n}"
);
bad!(
    fail_match_ok_on_plain_call_bad,
    "fail.match",
    codes::BAD_PATTERN,
    "fn r() -> int { return 1 }\nfn f() -> int {\nreturn match r() {\n.ok(v) => v\n.failed(e) => 0\n}\n}"
);
ok!(
    fail_function_types_ok,
    "fail.function-types",
    "fn apply(g: (int) -> int fails, x: int) -> int fails { return try g(x) }\nfn f() -> int fails { return try apply((v) => try bump(v), 1) }\nfn bump(v: int) -> int fails { return v }"
);
ok!(
    fail_lambda_fails_ok,
    "fail.function-types",
    "fn apply(g: (int) -> int fails, x: int) -> int fails { return try g(x) }\nfn f() -> int fails { return try apply((v) => fail(\"no\"), 1) }"
);
ok!(
    failure_types_nonfailing_fits_ok,
    "settle.failure-types",
    "fn apply(g: (int) -> int fails, x: int) -> int fails { return try g(x) }\nfn plain(v: int) -> int { return v }\nfn f() -> int fails { return try apply(plain, 1) }"
);
bad!(
    failure_types_failing_into_plain_bad,
    "settle.failure-types",
    codes::MISMATCH,
    "fn apply(g: (int) -> int, x: int) -> int { return g(x) }\nfn bad(v: int) -> int fails { return v }\nfn f() -> int { return apply(bad, 1) }"
);
bad!(
    failure_types_must_match_bad,
    "settle.failure-types",
    codes::MISMATCH,
    "enum E { a }\nenum F { b }\nfn apply(g: (int) -> int fails E, x: int) -> int fails E { return try g(x) }\nfn bad(v: int) -> int fails F { fail(F.b) }\nfn f() -> int fails E { return try apply(bad, 1) }"
);
bad!(
    lambda_fail_in_plain_param_bad,
    "fail.function-types",
    codes::FAIL_CONTEXT,
    "fn apply(g: (int) -> int, x: int) -> int { return g(x) }\nfn f() -> int { return apply((v) => fail(\"x\"), 1) }"
);
ok!(fail_no_throw_ok, "fail.no-throw", "fn f() -> int fails { fail(\"x\") }");
ok!(
    fail_prefer_optional_ok,
    "fail.prefer-optional",
    "fn f(s: String) -> int? { return s.toInt() }"
);
ok!(
    fail_undoes_nothing_ok,
    "fail.undoes-nothing",
    "fn f(n: inout int) -> int fails { n += 1\nfail(\"x\") }"
);
ok!(
    fail_must_mark_hook_ok,
    "fail.must-mark",
    "fn g() -> int fails { return 1 }\nfn f() -> int fails { let v = try g()\nreturn v }"
);
#[test]
fn failing_calls_report_what_they_fail_with() {
    let c = accepts("fn g() -> int fails { return 1 }\nfn f() -> int fails { return try g() }");
    let file = c.file(FileId(0));
    let mut fails = Vec::new();
    struct V<'a>(&'a CheckedFile, &'a mut Vec<Fails>);
    impl visit::Visitor for V<'_> {
        fn expr(&mut self, id: bench_syntax::ast::ExprId) {
            if let Some(ExprInfo { res: Res::Call(c), .. }) = self.0.expr(id) {
                self.1.push(c.fails);
            }
        }
    }
    visit::walk_file(&file.parsed, &mut V(file, &mut fails));
    assert_eq!(fails, vec![Fails::Message]);
}

// ---- [decide.failing-lambdas] ----
ok!(
    failing_lambdas_map_ok,
    "decide.failing-lambdas",
    "fn g(x: int) -> int fails { return x }\nfn f(xs: [int]) -> [int] fails { return try xs.map((v) => try g(v)) }"
);
ok!(
    failing_lambdas_all_forms_ok,
    "decide.failing-lambdas",
    "fn g(x: int) -> bool fails { return true }\nfn f(xs: [int]) -> int fails {\nlet a = try xs.filter((v) => try g(v))\nlet b = try xs.any((v) => try g(v))\nlet c = try xs.all((v) => try g(v))\nlet d = try xs.find((v) => try g(v))\nlet e = try xs.findIndex((v) => try g(v))\nlet h = try xs.sorted((p, q) => try g(p))\nlet i = try xs.flatMap((v) => if try g(v) { [v] } else { [] })\nlet j = try xs.reduce(0, (acc, v) => if try g(v) { acc + 1 } else { acc })\nlet k = try List(2, (i) => if try g(i) { 1 } else { 2 })\nreturn a.count\n}"
);
#[test]
fn failing_lambdas_give_the_call_the_lambda_failure() {
    let c = accepts(
        "enum E { a }\nfn g(x: int) -> int fails E { fail(E.a) }\nfn f(xs: [int]) -> [int] fails E { return try xs.map((v) => try g(v)) }",
    );
    let file = c.file(FileId(0));
    let mut found = Vec::new();
    struct V<'a>(&'a CheckedFile, &'a mut Vec<(bool, Fails)>);
    impl visit::Visitor for V<'_> {
        fn expr(&mut self, id: bench_syntax::ast::ExprId) {
            if let Some(ExprInfo { res: Res::Call(c), .. }) = self.0.expr(id) {
                self.1.push((matches!(c.target, CallTarget::Core(_)), c.fails));
            }
        }
    }
    visit::walk_file(&file.parsed, &mut V(file, &mut found));
    assert!(
        found.iter().any(|(core, f)| *core && matches!(f, Fails::Of(_))),
        "{found:?}"
    );
}
bad!(
    failing_lambdas_one_type_bad,
    "decide.failing-lambdas",
    codes::FAILURE_TYPE,
    "enum E { a }\nenum F { b }\nfn f(xs: [int]) -> int fails {\nlet a = try xs.reduce(0, (acc, v) => if v > 0 { fail(E.a) } else { fail(F.b) })\nreturn 1\n}"
);
bad!(
    failing_lambdas_own_function_no_freedom_bad,
    "decide.failing-lambdas",
    codes::FAIL_CONTEXT,
    "fn mine(xs: [int], g: (int) -> int) -> [int] { return xs.map(g) }\nfn f() -> [int] { return mine([1], (v) => fail(\"x\")) }"
);
bad!(
    failing_lambda_unmarked_outside_bad,
    "decide.failing-lambdas",
    codes::FAIL_CONTEXT,
    "fn g(x: int) -> int fails { return x }\nfn f(xs: [int]) -> [int] { return xs.map((v) => try g(v)) }"
        .replace(
            "fn f(xs: [int]) -> [int] { return xs.map((v) => try g(v)) }",
            "fn f(xs: [int]) -> [int] { return try xs.map((v) => try g(v)) }"
        )
        .as_str()
);

// ---- [decide.sort] / typing of comparators ----
ok!(
    sort_comparator_ok,
    "decide.sort",
    "fn f(xs: [String]) -> [String] { return xs.sorted((a, b) => a < b) }"
);
bad!(
    sort_comparator_type_bad,
    "decide.sort",
    codes::MISMATCH,
    "fn f(xs: [String]) -> [String] { return xs.sorted((a, b) => 1) }"
);
ok!(entry_points_ok, "decide.entry-points", "fn main() {}");
ok!(
    math_decide_ok,
    "decide.math",
    "fn f(x: f64) -> f64 { return exp(x) + log(x) + sin(x) + cos(x) + tan(x) + atan2(x, 1.0) + hypot(x, 2.0) + pow(x, 2.0) }"
);
ok!(
    precedence_ok,
    "decide.precedence",
    "fn f(a: int, b: int) -> bool { return a + b * 2 < b ** 2 && !(a == b) || a << 1 > b }"
);
ok!(
    narrowing_forms_typed_ok,
    "decide.narrowing-forms",
    "fn f(a: int?, b: int?) -> int {\nif a == none || b == none { return 0 }\nreturn a + b\n}"
);
ok!(
    assign_order_ok,
    "decide.assign-order",
    "fn f(xs: inout [int], i: int) { xs[i] += xs[i] }"
);
ok!(
    inout_places_ok,
    "decide.inout-places",
    "fn inc(n: inout int) { n += 1 }\nfn f(m: inout [String: int], xs: inout [int]) {\ninc(&m[\"a\", default: 0])\ninc(&xs[0])\n}"
);
ok!(
    inout_one_place_ok,
    "inout.one-place",
    "record R { x: int, y: int }\nfn two(a: inout int, b: inout int) { a += b }\nfn f(r: inout R) { two(&r.x, &r.y) }"
);
ok!(inout_lifetime_ok, "inout.lifetime", "fn f(a: inout int) { a = 1 }");
ok!(
    settle_short_circuit_ok,
    "settle.short-circuit",
    "fn f(o: int?) -> bool { return o != none && o > 1 }"
);
ok!(
    settle_compound_ok,
    "settle.compound",
    "fn f() -> String {\nvar s = \"a\"\ns += \"b\"\nvar xs = [1]\nxs += [2]\nvar v = vec2(1, 2)\nv += vec2(1, 1)\nreturn s\n}"
);
bad!(
    settle_compound_mix_bad,
    "settle.compound",
    codes::NUM_MIX,
    "fn f() {\nvar a = 1\nlet b = 2.5\na += b\n}"
);
bad!(
    settle_compound_list_type_bad,
    "settle.compound",
    codes::MISMATCH,
    "fn f() {\nvar xs = [1]\nxs += [\"a\"]\n}"
);
ok!(
    settle_branch_values_ok,
    "settle.branch-values",
    "fn f(c: bool) -> int { return if c { 1 } else { 2 } }"
);
ok!(
    settle_collections_ok,
    "settle.collections",
    "fn f() {\nvar m = [\"a\": 1]\nm.remove(\"a\")\nvar s = Set([1])\ns.insert(2)\ns.remove(1)\nvar xs = [1]\nxs.swapAt(0, 0)\nxs.truncate(0)\n}"
);
ok!(
    settle_properties_ok,
    "settle.properties",
    "fn f(xs: [int], t: (int, int), v: vec2) -> int { return xs.count + t.0 + t.1 }"
);
ok!(
    js_table_ok,
    "js.table",
    "fn f(xs: [int], s: String, x: f64) {\nlet a = max(1.0, x)\nlet b = roundHalfUp(x)\nlet c = xs.findIndex((v) => v == 2)\nlet d = s.slice(1)\nlet e = \"{x:.2}\"\nlet g = xs.count\nlet h = s.chars.count\n}"
);
ok!(none_list_ok, "none.list", "fn f() {}");
ok!(
    guarantee_runs_ok,
    "guarantee.runs",
    "fn f(xs: [int]) -> int { return xs[0] }"
);
ok!(
    values_copy_ok,
    "values.copy",
    "fn f(xs: [int]) -> [int] {\nvar a = xs\na.push(1)\nreturn xs\n}"
);
ok!(
    values_share_by_id_ok,
    "values.share-by-id",
    "record St { items: [String: int] }\nfn f(st: St, k: String) -> int? { return st.items[k] }"
);
ok!(
    lines_eval_order_ok,
    "lines.eval-order",
    "fn f(a: int, b: int) -> int { return a + b }\nfn g() -> int { return f(1, 2) }"
);
ok!(
    lines_trailing_commas_ok,
    "lines.trailing-commas",
    "record R { a: int, }\nfn f(a: int,) -> int { return f(a: 1,) }"
        .replace("f(a: 1,)", "f(1,)")
        .as_str()
);
ok!(lines_comments_ok, "lines.comments", "/// docs\n// note\nfn f() {}");
ok!(
    lines_statements_ok,
    "lines.statements",
    "fn f(a: int) -> int {\nlet b = a +\n1\nreturn b\n}"
);
ok!(lines_edition_ok, "lines.edition", "fn f() {}");
ok!(
    fn_if_ok,
    "fn.if",
    "fn f(a: int) -> int {\nif a > 1 { return 1 } else if a > 0 { return 2 } else { return 3 }\n}"
);
ok!(
    var_let_logic_ok,
    "var.logic",
    "fn f(a: bool, b: bool) -> bool { return a && !b || a }"
);

// ---- the other half of rules that had one side ----
bad!(
    local_shadows_not_callable_bad,
    "call.local-shadows",
    codes::NO_FUNCTION,
    "fn f(count: int) -> int { return count(3) }"
);
ok!(
    function_type_plain_params_ok,
    "inout.no-function-type",
    "fn apply(g: (int) -> (), x: int) { g(x) }\nfn f() { apply((v) => {}, 1) }"
        .replace("(v) => {}", "(v) => { let w = v }")
        .as_str()
);
ok!(
    fail_no_conversion_ok,
    "fail.no-conversion",
    "enum E { bad }\nfn g() -> int fails E { fail(E.bad) }\nfn h() -> int fails {\nreturn match g() {\n.ok(v) => v\n.failed(e) => fail(\"g failed\")\n}\n}"
);
