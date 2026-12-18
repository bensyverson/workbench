//! Numbers and text: LANGUAGE.md "Numbers", "Strings", `[decide.conversions]`,
//! `[decide.interpolation-types]`, `[settle.lex-numbers]`, `[settle.compare-example]`.

use crate::common;

use bench_check::*;
use common::*;

fn f(body: &str) -> String {
    format!("fn f(i: int, b: u8, w: u16, s: i16, u: u32, x: f64, y: f32, t: String, c: Char, ok: bool) {{\n{body}\n}}")
}

// ---- [num.literal-place] ----
ok!(
    literal_place_let_ok,
    "num.literal-place",
    &f("let a: f64 = 2\nlet d: u8 = 255\nlet e: f32 = 3")
);
ok!(
    literal_place_operand_ok,
    "num.literal-place",
    &f("let a = x * 2\nlet d = 2 * x\nlet e = (x + 1) * 2")
);
ok!(
    literal_place_call_ok,
    "num.literal-place",
    &f("let a = max(1, x)\nlet d = min(x, 1)")
);
ok!(
    literal_place_list_ok,
    "num.literal-place",
    &f("let a: [f64] = [1, 2]\nlet d: [u8] = [1, 255]")
);
ok!(
    literal_place_return_arg_field_ok,
    "num.literal-place",
    "record P { v: f64 }\nfn g(a: f64) -> f64 { return 1 }\nfn h() -> P { return P(v: g(2)) }"
);
ok!(
    literal_place_arms_ok,
    "num.literal-place",
    &f("let a: f64 = if ok { 0 } else { 1 }\nlet d: f64 = match i {\n0 => 1\n_ => 2\n}")
);
ok!(
    literal_place_optional_ok,
    "num.literal-place",
    &f("let a: f64? = 2\nlet d: u8? = 3")
);
bad!(
    literal_place_range_u8_bad,
    "num.literal-place",
    codes::LITERAL_RANGE,
    &f("let a: u8 = 256")
);
bad!(
    literal_place_negative_unsigned_bad,
    "num.literal-place",
    codes::LITERAL_RANGE,
    &f("let a: u32 = -1")
);
bad!(
    literal_place_float_in_int_bad,
    "num.literal-place",
    codes::LITERAL_RANGE,
    &f("let a: int = 2.5")
);
bad!(
    literal_place_float_operand_in_int_bad,
    "num.literal-place",
    codes::LITERAL_RANGE,
    &f("let a = i + 2.5")
);
bad!(
    literal_place_i16_bad,
    "num.literal-place",
    codes::LITERAL_RANGE,
    &f("let a: i16 = 32768")
);
#[test]
fn literal_place_records_the_place_type() {
    let c = accepts("fn f(x: f64) -> f64 {\nlet a: f64 = 2\nreturn x * 2 + a\n}");
    let file = c.file(FileId(0));
    let mut floats = 0;
    struct V<'a>(&'a CheckedFile, &'a mut usize);
    impl bench_check::visit::Visitor for V<'_> {
        fn expr(&mut self, id: bench_syntax::ast::ExprId) {
            if matches!(self.0.parsed.ast[id].kind, bench_syntax::ast::ExprKind::Int { .. }) {
                assert_eq!(self.0.ty(id), Some(ty::F64));
                *self.1 += 1;
            }
        }
    }
    bench_check::visit::walk_file(&file.parsed, &mut V(file, &mut floats));
    assert_eq!(floats, 2);
}

// ---- [num.literal-default], [num.literal-syntax], [settle.lex-numbers] ----
ok!(
    literal_default_ok,
    "num.literal-default",
    &f("let a = 3\nlet d = 3.0\nlet e: int = a\nlet g: f64 = d\nlet h = 1e-6\nlet k: f64 = h")
);
ok!(
    literal_hex_ok,
    "num.literal-syntax",
    &f("let a = 0xff\nlet d: u16 = 0xd800\nlet e: u32 = 0xffffffff")
);
bad!(
    literal_hex_range_bad,
    "num.literal-syntax",
    codes::LITERAL_RANGE,
    &f("let a = 0xffffffff")
);
bad!(
    literal_int_min_edge_bad,
    "settle.lex-numbers",
    codes::LITERAL_RANGE,
    &f("let a = 2147483648")
);
ok!(
    literal_int_min_ok,
    "settle.lex-numbers",
    &f("let a = -2147483648\nlet d: i16 = -32768")
);
bad!(
    literal_exact_f32_bad,
    "decide.conversions",
    codes::LITERAL_RANGE,
    &f("let a: f32 = 16777217")
);
ok!(
    literal_exact_f32_ok,
    "decide.conversions",
    &f("let a: f32 = 16777216\nlet d: f32 = 0.1")
);

// ---- [num.no-mix] ----
bad!(no_mix_int_f64_bad, "num.no-mix", codes::NUM_MIX, &f("let a = i + x"));
bad!(no_mix_u8_int_bad, "num.no-mix", codes::NUM_MIX, &f("let a = b + i"));
bad!(no_mix_f32_f64_bad, "num.no-mix", codes::NUM_MIX, &f("let a = y * x"));
ok!(
    no_mix_same_type_ok,
    "num.no-mix",
    &f("let a = i + i\nlet d = b * b\nlet e = x - x\nlet g = y / y\nlet h = u % u")
);
bad!(no_mix_assign_bad, "num.no-mix", codes::MISMATCH, &f("let a: f64 = i"));
bad!(
    no_mix_compound_bad,
    "num.no-mix",
    codes::NUM_MIX,
    "fn f(x: f64) -> f64 {\nvar a = 1.0\nlet n = 2\na += n\nreturn a\n}"
);

// ---- [num.convert], [decide.conversions] ----
ok!(
    convert_ok,
    "num.convert",
    &f(
        "let a: f64 = f64(i)\nlet d: int = int(w)\nlet e: u32 = u32(b)\nlet g: int = int(x)\nlet h: u8 = u8(i)\nlet k: f32 = f32(x)\nlet m: f32 = f32(i)\nlet n: f64 = f64(y)"
    )
);
bad!(
    convert_string_bad,
    "num.convert",
    codes::MISMATCH,
    &f("let a = int(t)"),
    "toInt"
);
bad!(convert_bool_bad, "num.convert", codes::MISMATCH, &f("let a = f64(ok)"));
bad!(convert_arity_bad, "num.convert", codes::ARITY, &f("let a = int(i, i)"));
ok!(
    convert_char_ok,
    "decide.conversions",
    &f("let a: Char? = Char(i)\nlet d: int = c.code")
);
bad!(
    convert_char_not_plain_bad,
    "decide.conversions",
    codes::MISMATCH,
    &f("let a: Char = Char(i)")
);
bad!(
    convert_char_arg_bad,
    "decide.conversions",
    codes::MISMATCH,
    &f("let a = Char(t)")
);
ok!(
    parse_ok,
    "num.parse",
    &f("let a: f64? = t.toF64()\nlet d: int? = t.toInt()\nlet e: f64? = t.trim().toF64()")
);
bad!(
    parse_not_plain_bad,
    "num.parse",
    codes::MISMATCH,
    &f("let a: f64 = t.toF64()")
);
bad!(
    parse_on_int_bad,
    "num.parse",
    codes::NO_FUNCTION,
    &f("let a = i.toInt()")
);

// ---- [num.compare-types], [settle.compare-example] ----
// Ben's ruling (2026-12-05): no comparison across types without an explicit conversion. These
// held the old rule (any two numbers compared) as `ok!`; each pair is now refused.
bad!(
    compare_int_u8_bad,
    "num.compare-types",
    codes::NUM_MIX,
    &f("let a = i < b")
);
bad!(
    compare_u32_int_bad,
    "num.compare-types",
    codes::NUM_MIX,
    &f("let a = u == i")
);
bad!(
    compare_f64_f32_bad,
    "num.compare-types",
    codes::NUM_MIX,
    &f("let a = x >= y")
);
bad!(
    compare_u16_i16_bad,
    "num.compare-types",
    codes::NUM_MIX,
    &f("let a = w != s")
);
bad!(
    compare_int_f64_bad,
    "num.compare-types",
    codes::NUM_MIX,
    &f("let a = i > x")
);
bad!(
    compare_optional_across_types_bad,
    "num.compare-types",
    codes::NUM_MIX,
    "fn f(a: int?, x: f64) -> bool { return a == x }"
);
bad!(
    compare_example_negative_unsigned_bad,
    "settle.compare-example",
    codes::NUM_MIX,
    &f("let a = -1 < u")
);
bad!(
    compare_example_floats_bad,
    "settle.compare-example",
    codes::NUM_MIX,
    &f("let a = x == y")
);
ok!(
    compare_same_type_and_literals_ok,
    "num.compare-types",
    &f(
        "let a = i < i\nlet d = u == u\nlet e = x >= x\nlet g = y != y\nlet h = b <= b\nlet k = x == 1\nlet m = 2 < y\nlet n = 0 < u\nlet o = f64(i) < x\nlet p = i < int(b)"
    )
);
ok!(
    compare_example_converted_ok,
    "settle.compare-example",
    &f("let a = -1 < int(u)\nlet d = x == f64(y)\nlet e = u16(b) <= w")
);
bad!(
    compare_number_string_bad,
    "num.compare-types",
    codes::MISMATCH,
    &f("let a = i == t")
);
bad!(
    compare_order_string_number_bad,
    "num.compare-types",
    codes::BAD_OPERAND,
    &f("let a = t < i")
);
bad!(
    compare_bool_order_bad,
    "num.compare-types",
    codes::BAD_OPERAND,
    &f("let a = ok < ok")
);

// ---- [num.operators], [num.div-rem-pow], [decide.neg-exponent] ----
ok!(
    operators_ok,
    "num.operators",
    &f("var a = i\na += 1\na -= 2\na *= 3\na /= 4\na %= 5\nlet d = -a\nlet e = -x\nlet g = x % 2.0\nlet h = i % 3")
);
ok!(
    pow_ok,
    "num.div-rem-pow",
    &f("let a = 2 ** 10\nlet d = x ** 2\nlet e = 2.0 ** -1\nlet g: u8 = b ** 2\nlet h = i ** i")
);
bad!(
    pow_negative_literal_bad,
    "decide.neg-exponent",
    codes::NEG_EXPONENT,
    &f("let a = 2 ** -1")
);
bad!(
    pow_negative_variable_int_exponent_ok_not_here,
    "num.div-rem-pow",
    codes::NUM_MIX,
    &f("let a = i ** x")
);
bad!(
    operators_string_neg_bad,
    "num.operators",
    codes::BAD_OPERAND,
    &f("let a = -t")
);
bad!(
    operators_bool_add_bad,
    "num.operators",
    codes::BAD_OPERAND,
    &f("let a = ok + ok")
);
bad!(
    operators_compound_string_bad,
    "num.operators",
    codes::BAD_OPERAND,
    "fn f() {\nvar a = \"x\"\na -= \"y\"\n}"
);

// ---- [num.wrap-sat-bits], [decide.shift] ----
ok!(
    wrap_sat_bits_ok,
    "num.wrap-sat-bits",
    &f(
        "let a = b +% b\nlet d = i -% i\nlet e = u *% u\nlet g = w +| w\nlet h = s -| s\nlet k = i & i | i ^ i\nlet m = ~u\nlet n = i << 2\nlet p = u >> i"
    )
);
bad!(
    wrap_float_bad,
    "num.wrap-sat-bits",
    codes::BAD_OPERAND,
    &f("let a = x +% x")
);
bad!(
    bits_float_bad,
    "num.wrap-sat-bits",
    codes::BAD_OPERAND,
    &f("let a = x & x")
);
bad!(
    bitnot_float_bad,
    "num.wrap-sat-bits",
    codes::BAD_OPERAND,
    &f("let a = ~x")
);
bad!(wrap_mix_bad, "num.wrap-sat-bits", codes::NUM_MIX, &f("let a = b +% i"));
ok!(
    shift_count_int_ok,
    "decide.shift",
    &f("let a = b << i\nlet d = u >> 33\nlet e = i << -1")
);
bad!(
    shift_count_not_int_bad,
    "decide.shift",
    codes::BAD_OPERAND,
    &f("let a = i << b")
);
bad!(
    shift_float_bad,
    "decide.shift",
    codes::BAD_OPERAND,
    &f("let a = x << 1")
);

// ---- [num.ieee], [num.math-fns], [num.abs-min-max-int], [num.minmax], [num.round] ----
ok!(
    ieee_ok,
    "num.ieee",
    &f("let a: f64 = inf\nlet d: f64 = nan\nlet e: bool = x.isNan\nlet g: bool = y.isFinite\nlet h = -0.0 == 0.0")
);
bad!(
    ieee_isnan_on_int_bad,
    "num.ieee",
    codes::NO_MEMBER,
    &f("let a = i.isNan")
);
bad!(
    ieee_isnan_called_bad,
    "settle.properties",
    codes::PROPERTY_CALLED,
    &f("let a = x.isNan()")
);
ok!(
    math_fns_ok,
    "num.math-fns",
    &f(
        "let a: f64 = floor(x) + ceil(x) + trunc(x) + sqrt(x) + exp(x) + log(x) + sin(x) + cos(x) + tan(x) + atan2(x, x) + asin(x) + acos(x) + cbrt(x) + hypot(x, x) + hypot(x, x, x) + sign(x) + pow(x, 2) + pi\nlet d: f32 = sqrt(y) + hypot(y, y, y) + asin(y) + acos(y) + cbrt(y)\nlet e = x.sqrt().floor()"
    )
);
bad!(
    math_fns_int_bad,
    "num.math-fns",
    codes::NO_FUNCTION,
    &f("let a = sqrt(i)")
);
bad!(
    math_fns_mix_bad,
    "num.math-fns",
    codes::MISMATCH,
    &f("let a = atan2(x, y)")
);
bad!(math_fns_arity_bad, "num.math-fns", codes::ARITY, &f("let a = hypot(x)"));
ok!(
    abs_min_max_int_ok,
    "num.abs-min-max-int",
    &f(
        "let a: int = abs(i) + min(i, 3) + max(2, i)\nlet d: u8 = max(b, 1)\nlet e = i.abs()\nlet g: int? = [1, 2].min()"
    )
);
ok!(
    minmax_floats_ok,
    "num.minmax",
    &f("let a: f64 = min(x, 1.5)\nlet d: f64 = max(0, x)\nlet e: f64? = [x, x].max()")
);
bad!(minmax_mix_bad, "num.minmax", codes::MISMATCH, &f("let a = min(i, x)"));
ok!(
    round_ok,
    "num.round",
    &f("let a: f64 = roundHalfUp(x) + roundHalfAway(x) + roundHalfEven(x)\nlet d: f32 = roundHalfEven(y)")
);
bad!(round_bare_bad, "num.round", codes::UNKNOWN_NAME, &f("let a = round(x)"));
ok!(pi_const_ok, "num.math-bits", &f("let a: f64 = pi * 2"));
ok!(
    math_pow_matches_ok,
    "num.pow",
    &f("let a = pow(2.0, 0.5)\nlet d = pow(x, 2.0)")
);
bad!(
    math_bits_bad_name,
    "num.math-bits",
    codes::UNKNOWN_NAME,
    &f("let a = sinh(x)")
);

// ---- [guarantee.placeholders] and the int edges are run-time; the typing side of [settle.int-edges] ----
ok!(
    int_edges_unary_unsigned_ok,
    "settle.int-edges",
    &f("let a = -b\nlet d = ~b\nlet e = abs(s)")
);
bad!(
    int_edges_modulo_float_to_int_bad,
    "settle.int-edges",
    codes::MISMATCH,
    &f("let a: int = x % 2.0")
);
ok!(
    float_edges_ok,
    "settle.float-edges",
    &f("let a: f32 = y / 0\nlet d: f64 = x % 0.0\nlet e: f32 = floor(y)")
);

// ---- strings ----
ok!(
    str_interpolation_ok,
    "str.interpolation",
    &f("let a = \"{i} {x} {b} {t} {c} {ok}\"\nlet d = \"{i + 1} and {t + \"!\"}\"")
);
bad!(
    str_interpolation_list_bad,
    "decide.interpolation-types",
    codes::INTERP_TYPE,
    &f("let xs = [1]\nlet a = \"{xs}\""),
    "join"
);
bad!(
    str_interpolation_optional_bad,
    "decide.interpolation-types",
    codes::INTERP_TYPE,
    &f("let a = \"{[1].first}\"")
);
bad!(
    str_interpolation_record_bad,
    "decide.interpolation-types",
    codes::INTERP_TYPE,
    "record R { a: int }\nfn f(r: R) -> String { return \"{r}\" }"
);
ok!(
    str_interpolation_enum_ok,
    "decide.interpolation-types",
    "enum E { a }\nfn f(e: E) -> String { return \"{e}\" }"
);
ok!(str_fixed_ok, "str.fixed", &f("let a = \"{x:.2} {y:.0} {i:.1}\""));
bad!(
    str_fixed_string_bad,
    "str.fixed",
    codes::INTERP_TYPE,
    &f("let a = \"{t:.2}\"")
);
// `toFixed` takes 0 to 100 digits; a larger literal is refused with the limit in the message.
ok!(
    str_fixed_limit_ok,
    "str.fixed",
    &f("let a = \"{x:.100} {i:,.100} {x:.0}\"")
);
bad!(
    str_fixed_limit_bad,
    "str.fixed",
    codes::INTERP_TYPE,
    &f("let a = \"{x:.101}\"")
);
bad!(
    str_fixed_limit_commas_bad,
    "str.fixed",
    codes::INTERP_TYPE,
    &f("let a = \"{x:,.99999999999999999999}\"")
);
#[test]
fn str_fixed_limit_message_names_the_limit() {
    let c = check_source(&format!("bench 1\n{}\n", f("let a = \"{x:.101}\"")));
    let d = &c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::INTERP_TYPE)
        .expect("A019")
        .diagnostic;
    assert!(d.message.contains("0 to 100"), "{}", d.message);
}
ok!(str_commas_ok, "str.commas", &f("let a = \"{i:,} {x:,.2}\""));
bad!(
    str_commas_string_bad,
    "str.commas",
    codes::INTERP_TYPE,
    &f("let a = \"{t:,}\"")
);
// [str.hex] `{<n>:x}` / `{<n>:X}` and the zero-padded `{<n>:0<w>x}` of an integer.
ok!(
    str_hex_ok,
    "str.hex",
    &f("let a = \"{i:x} {b:X} {u:x} {s:x} {b:04x} {u:08X}\"")
);
ok!(str_hex_max_width_ok, "str.hex", &f("let a = \"{u:016x}\""));
bad!(
    str_hex_float_bad,
    "str.hex",
    codes::INTERP_TYPE,
    &f("let a = \"{x:x}\""),
    "convert the value"
);
bad!(
    str_hex_width_bad,
    "str.hex",
    codes::INTERP_TYPE,
    &f("let a = \"{i:017x}\""),
    "1 to 16"
);
ok!(str_shortest_ok, "str.shortest", &f("let a = \"{x} {y} {-x}\""));
ok!(
    str_any_expr_ok,
    "str.any-expr",
    &f("let a = \"{[\"a\", \"b\"].join(\", \")}\"")
);
ok!(
    str_escapes_ok,
    "str.escapes",
    &f("let a = \"\\{ \\} \\\" \\\\ \\n \\r \\t\"\nlet d = '\\n'\nlet e = '\\''")
);
ok!(
    str_compare_join_ok,
    "str.compare-join",
    &f("var a = t + \"x\"\na += \"y\"\nlet d = a == t\nlet e = a != \"z\"")
);
bad!(
    str_join_number_bad,
    "str.compare-join",
    codes::BAD_OPERAND,
    &f("let a = t + i")
);
bad!(
    str_join_char_bad,
    "str.compare-join",
    codes::BAD_OPERAND,
    &f("let a = t + c")
);
ok!(
    str_order_ok,
    "str.order",
    &f("let a = t < \"b\"\nlet d = c >= 'a'\nlet e = [\"b\", \"a\"].sorted((p, q) => p < q)")
);
bad!(str_order_mix_bad, "str.order", codes::BAD_OPERAND, &f("let a = t < c"));
ok!(
    str_char_ok,
    "str.char",
    &f("let a: int = c.code\nlet d: bool = c.isSpace && c.isDigit")
);
bad!(
    str_char_isdigit_string_bad,
    "str.char",
    codes::NO_MEMBER,
    &f("let a = t.isDigit")
);
ok!(
    str_views_ok,
    "str.views",
    &f(
        "let a: [Char] = t.chars\nlet d: [u16] = t.units\nlet e: Bytes = t.utf8\nlet g: String? = String(utf8: e)\nlet h: String? = String(units: d)\nlet k: String = String(a)\nlet m = String(units: t.units.slice(1, 2))\nlet n = t.chars.count + t.units.count"
    )
);
bad!(
    str_length_bad,
    "str.views",
    codes::STRING_LENGTH,
    &f("let a = t.length"),
    "chars.count"
);
bad!(
    str_length_called_bad,
    "str.views",
    codes::STRING_LENGTH,
    &f("let a = t.length()")
);
bad!(
    str_from_string_bad,
    "str.views",
    codes::MISMATCH,
    &f("let a = String(t)")
);
bad!(str_count_bad, "str.views", codes::NO_MEMBER, &f("let a = t.count"));
bad!(
    str_index_bad,
    "str.views",
    codes::BAD_OPERAND,
    &f("let a = t[0]"),
    "chars"
);
ok!(str_not_included_ok, "str.not-included", &f("let a = t.contains(\"x\")"));
bad!(
    str_not_included_bad,
    "str.not-included",
    codes::NO_FUNCTION,
    &f("let a = t.uppercased()")
);

// ---- [str.fn.*]: each row of the table ----
ok!(
    str_fn_trim_ok,
    "str.fn.trim",
    &f("let a: String = t.trim() + t.trimStart() + t.trimEnd()")
);
bad!(
    str_fn_trim_bad,
    "str.fn.trim",
    codes::NO_FUNCTION,
    &f("let a = i.trim()")
);
ok!(str_fn_trimstart_ok, "str.fn.trimStart", &f("let a = trimStart(t)"));
bad!(
    str_fn_trimstart_bad,
    "str.fn.trimStart",
    codes::ARITY,
    &f("let a = t.trimStart(1)")
);
ok!(str_fn_trimend_ok, "str.fn.trimEnd", &f("let a = trimEnd(t)"));
bad!(
    str_fn_trimend_bad,
    "str.fn.trimEnd",
    codes::ARITY,
    &f("let a = t.trimEnd(\" \")")
);
ok!(str_fn_split_ok, "str.fn.split", &f("let a: [String] = t.split(\",\")"));
bad!(
    str_fn_split_bad,
    "str.fn.split",
    codes::MISMATCH,
    &f("let a = t.split(1)")
);
ok!(str_fn_words_ok, "str.fn.words", &f("let a: [String] = t.words()"));
bad!(
    str_fn_words_bad,
    "str.fn.words",
    codes::NO_FUNCTION,
    &f("let a = i.words()")
);
ok!(
    str_fn_splitbefore_ok,
    "str.fn.splitBefore",
    &f("let a: [String] = t.splitBefore((ch) => ch.isSpace)")
);
bad!(
    str_fn_splitbefore_bad,
    "str.fn.splitBefore",
    codes::MISMATCH,
    &f("let a = t.splitBefore((ch) => ch.code)")
);
ok!(
    str_fn_startswith_ok,
    "str.fn.startsWith",
    &f("let a: bool = t.startsWith(\"a\") && t.endsWith(\"b\")")
);
bad!(
    str_fn_startswith_bad,
    "str.fn.startsWith",
    codes::MISMATCH,
    &f("let a = t.startsWith(c)")
);
ok!(str_fn_endswith_ok, "str.fn.endsWith", &f("let a = endsWith(t, \"x\")"));
bad!(
    str_fn_endswith_bad,
    "str.fn.endsWith",
    codes::MISMATCH,
    &f("let a = t.endsWith(1)")
);
ok!(
    str_fn_contains_ok,
    "str.fn.contains",
    &f("let a: bool = t.contains(\"x\")")
);
bad!(
    str_fn_contains_bad,
    "str.fn.contains",
    codes::MISMATCH,
    &f("let a = t.contains(1)")
);
ok!(
    str_fn_replace_ok,
    "str.fn.replace",
    &f("let a: String = t.replace(\"a\", \"b\")")
);
bad!(
    str_fn_replace_bad,
    "str.fn.replace",
    codes::ARITY,
    &f("let a = t.replace(\"a\")")
);
ok!(
    str_fn_slice_ok,
    "str.fn.slice",
    &f("let a: String = t.slice(1) + t.slice(1, 2)")
);
bad!(
    str_fn_slice_bad,
    "str.fn.slice",
    codes::MISMATCH,
    &f("let a = t.slice(\"a\")")
);
ok!(
    str_fn_indexof_ok,
    "str.fn.indexOf",
    &f("let a: int? = t.indexOf(\"x\")")
);
bad!(
    str_fn_indexof_bad,
    "str.fn.indexOf",
    codes::MISMATCH,
    &f("let a: int = t.indexOf(\"x\")")
);
ok!(str_fn_repeat_ok, "str.fn.repeat", &f("let a: String = t.repeat(3)"));
bad!(
    str_fn_repeat_bad,
    "str.fn.repeat",
    codes::MISMATCH,
    &f("let a = t.repeat(\"3\")")
);
ok!(
    str_fn_string_chars_ok,
    "str.fn.String",
    &f("let a: String = String(t.chars.reversed())")
);
bad!(
    str_fn_string_chars_bad,
    "str.fn.String",
    codes::MISMATCH,
    &f("let a = String([1, 2])")
);

// ---- [decide.counts], [decide.string-edges], [decide.whitespace] are run-time rules ----
ok!(
    counts_ok,
    "decide.counts",
    &f("let a = t.repeat(-1)\nlet d = [1].slice(-1, -2)")
);
ok!(
    string_edges_ok,
    "decide.string-edges",
    &f("let a = t.split(\"\") + t.splitBefore((ch) => ch.isDigit)")
);
ok!(
    whitespace_ok,
    "decide.whitespace",
    &f("let a = c.isSpace\nlet d = t.trim().words()")
);

// ---- the other half of rules that had one side ----
bad!(
    literal_default_bad,
    "num.literal-default",
    codes::MISMATCH,
    &f("let a = 3.0\nlet d: int = a")
);
bad!(
    abs_min_max_int_bad,
    "num.abs-min-max-int",
    codes::NO_FUNCTION,
    &f("let a = abs(t)")
);
bad!(
    str_interpolation_type_bad,
    "str.interpolation",
    codes::INTERP_TYPE,
    &f("let a = \"{[1]}\"")
);
bad!(
    str_shortest_optional_bad,
    "str.shortest",
    codes::INTERP_TYPE,
    &f("let a = \"{[1.5].first}\"")
);
bad!(
    str_any_expr_inner_bad,
    "str.any-expr",
    codes::MISMATCH,
    &f("let a = \"{[\"a\", 1].count}\"")
);
bad!(
    compare_example_bad,
    "settle.compare-example",
    codes::MISMATCH,
    &f("let a = u == \"a\"")
);

// ---- i64 and u64: [types.table], [num.convert] ----
ok!(
    wide_literals_at_their_limits_ok,
    "num.wide",
    &f(
        "let a: i64 = 9223372036854775807\nlet d: i64 = -9223372036854775808\nlet e: u64 = 18446744073709551615\nlet g: u64 = 0xffffffffffffffff"
    )
);
bad!(
    wide_literal_past_i64_bad,
    "num.wide",
    codes::LITERAL_RANGE,
    &f("let a: i64 = 9223372036854775808")
);
bad!(
    wide_literal_past_u64_bad,
    "types.table",
    codes::LITERAL_RANGE,
    &f("let a: u64 = 18446744073709551616")
);
bad!(
    wide_literal_negative_u64_bad,
    "types.table",
    codes::LITERAL_RANGE,
    &f("let a: u64 = -1")
);
ok!(
    wide_conversions_ok,
    "num.convert",
    "fn f(i: int, u: u32, a: i64, b: u64, x: f64) {\nlet p = i64(i)\nlet q = u64(u)\nlet r = int(a)\nlet s = u64(a)\nlet t = i64(b)\nlet v = f64(a)\nlet w = f64RoundHalfEven(b)\nlet y = i64(x)\nlet z = u64(x)\n}"
);
bad!(
    wide_and_narrow_never_mix_bad,
    "num.no-mix",
    "A008",
    "fn f(i: int, a: i64) {\nlet s = a + i\n}"
);
bad!(
    wide_to_f32_is_not_offered_bad,
    "num.convert",
    codes::MISMATCH,
    "fn f(a: i64) {\nlet s = f32(a)\n}",
    "rounding a 64-bit integer twice"
);
