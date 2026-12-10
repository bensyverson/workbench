//! The programs that hold each ported primitive (the porting list, `crates/bench-lir/README.md`)
//! to bench-eval: `(primitive, source)`, each `main` taking no arguments. `lower_ported.rs` runs
//! them on every engine of bench-lir (and the IR interpreter); `crates/bench-wasmi`'s
//! `ported.rs` runs them compiled. Each is also run with every budget cut one short, so a primitive
//! that charges cells traps where bench-rt's does.

/// The primitives of the porting list that have a native lowering, by the name the LIR's
/// primitive table gives them (a program that still bridges one of them is a failure).
pub const PORTED: &[&str] = &[
    "get",
    "first",
    "last",
    "reversed",
    "indexed",
    "join",
    "chars",
    "String.chars",
    "String.units",
    "contains",
    "endsWith",
    "indexOf",
    "trim",
    "trimStart",
    "trimEnd",
    "slice",
    "split",
    "words",
    "repeat",
    "toInt",
    "toF64",
    "utf8",
    "String.utf8",
    "show",
];

/// A Bench string literal of `s`.
fn q(s: &str) -> String {
    let mut out = String::from("\"");
    for ch in s.chars() {
        match ch {
            '\\' | '"' | '{' | '}' => {
                out.push('\\');
                out.push(ch);
            }
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

/// Strings with edges: empty, ASCII, multi-byte, four-byte, blanks of every kind `trim` knows.
pub const TEXTS: [&str; 14] = [
    "",
    "a",
    "hello world",
    "  hi  ",
    "\t\n x \r\n",
    "héllo wörld",
    "日本語日本",
    "a😀b😀",
    "\u{a0}\u{3000} pad \u{feff}",
    "a,b,,c,",
    ",",
    "x--y--z",
    "   ",
    "12 34  5",
];

pub fn cases() -> Vec<(&'static str, String)> {
    let mut v: Vec<(&'static str, String)> = Vec::new();
    let mut add = |name: &'static str, src: String| v.push((name, src));
    // ---- lists ----
    add(
        "get",
        "fn main() -> [int?] { let xs = [10, 20, 30]\nreturn [xs.get(0), xs.get(2), xs.get(3), xs.get(-1), [7].get(0)] }".into(),
    );
    add(
        "get",
        "fn main() -> [String?] { let xs = [\"a\", \"bc\", \"\"]\nvar out: [String?] = []\nfor i in 0 ..< 5 { out.push(xs.get(i - 1)) }\nreturn out }".into(),
    );
    add(
        "get",
        "record P { x: int, s: String }\nfn main() -> [P?] { let xs = [P(x: 1, s: \"a\"), P(x: 2, s: \"b\")]\nreturn [xs.get(1), xs.get(2), [P(x: 3, s: \"c\")].get(0)] }".into(),
    );
    add(
        "get",
        "fn main() -> [u8?] { let b = Bytes([1, 2, 255])\nreturn [b.get(0), b.get(2), b.get(3)] }".into(),
    );
    add(
        "first",
        "fn main() -> [int?] { let e: [int] = []\nreturn [[1, 2].first, e.first, [9].first] }".into(),
    );
    add(
        "last",
        "fn main() -> [String?] { let e: [String] = []\nreturn [[\"a\", \"b\"].last, e.last, [\"z\"].last] }".into(),
    );
    add(
        "first",
        "fn main() -> [[int]?] { let e: [[int]] = []\nreturn [[[1], [2, 3]].first, e.first] }".into(),
    );
    add(
        "reversed",
        "fn main() -> [[int]] { let e: [int] = []\nreturn [[1, 2, 3].reversed(), e.reversed(), [5].reversed()] }"
            .into(),
    );
    add(
        "reversed",
        "fn main() -> [String] { return [\"a\", \"bc\", \"日本\"].reversed() }".into(),
    );
    add(
        "reversed",
        "fn main() -> [[String]] { let xs = [[\"a\"], [\"b\", \"c\"]]\nlet r = xs.reversed()\nreturn r + xs }".into(),
    );
    add(
        "reversed",
        "fn main() -> int { let b = Bytes([1, 2, 3, 4])\nlet r = b.reversed()\nreturn int(r[0]) * 10 + int(r[3]) }"
            .into(),
    );
    add(
        "indexed",
        "fn main() -> [(int, String)] { return [\"a\", \"b\", \"c\"].indexed() }".into(),
    );
    add(
        "indexed",
        "fn main() -> int { var n = 0\nfor (i, x) in [10, 20, 30].indexed() { n += i * x }\nreturn n }".into(),
    );
    add(
        "indexed",
        "fn main() -> [(int, [int])] { let e: [[int]] = []\nreturn [[1], [2, 3]].indexed() + e.indexed() }".into(),
    );
    for sep in ["", ",", ", ", "日本"] {
        add(
            "join",
            format!(
                "fn main() -> String {{ let e: [String] = []\nreturn [\"a\", \"\", \"héllo\", \"😀\"].join({s}) + e.join({s}) + [\"x\"].join({s}) }}",
                s = q(sep)
            ),
        );
    }
    add(
        "show",
        "enum Color { red, green, blue }\nfn main() -> [String] { let c = Color.green\nreturn [\"{c}\", \"{true}\", \"{1 > 2}\", \"{Color.blue}\", \"{Color.red}\"] }".into(),
    );
    // ---- strings ----
    for t in TEXTS {
        let s = q(t);
        add("chars", format!("fn main() -> [Char] {{ return {s}.chars }}"));
        add("units", format!("fn main() -> [u16] {{ return {s}.units }}"));
        add("trim", format!("fn main() -> String {{ return {s}.trim() }}"));
        add("trimStart", format!("fn main() -> String {{ return {s}.trimStart() }}"));
        add("trimEnd", format!("fn main() -> String {{ return {s}.trimEnd() }}"));
        add(
            "slice",
            format!(
                "fn main() -> [String] {{ let s = {s}\nreturn [s.slice(0), s.slice(1), s.slice(1, 3), s.slice(-2, 2), s.slice(2, 1), s.slice(0, 99), s.slice(99)] }}"
            ),
        );
        add(
            "split",
            format!(
                "fn main() -> [[String]] {{ let s = {s}\nreturn [s.split(\",\"), s.split(\"\"), s.split(\"--\"), s.split(s)] }}"
            ),
        );
        add("words", format!("fn main() -> [String] {{ return {s}.words() }}"));
        add(
            "repeat",
            format!(
                "fn main() -> [String] {{ let s = {s}\nreturn [s.repeat(0), s.repeat(1), s.repeat(3), s.repeat(-1)] }}"
            ),
        );
        add("utf8", format!("fn main() -> int {{ return {s}.utf8.count }}"));
        add(
            "String.chars",
            format!("fn main() -> String {{ return String({s}.chars) }}"),
        );
        add(
            "String.units",
            format!("fn main() -> String? {{ return String(units: {s}.units) }}"),
        );
        add(
            "String.utf8",
            format!("fn main() -> String? {{ return String(utf8: {s}.utf8) }}"),
        );
        for p in ["", "a", "o", "o w", "x", ",", "--", "日", "😀", " ", "hello world", "é"] {
            let p = q(p);
            add(
                "contains/endsWith",
                format!(
                    "fn main() -> [bool] {{ let s = {s}\nreturn [s.contains({p}), s.endsWith({p}), s.startsWith({p})] }}"
                ),
            );
            add("indexOf", format!("fn main() -> int? {{ return {s}.indexOf({p}) }}"));
        }
        add("toInt", format!("fn main() -> int? {{ return {s}.toInt() }}"));
        add("toF64", format!("fn main() -> f64? {{ return {s}.toF64() }}"));
    }
    for bytes in [
        "[]",
        "[97, 98]",
        "[226, 130, 172]",
        "[240, 159, 152, 128]",
        "[192, 128]",
        "[193, 191]",
        "[237, 160, 128]",
        "[237, 159, 191]",
        "[244, 143, 191, 191]",
        "[244, 144, 128, 128]",
        "[224, 159, 128]",
        "[224, 160, 128]",
        "[240, 143, 191, 191]",
        "[128]",
        "[226, 130]",
        "[97, 255]",
        "[247, 128, 128, 128]",
    ] {
        add(
            "String.utf8",
            format!("fn main() -> String? {{ return String(utf8: Bytes({bytes})) }}"),
        );
    }
    for n in [
        "0",
        "-0",
        "1",
        "-12",
        "2147483647",
        "2147483648",
        "-2147483648",
        "-2147483649",
        "00012",
        "+5",
        "1.5",
        "1e3",
        "abc",
        "-",
        "",
        " 1",
        "9999999999999999999",
    ] {
        add("toInt", format!("fn main() -> int? {{ return {}.toInt() }}", q(n)));
    }
    for n in [
        "0",
        "-0",
        "1",
        "1.5",
        ".5",
        "1.",
        "-.5",
        "1.e3",
        ".e5",
        ".",
        "1e3",
        "1E-3",
        "1e+3",
        "+2.5",
        "inf",
        "-inf",
        "nan",
        "+nan",
        "Infinity",
        "1e400",
        "-1e400",
        "1e-400",
        "123456789012345678901234567890",
        "0.1",
        "0.30000000000000004",
        "4.9e-324",
        "2.2250738585072014e-308",
        "2.2250738585072011e-308",
        "1.7976931348623157e308",
        "1.7976931348623159e308",
        "9007199254740993",
        "9007199254740992.5",
        "0.000001",
        "1_0",
        "0x10",
        "1 ",
        "",
        "e5",
        "5e",
        "1e-",
        "8.41e21",
        "1e23",
        "5e-324",
        "2e-324",
    ] {
        add("toF64", format!("fn main() -> f64? {{ return {}.toF64() }}", q(n)));
    }
    v
}
