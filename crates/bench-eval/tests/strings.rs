//! Strings, characters and their functions.

#[macro_use]
mod common;

rt!(
    trim_family,
    "str.fn.trim",
    "fn main() -> (String, String, String) { return (\"  a b \".trim(), \"  a b \".trimStart(), \"  a b \".trimEnd()) }",
    "(\"a b\", \"a b \", \"  a b\")"
);
rt!(
    whitespace_set,
    "decide.whitespace",
    "fn main() -> (bool, bool, bool, String) { let a = '\u{a0}'\nlet b = 'x'\nreturn (a.isSpace, b.isSpace, '5'.isDigit, \"\u{feff} z \u{3000}\".trim()) }",
    "(true, false, true, \"z\")"
);
rt!(
    split_keeps_empty_pieces,
    "str.fn.split",
    "fn main() -> ([String], [String]) { return (\"a,,b\".split(\",\"), \"\".split(\",\")) }",
    "([\"a\", \"\", \"b\"], [\"\"])"
);
rt!(
    split_by_empty_gives_code_points,
    "decide.string-edges",
    "fn main() -> ([String], [String]) { return (\"a\u{1f600}b\".split(\"\"), \"\".split(\"\")) }",
    "([\"a\", \"\u{1f600}\", \"b\"], [])"
);
rt!(
    words_split_on_runs,
    "str.fn.words",
    "fn main() -> [String] { return \"  a  b\\tc\\n\".words() }",
    "[\"a\", \"b\", \"c\"]"
);
rt!(
    split_before_never_leading_empty,
    "str.fn.splitBefore",
    "fn main() -> ([String], [String], [String]) { return (\"abAcB\".splitBefore((c) => c.code < 97), \"Ab\".splitBefore((c) => c.code < 97), \"\".splitBefore((c) => true)) }",
    "([\"ab\", \"Ac\", \"B\"], [\"Ab\"], [\"\"])"
);
rt!(
    starts_ends_contains,
    "str.fn.startsWith",
    "fn main() -> (bool, bool, bool, bool) { let s = \"hello\"\nreturn (s.startsWith(\"he\"), s.endsWith(\"lo\"), s.contains(\"ell\"), s.contains(\"z\")) }",
    "(true, true, true, false)"
);
rt!(
    empty_pattern_edges,
    "decide.string-edges",
    "fn main() -> (int?, bool, bool, String) { let s = \"abc\"\nreturn (s.indexOf(\"\"), s.contains(\"\"), s.startsWith(\"\"), s.replace(\"\", \"x\")) }",
    "(0, true, true, \"abc\")"
);
rt!(
    replace_all,
    "str.fn.replace",
    "fn main() -> String { return \"a-b-c\".replace(\"-\", \"+\") }",
    "\"a+b+c\""
);
rt!(
    slice_by_code_points_held_to_bounds,
    "str.fn.slice",
    "fn main() -> (String, String, String, String) { let s = \"a\u{1f600}bc\"\nlet n: int = -3\nreturn (s.slice(1, 3), s.slice(2), s.slice(n, 2), s.slice(3, 1)) }",
    "(\"\u{1f600}b\", \"bc\", \"a\u{1f600}\", \"\")"
);
rt!(
    index_of_in_code_points,
    "str.fn.indexOf",
    "fn main() -> (int?, int?) { let s = \"\u{1f600}ab\"\nreturn (s.indexOf(\"b\"), s.indexOf(\"z\")) }",
    "(2, none)"
);
rt!(
    repeat_and_negative_count,
    "str.fn.repeat",
    "fn main() -> (String, String) { let n: int = -1\nreturn (\"ab\".repeat(2), \"ab\".repeat(n)) }",
    "(\"abab\", \"\")"
);
rt!(
    repeat_is_charged_to_the_cell_budget,
    "guarantee.runs",
    "fn main() -> int { let n: int = 2147483647\nreturn \"ab\".repeat(n).chars.count }",
    "trap:cells"
);
rt!(
    doubling_a_string_hits_the_cell_budget,
    "guarantee.runs",
    "fn main() -> int { var s = \"ab\"\nwhile true { s += s }\nreturn 0 }",
    "trap:cells"
);
rt!(
    doubling_by_concatenation_hits_the_cell_budget,
    "guarantee.runs",
    "fn main() -> int { var s = \"ab\"\nwhile true { s = s + s }\nreturn 0 }",
    "trap:cells"
);
rt!(
    doubling_by_interpolation_hits_the_cell_budget,
    "guarantee.runs",
    "fn main() -> int { var s = \"ab\"\nwhile true { s = \"{s}{s}\" }\nreturn 0 }",
    "trap:cells"
);
rt!(
    doubling_by_join_and_replace_hits_the_cell_budget,
    "guarantee.runs",
    "fn main() -> int { var s = \"ab\"\nwhile true { s = [s, s].join(\"\")\ns = s.replace(\"a\", \"aa\") }\nreturn 0 }",
    "trap:cells"
);
rt!(
    counts_clamp_to_zero,
    "decide.counts",
    "fn main() -> ([int], [int], bool) { let n: int = -2\nvar xs = [1, 2, 3]\nxs.truncate(n)\nreturn (List(n, (i) => i), xs, [1, 2].startsWith([1], n)) }",
    "([], [], true)"
);
rt!(
    string_from_chars,
    "str.fn.String",
    "fn main() -> String { return String(['a', 'b']) }",
    "\"ab\""
);
rt!(
    char_code_and_make,
    "str.char",
    "fn main() -> (int, Char?) { let c = 'A'\nlet n: int = 98\nreturn (c.code, Char(n)) }",
    "(65, 'b')"
);
rt!(
    views_chars_units_utf8,
    "str.views",
    "fn main() -> (int, int, int, [u16]) { let s = \"a\u{1f600}\"\nreturn (s.chars.count, s.units.count, s.utf8.count, s.units.slice(1, 2)) }",
    "(2, 3, 5, [55357])"
);
rt!(
    string_from_utf8_and_units,
    "str.views",
    "fn main() -> (String?, String?, String?, String?) { let s = \"h\u{e9}\"\nlet bad = Bytes([255])\nlet lone: [u16] = [55357]\nreturn (String(utf8: s.utf8), String(utf8: bad), String(units: s.units), String(units: lone)) }",
    "(\"h\u{e9}\", none, \"h\u{e9}\", none)"
);
rt!(
    string_order_is_by_code_point,
    "str.order",
    "fn main() -> (bool, bool, [String]) { let a = \"\u{ffff}\"\nlet b = \"\u{1f600}\"\nreturn (a < b, 'a' < 'b', [\"b\", \"a\", \"c\"].sorted((x, y) => x < y)) }",
    "(true, true, [\"a\", \"b\", \"c\"])"
);
rt!(
    string_compare_and_join,
    "str.compare-join",
    "fn main() -> (bool, String) { var s = \"a\"\ns += \"b\"\nreturn (s == \"ab\", s + \"c\") }",
    "(true, \"abc\")"
);
rt!(
    interpolation_any_expr,
    "str.any-expr",
    "fn main() -> String { let xs = [\"a\", \"b\"]\nreturn \"<{xs.join(\", \")}> {1 + 2}\" }",
    "\"<a, b> 3\""
);
