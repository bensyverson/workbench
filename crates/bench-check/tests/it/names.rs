//! Names, files and declarations: LANGUAGE.md "Lines and files", "Settled at promotion /
//! Names and imports", `[lines.*]`, `[settle.namespace]`, `[settle.aliases]`,
//! `[settle.constant-order]`, `[decide.file-imports]`.

use crate::common;

use bench_check::*;
use common::*;

// ---- [lines.decl-order] declarations in any order, mutual recursion ----
ok!(
    decl_order_ok,
    "lines.decl-order",
    "fn a(n: int) -> int { return b(n) }\nfn b(n: int) -> int { if n <= 0 { return 0 }\nreturn a(n - 1) }\nlet K: int = f(2)\nfn f(x: int) -> int { return x + 1 }"
);
bad!(
    decl_order_bad,
    "lines.decl-order",
    codes::UNKNOWN_NAME,
    "fn a() -> int { return nothing(1) }"
);

// ---- [settle.namespace] one namespace; reserved names ----
bad!(
    namespace_duplicate_bad,
    "settle.namespace",
    codes::DUPLICATE_DECL,
    "record Foo { x: int }\nfn Foo() -> int { return 1 }"
);
ok!(
    namespace_distinct_ok,
    "settle.namespace",
    "record Foo { x: int }\nfn foo() -> int { return 1 }"
);
bad!(
    namespace_builtin_bad,
    "settle.keywords",
    codes::RESERVED_NAME,
    "record Char { x: int }"
);
bad!(
    namespace_core_name_bad,
    "settle.keywords",
    codes::RESERVED_NAME,
    "fn f() {}\nenum vec2 { a }"
);
bad!(
    namespace_dup_member_bad,
    "settle.namespace",
    codes::DUPLICATE_DECL,
    "enum E { a, a }"
);

// ---- [lines.core-prelude] the core is a prelude: own names shadow it; core.<name> reaches it ----
ok!(
    prelude_core_available_ok,
    "lines.core-prelude",
    "fn f(x: f64) -> f64 { return min(x, abs(x)) + sqrt(x) + pi }"
);
ok!(
    prelude_shadow_ok,
    "lines.core-prelude",
    "fn min(a: String, b: String) -> String { return a }\nfn f() -> String { return min(\"a\", \"b\") }"
);
ok!(
    prelude_core_qualified_ok,
    "lines.core-prelude",
    "fn min(a: String, b: String) -> String { return a }\nfn f() -> int { return core.min(1, 2) }"
);
bad!(
    prelude_shadow_all_types_bad,
    "lines.core-prelude",
    codes::NO_FUNCTION,
    "fn min(a: String, b: String) -> String { return a }\nfn f() -> int { return 3.min(2) }"
);
ok!(
    prelude_local_shadow_ok,
    "call.local-shadows",
    "fn f(count: int) -> int { return count + 1 }\nfn g(tan: f64) -> f64 { return tan * 2.0 }"
);
// A mismatch on a name that is a local shadowing a core name says so, and where to reach the core's.
bad!(
    shadow_tip_const_bad,
    "call.local-shadows",
    codes::MISMATCH,
    "fn f(xs: [f64]) -> f64 {\n  let inf = xs\n  return inf\n}",
    "`inf` is a local declared at line 3"
);
bad!(
    shadow_tip_names_core_bad,
    "call.local-shadows",
    codes::MISMATCH,
    "fn f(xs: [f64]) -> f64 {\n  let inf = xs\n  return inf\n}",
    "core.inf"
);
bad!(
    shadow_tip_function_bad,
    "call.local-shadows",
    codes::MISMATCH,
    "fn f(abs: String) -> int {\n  return abs\n}",
    "core.abs"
);
#[test]
fn shadow_tip_absent_for_plain_local() {
    let c = refuses(
        "fn f(xs: [f64]) -> f64 {\n  let ys = xs\n  return ys\n}",
        codes::MISMATCH,
    );
    assert!(!describe(&c).contains("core."), "{}", describe(&c));
}
bad!(
    prelude_core_unknown_bad,
    "lines.core-prelude",
    codes::UNKNOWN_NAME,
    "fn f() -> int { return core.nothing(1) }"
);

// ---- [lines.imports], [settle.namespace] files ----
ok_files!(
    imports_named_ok,
    "lines.imports",
    "use \"lib.bench\" { double }\nfn f() -> int { return double(2) }",
    &[("lib.bench", "pub fn double(x: int) -> int { return x * 2 }")]
);
#[test]
fn imports_load_each_file_once_and_the_core_last() {
    let c = program_accepts(
        "use \"lib.bench\" { double }\nfn f() -> int { return double(2) }",
        &[("lib.bench", "pub fn double(x: int) -> int { return x * 2 }")],
    );
    assert_eq!(c.files.len(), 3, "main, lib and the core");
    assert_eq!(c.files[2].path, CORE_PATH);
}
bad_files!(
    imports_not_in_braces_not_bare_bad,
    "lines.imports",
    codes::UNKNOWN_NAME,
    "use \"lib.bench\" { double }\nfn f() -> int { return triple(2) }",
    &[(
        "lib.bench",
        "pub fn double(x: int) -> int { return x * 2 }\npub fn triple(x: int) -> int { return x * 3 }"
    )]
);
ok_files!(
    imports_qualified_no_braces_ok,
    "lines.imports",
    "use \"lib.bench\"\nfn f() -> int { return lib.double(2) }",
    &[("lib.bench", "pub fn double(x: int) -> int { return x * 2 }")]
);
ok_files!(
    imports_qualified_reaches_braced_name_ok,
    "lines.imports",
    "use \"lib.bench\" { double }\nfn f() -> int { return lib.double(2) + double(1) }",
    &[("lib.bench", "pub fn double(x: int) -> int { return x * 2 }")]
);
ok_files!(
    imports_alias_function_ok,
    "lines.imports",
    "use \"lib.bench\" { double as twice }\nfn f() -> int { return twice(2) }",
    &[("lib.bench", "pub fn double(x: int) -> int { return x * 2 }")]
);
ok_files!(
    imports_alias_type_ok,
    "lines.imports",
    "use \"lib.bench\" { Point as P }\nfn f() -> P { return P(x: 1) }",
    &[("lib.bench", "pub record Point { x: int }")]
);
ok_files!(
    imports_qualified_type_ok,
    "lines.imports",
    "use \"lib.bench\"\nfn f(p: lib.Point) -> int { return p.x }",
    &[("lib.bench", "pub record Point { x: int }")]
);
ok_files!(
    imports_qualified_enum_member_ok,
    "lines.imports",
    "use \"lib.bench\"\nfn f() -> lib.Color { return lib.Color.red }",
    &[("lib.bench", "pub enum Color { red, green }")]
);
ok_files!(
    imports_union_case_ok,
    "lines.imports",
    "use \"lib.bench\" { Shape }\nfn f() -> Shape { return Shape.circle(r: 1.0) }",
    &[("lib.bench", "pub union Shape { circle(r: f64), dot }")]
);
bad_files!(
    imports_missing_file_bad,
    "lines.imports",
    codes::USE_UNRESOLVED,
    "use \"nope.bench\" { x }\nfn f() {}",
    &[]
);
bad_files!(
    imports_missing_name_bad,
    "lines.imports",
    codes::USE_UNRESOLVED,
    "use \"lib.bench\" { nothing }\nfn f() {}",
    &[("lib.bench", "pub fn a() {}")]
);
// [lines.pub] declarations are private unless marked pub
bad_files!(
    pub_private_not_importable_bad,
    "lines.pub",
    codes::USE_UNRESOLVED,
    "use \"lib.bench\" { hidden }\nfn f() {}",
    &[("lib.bench", "fn hidden() {}")]
);
#[test]
fn pub_private_message_says_private() {
    let c = program_refuses(
        "use \"lib.bench\" { hidden }\nfn f() {}",
        &[("lib.bench", "fn hidden() {}")],
        codes::USE_UNRESOLVED,
    );
    assert!(describe(&c).contains("private"));
}
bad_files!(
    pub_private_not_qualified_bad,
    "lines.pub",
    codes::UNKNOWN_NAME,
    "use \"lib.bench\"\nfn f() { lib.hidden() }",
    &[("lib.bench", "fn hidden() {}")]
);
// A package's files share `pub` names through `use` only: the file that imports one name does not get its
// neighbor's (leaf 6pMpyq; the spec said "share" and a reader took it to mean ambient).
bad_files!(
    pub_names_are_shared_only_through_use_bad,
    "lines.pub",
    codes::UNKNOWN_NAME,
    "use \"lib.bench\" { other }\nfn f() { helper() }",
    &[("lib.bench", "pub fn helper() {}\npub fn other() {}")]
);
// [call.ufcs] A method-style call of a name a used package exports but this file did not import:
// the A010 tip names the import; a name no used package exports keeps today's plain tip.
bad_files!(
    ufcs_unimported_tip_names_import_bad,
    "call.ufcs",
    codes::NO_FUNCTION,
    "use \"lib.bench\" { double }\nfn f() -> int { return 3.twice() }",
    &[(
        "lib.bench",
        "pub fn double(x: int) -> int { return x * 2 }\npub fn twice(x: int) -> int { return x * 2 }"
    )]
);
#[test]
fn ufcs_unimported_tip_carries_the_import() {
    let c = program_refuses(
        "use \"lib.bench\" { double }\nfn f() -> int { return 3.twice() }",
        &[(
            "lib.bench",
            "pub fn double(x: int) -> int { return x * 2 }\npub fn twice(x: int) -> int { return x * 2 }",
        )],
        codes::NO_FUNCTION,
    );
    let d = &c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::NO_FUNCTION)
        .expect("A010")
        .diagnostic;
    assert!(d.tip.contains("use lib { twice }"), "{}", d.tip);
}
#[test]
fn ufcs_unknown_name_keeps_plain_tip() {
    let c = refuses("fn f() -> int { return 3.nope() }", codes::NO_FUNCTION);
    let d = &c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::NO_FUNCTION)
        .expect("A010")
        .diagnostic;
    assert!(!d.tip.contains("use "), "{}", d.tip);
}
bad_files!(
    pub_imports_not_reexported_bad,
    "lines.pub",
    codes::USE_UNRESOLVED,
    "use \"b.bench\" { helper }\nfn f() {}",
    &[
        ("b.bench", "use \"c.bench\" { helper }\npub fn other() {}"),
        ("c.bench", "pub fn helper() {}")
    ]
);
// [decide.file-imports] relative to the importing file's folder; cycles refused
ok_files!(
    file_imports_relative_ok,
    "decide.file-imports",
    "use \"sub/a.bench\" { f }\nfn h() -> int { return f() }",
    &[
        ("sub/a.bench", "use \"b.bench\" { g }\npub fn f() -> int { return g() }"),
        ("sub/b.bench", "pub fn g() -> int { return 1 }")
    ]
);
ok_files!(
    file_imports_parent_folder_ok,
    "decide.file-imports",
    "use \"sub/a.bench\" { f }\nfn h() -> int { return f() }",
    &[
        (
            "sub/a.bench",
            "use \"../up.bench\" { g }\npub fn f() -> int { return g() }"
        ),
        ("up.bench", "pub fn g() -> int { return 1 }")
    ]
);
bad_files!(
    file_imports_cycle_bad,
    "decide.file-imports",
    codes::USE_CYCLE,
    "use \"a.bench\" { f }\nfn g() {}",
    &[
        ("a.bench", "use \"b.bench\" { h }\npub fn f() {}"),
        ("b.bench", "use \"a.bench\" { f }\npub fn h() {}")
    ]
);
ok_files!(
    file_imports_diamond_ok,
    "decide.file-imports",
    "use \"a.bench\" { fa }\nuse \"b.bench\" { fb }\nfn g() -> int { return fa() + fb() }",
    &[
        (
            "a.bench",
            "use \"c.bench\" { base }\npub fn fa() -> int { return base() }"
        ),
        (
            "b.bench",
            "use \"c.bench\" { base }\npub fn fb() -> int { return base() }"
        ),
        ("c.bench", "pub fn base() -> int { return 1 }")
    ]
);
#[test]
fn packages_resolve_through_the_provider() {
    let m = MemorySources::new().with_package(
        "geometry",
        "bench 1\nexport record Pt { x: f64, y: f64 }\nexport fn origin() -> Pt { return Pt(x: 0.0, y: 0.0) }\n",
    );
    let c = check(
        "main.bench",
        "bench 1\nuse geometry { Pt, origin }\nfn f() -> Pt { return origin() }\n",
        &m,
    );
    assert!(c.ok(), "{}", describe(&c));
    let c = check(
        "main.bench",
        "bench 1\nuse geometry\nfn f() -> geometry.Pt { return geometry.origin() }\n",
        &m,
    );
    assert!(c.ok(), "{}", describe(&c));
}
#[test]
fn packages_missing_bad() {
    let c = check("main.bench", "bench 1\nuse nothing\nfn f() {}\n", &MemorySources::new());
    assert!(c.codes().contains(&codes::USE_UNRESOLVED));
}

// ---- [lines.clash] a clash between two of your sources is refused when used ----
bad_files!(
    clash_two_imports_bad,
    "lines.clash",
    codes::CLASH,
    "use \"a.bench\" { f }\nuse \"b.bench\" { f }\nfn g() -> int { return f() }",
    &[
        ("a.bench", "pub fn f() -> int { return 1 }"),
        ("b.bench", "pub fn f() -> int { return 2 }")
    ]
);
ok_files!(
    clash_unused_ok,
    "lines.clash",
    "use \"a.bench\" { f }\nuse \"b.bench\" { f }\nfn g() -> int { return 1 }",
    &[
        ("a.bench", "pub fn f() -> int { return 1 }"),
        ("b.bench", "pub fn f() -> int { return 2 }")
    ]
);
ok_files!(
    clash_resolved_by_qualifier_ok,
    "lines.clash",
    "use \"a.bench\"\nuse \"b.bench\"\nfn g() -> int { return a.f() + b.f() }",
    &[
        ("a.bench", "pub fn f() -> int { return 1 }"),
        ("b.bench", "pub fn f() -> int { return 2 }")
    ]
);
ok_files!(
    clash_resolved_by_alias_ok,
    "lines.clash",
    "use \"a.bench\" { f }\nuse \"b.bench\" { f as g }\nfn h() -> int { return f() + g() }",
    &[
        ("a.bench", "pub fn f() -> int { return 1 }"),
        ("b.bench", "pub fn f() -> int { return 2 }")
    ]
);
bad_files!(
    clash_own_and_import_bad,
    "lines.clash",
    codes::CLASH,
    "use \"a.bench\" { f }\nfn f() -> int { return 1 }\nfn g() -> int { return f() }",
    &[("a.bench", "pub fn f() -> int { return 1 }")]
);
bad_files!(
    clash_types_bad,
    "lines.clash",
    codes::CLASH,
    "use \"a.bench\" { T }\nuse \"b.bench\" { T }\nfn g(x: T) {}",
    &[("a.bench", "pub record T { x: int }"), ("b.bench", "pub enum T { a }")]
);
ok_files!(
    clash_import_shadows_core_ok,
    "lines.core-prelude",
    "use \"a.bench\" { min }\nfn g() -> String { return min(\"x\", \"y\") }",
    &[("a.bench", "pub fn min(a: String, b: String) -> String { return a }")]
);
ok_files!(
    clash_local_shadows_qualifier_ok,
    "settle.namespace",
    "use \"a.bench\"\nfn g(a: int) -> int { return a + 1 }",
    &[("a.bench", "pub fn f() {}")]
);
// [settle.namespace] `use "<file>.bench"` with no braces gives the file's name as qualifier
ok_files!(
    clash_qualifier_by_stem_ok,
    "settle.namespace",
    "use \"lib/util.bench\"\nfn g() -> int { return util.f() }",
    &[("lib/util.bench", "pub fn f() -> int { return 1 }")]
);

// ---- [lines.alias], [settle.aliases] ----
ok!(
    alias_same_type_ok,
    "settle.aliases",
    "type Id = int\nfn f(a: Id) -> int { return a + 1 }\nfn g() -> Id { return f(2) }"
);
ok!(
    alias_of_alias_ok,
    "lines.alias",
    "type A = [int]\ntype B = A\nfn f(b: B) -> [int] { return b }"
);
ok!(
    alias_to_record_ok,
    "settle.aliases",
    "record P { x: int }\ntype Q = P\nfn f() -> P { return Q(x: 1) }"
);
bad!(
    alias_cycle_bad,
    "settle.aliases",
    codes::TYPE_CYCLE,
    "type A = B\ntype B = A"
);
bad!(alias_self_bad, "settle.aliases", codes::TYPE_CYCLE, "type A = [A]");
bad!(
    alias_unknown_bad,
    "lines.alias",
    codes::UNKNOWN_TYPE,
    "type A = Nothing"
);

// ---- [values.recursive-types], [settle.aliases] recursion ----
ok!(
    recursive_record_through_list_ok,
    "values.recursive-types",
    "record Node { kids: [Node], parent: Node? }\nfn f(n: Node) -> int { return n.kids.count }"
);
ok!(
    recursive_union_direct_ok,
    "values.recursive-types",
    "union Expr { not(e: Expr), seq(items: [Expr]), lit(v: int) }\nfn f(e: Expr) -> int { return match e {\n.not(e) => f(e)\n.seq(items) => items.count\n.lit(v) => v\n} }"
);
ok!(
    recursive_mutual_ok,
    "values.recursive-types",
    "record A { b: B? }\nrecord B { a: [A] }\nfn f(a: A) -> bool { return a.b == none }"
);
ok!(
    recursive_record_union_ok,
    "values.recursive-types",
    "record R { u: U }\nunion U { leaf, node(r: R) }\nfn f() -> U { return U.leaf }"
);
bad!(
    recursive_record_direct_bad,
    "settle.aliases",
    codes::TYPE_CYCLE,
    "record R { r: R }"
);
bad!(
    recursive_record_mutual_bad,
    "settle.aliases",
    codes::TYPE_CYCLE,
    "record A { b: B }\nrecord B { a: A }"
);
bad!(
    recursive_record_tuple_bad,
    "settle.aliases",
    codes::TYPE_CYCLE,
    "record R { t: (int, R) }"
);

// ---- [lines.constants], [settle.constant-order] ----
ok!(
    constants_values_ok,
    "lines.constants",
    "let K: int = 3\nlet S: Set<int> = Set([1, 2])\nlet D: int = double(K)\nfn double(x: int) -> int { return x * 2 }"
);
bad!(
    constants_type_needed_bad,
    "lines.constants",
    codes::NEEDS_TYPE,
    "let K = 3"
);
bad!(
    constants_mismatch_bad,
    "lines.constants",
    codes::MISMATCH,
    "let K: int = \"a\""
);
bad!(
    constants_failing_call_bad,
    "settle.constant-order",
    codes::CONST_RULE,
    "fn risky() -> int fails { fail(\"x\") }\nlet K: int = match risky() {\n.ok(v) => v\n.failed(e) => 0\n}"
);
bad!(
    constants_cycle_bad,
    "settle.constant-order",
    codes::CONST_RULE,
    "let A: int = B\nlet B: int = A"
);
bad!(
    constants_cycle_through_fn_bad,
    "settle.constant-order",
    codes::CONST_RULE,
    "let A: int = f()\nfn f() -> int { return A }"
);
#[test]
fn constants_order_follows_dependencies() {
    let c = accepts("let A: int = B + 1\nlet B: int = f()\nfn f() -> int { return C }\nlet C: int = 2");
    let names: Vec<&str> = c
        .const_order
        .iter()
        .map(|d| match &c.file(d.file).parsed.file.decls[d.index as usize] {
            bench_syntax::ast::Decl::Const { head, .. } => head.name.as_str(),
            _ => "?",
        })
        .collect();
    assert_eq!(names, ["C", "B", "A"]);
}
#[test]
fn constants_order_empty_on_cycle() {
    let c = run("let A: int = B\nlet B: int = A");
    assert!(c.const_order.is_empty());
}
bad!(
    constants_mutable_global_bad_via_local,
    "lines.constants",
    codes::UNKNOWN_NAME,
    "let K: int = x + 1"
);

// ---- [decide.defaults] defaults follow the constants' rule and name no parameter or field ----
ok!(
    defaults_params_ok,
    "decide.defaults",
    "fn f(a: int, b: int = 2, c: [int] = []) -> int { return a + b }\nfn g() -> int { return f(1) + f(1, 3) }"
);
ok!(
    defaults_fields_ok,
    "decide.defaults",
    "record R { a: int, b: int = 5, c: String = \"x\" }\nfn g() -> R { return R(a: 1) }"
);
bad!(
    defaults_name_param_bad,
    "decide.defaults",
    codes::UNKNOWN_NAME,
    "fn f(a: int, b: int = a) -> int { return b }"
);
bad!(
    defaults_name_field_bad,
    "decide.defaults",
    codes::UNKNOWN_NAME,
    "record R { a: int, b: int = a }"
);
bad!(
    defaults_failing_bad,
    "decide.defaults",
    codes::CONST_RULE,
    "fn risky() -> int fails { fail(\"x\") }\nfn f(a: int = try risky()) -> int { return a }"
);
bad!(
    defaults_type_bad,
    "decide.defaults",
    codes::MISMATCH,
    "fn f(a: int = \"x\") -> int { return a }"
);

// ---- [var.let-var], [decide.shadowing] ----
ok!(
    shadowing_inner_ok,
    "decide.shadowing",
    "fn f(x: int) -> int {\nif x > 0 {\nlet x = 2\nreturn x\n}\nreturn x\n}"
);
bad!(
    shadowing_same_scope_bad,
    "decide.shadowing",
    codes::DUPLICATE_LOCAL,
    "fn f() -> int {\nlet a = 1\nlet a = 2\nreturn a\n}"
);
bad!(
    shadowing_param_bad,
    "decide.shadowing",
    codes::DUPLICATE_LOCAL,
    "fn f(a: int) -> int {\nlet a = 2\nreturn a\n}"
);
ok!(
    let_var_assign_ok,
    "var.let-var",
    "fn f() -> int {\nvar a = 1\na = 2\na += 3\nreturn a\n}"
);
bad!(
    let_assign_bad,
    "var.let-var",
    codes::NOT_ASSIGNABLE,
    "fn f() -> int {\nlet a = 1\na = 2\nreturn a\n}",
    "var"
);
ok!(
    let_late_init_ok,
    "var.let-var",
    "fn f(c: bool) -> int {\nlet a: int\nif c { a = 1 } else { a = 2 }\nreturn a\n}"
);
bad!(
    let_param_assign_bad,
    "fn.declaration",
    codes::NOT_ASSIGNABLE,
    "fn f(a: int) -> int {\na = 2\nreturn a\n}",
    "inout"
);
ok!(let_inout_assign_ok, "inout.syntax", "fn f(a: inout int) {\na = 2\n}");
bad!(
    let_lambda_assign_bad,
    "fn.lambda",
    codes::ASSIGN_CAPTURED,
    "fn f() -> int {\nvar n = 0\nlet g = (x: int) -> int => x\n[1, 2].map((v) => {\nn = v\nreturn v\n})\nreturn n\n}"
);
ok!(
    let_lambda_read_ok,
    "fn.lambda",
    "fn f() -> [int] {\nvar n = 2\nreturn [1, 2].map((v) => v + n)\n}"
);
bad!(
    loop_name_assign_bad,
    "loop.forms",
    codes::NOT_ASSIGNABLE,
    "fn f(xs: [int]) {\nfor v in xs {\nv = 2\n}\n}",
    "let"
);
bad!(
    break_outside_loop_bad,
    "loop.forms",
    codes::LOOP_CONTROL,
    "fn f() {\nbreak\n}"
);
ok!(break_in_loop_ok, "loop.forms", "fn f() {\nwhile true {\nbreak\n}\n}");

// ---- [fn.declaration], [fn.recursion] ----
ok!(
    fn_recursion_ok,
    "fn.recursion",
    "fn fact(n: int) -> int {\nif n <= 1 { return 1 }\nreturn n * fact(n - 1)\n}"
);
bad!(
    fn_return_type_bad,
    "fn.declaration",
    codes::MISMATCH,
    "fn f() -> int {\nreturn \"a\"\n}"
);
bad!(
    fn_return_value_in_unit_bad,
    "fn.declaration",
    codes::MISMATCH,
    "fn f() {\nreturn 1\n}"
);
bad!(
    fn_return_nothing_in_valued_bad,
    "fn.declaration",
    codes::MISMATCH,
    "fn f() -> int {\nreturn\n}"
);
bad!(
    fn_unknown_type_bad,
    "fn.declaration",
    codes::UNKNOWN_TYPE,
    "fn f(a: Nothing) {}"
);
bad!(
    fn_duplicate_param_bad,
    "fn.declaration",
    codes::DUPLICATE_LOCAL,
    "fn f(a: int, a: int) {}"
);
ok!(
    fn_unit_value_discarded_ok,
    "decide.discard",
    "fn g() -> int { return 1 }\nfn f() {\ng()\n}"
);
bad!(
    fn_unit_value_kept_bad,
    "fn.declaration",
    codes::MISMATCH,
    "fn g() {}\nfn f() {\nlet x = g()\n}"
);

// ---- the other half of rules that had one side ----
bad!(
    recursive_types_tuple_bad,
    "values.recursive-types",
    codes::TYPE_CYCLE,
    "record R { t: (int, R) }"
);
ok!(
    fn_declaration_ok,
    "fn.declaration",
    "fn f(a: int, b: int = 1) -> int { return a + b }\nfn g() {}"
);
bad!(
    fn_recursion_arg_bad,
    "fn.recursion",
    codes::MISMATCH,
    "fn f(n: int) -> int { return f(\"x\") }"
);
bad!(
    fn_if_branch_types_bad,
    "fn.if",
    codes::MISMATCH,
    "fn f(n: int) -> int {\nlet x = if n > 0 { 1 } else { \"a\" }\nreturn 1\n}"
);
ok!(
    const_order_ok,
    "settle.constant-order",
    "let A: int = f()\nfn f() -> int { return B }\nlet B: int = 1"
);
ok!(
    neg_exponent_float_ok,
    "decide.neg-exponent",
    "fn f(x: f64, n: int) -> int {\nlet a = x ** -1\nreturn 2 ** n\n}"
);
ok_files!(
    pub_exported_ok,
    "lines.pub",
    "use \"lib.bench\" { shown }\nfn f() -> int { return shown() }",
    &[(
        "lib.bench",
        "pub fn shown() -> int { return hidden() }\nfn hidden() -> int { return 1 }"
    )]
);
