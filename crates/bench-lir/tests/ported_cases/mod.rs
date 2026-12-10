#![allow(dead_code)] // each engine's suite takes the lists it runs
//! The programs that hold each ported primitive (the porting list, `crates/bench-lir/README.md`)
//! to bench-eval: `(primitive, source)`, each `main` taking no arguments. `lower_ported.rs` runs
//! them on every engine of bench-lir (and the IR interpreter); `crates/bench-wasmi`'s
//! `ported.rs` runs them compiled. Each is also run with every budget cut one short, so a primitive
//! that charges cells traps where bench-rt's does.

/// The primitives of the porting list, each of which has a case below.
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
    "format",
    "min",
    "max",
    "startsWith",
    "lastIndexOf",
    "charsOf",
    "joinChars",
    "rawBytes",
    "f32FromBits",
    "f64FromBits",
    "f32Bits",
    "f64Half",
    "Bytes.count",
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
    formats(&mut add);
    extremes(&mut add);
    prefixes(&mut add);
    bytes(&mut add);
    v
}

/// `{<x>:<spec>}`: hexadecimal, decimals and commas of every number type.
fn formats(add: &mut impl FnMut(&'static str, String)) {
    for (ty, values) in [
        ("int", ["0", "255", "-1", "-2147483648", "2147483647", "1234567"]),
        ("u8", ["0", "1", "15", "16", "200", "255"]),
        ("u16", ["0", "1", "1000", "4096", "65534", "65535"]),
        ("i16", ["0", "-1", "-32768", "32767", "255", "-255"]),
        ("u32", ["0", "1", "1000000", "2147483648", "4294967295", "3000000000"]),
        (
            "i64",
            [
                "0",
                "-1",
                "-9223372036854775807",
                "9223372036854775807",
                "1000000",
                "-1234567890123",
            ],
        ),
        (
            "u64",
            [
                "0",
                "1",
                "18446744073709551615",
                "9223372036854775808",
                "1000000",
                "999",
            ],
        ),
    ] {
        for x in values {
            add(
                "format",
                format!(
                    "fn main() -> [String] {{ let x: {ty} = {x}\nreturn [\"{{x:x}}\", \"{{x:X}}\", \"{{x:08x}}\", \"{{x:016X}}\", \"{{x:01x}}\", \"{{x:.0}}\", \"{{x:.3}}\", \"{{x:,}}\", \"{{x:,.2}}\", \"v={{x:.100}}\"] }}"
                ),
            );
        }
    }
    for ty in ["f64", "f32"] {
        for x in [
            "0.0",
            "-0.0",
            "1.005",
            "-0.001",
            "2.5",
            "999.9999",
            "-1234567.5",
            "1e21",
            "1e-7",
            "nan",
            "inf",
            "-inf",
        ] {
            // `nan` and `inf` are `f64`s.
            let x = match (ty, x) {
                ("f32", "nan") => "f32(nan)",
                ("f32", "inf") => "f32(inf)",
                ("f32", "-inf") => "-f32(inf)",
                _ => x,
            };
            add(
                "format",
                format!(
                    "fn main() -> [String] {{ let x: {ty} = {x}\nreturn [\"{{x:.0}}\", \"{{x:.2}}\", \"{{x:.20}}\", \"{{x:,}}\", \"{{x:,.1}}\", \"{{x}}\"] }}"
                ),
            );
        }
    }
    add(
        "format",
        "fn main() -> String { var out = \"\"\nfor i in 0 ..< 20 { let x = f64(i) / 8.0\nout += \"{x:.2};{i:03x};{i * 100000:,} \" }\nreturn out }"
            .into(),
    );
}

/// `min` and `max` of lists and `Bytes`: ties, signs, NaN and -0, empty.
fn extremes(add: &mut impl FnMut(&'static str, String)) {
    for (ty, items) in [
        ("int", "3, -2, 7, -2, 7"),
        ("u8", "3, 200, 0, 200"),
        ("u16", "3, 65535, 1"),
        ("i16", "-3, 32767, -32768"),
        ("u32", "4294967295, 0, 2147483648"),
        ("i64", "-9223372036854775807, 5, 9223372036854775807"),
        ("u64", "18446744073709551615, 5, 9223372036854775808"),
        ("f64", "2.5, -0.0, 0.0, -1e300"),
        ("f64", "0.0, -0.0"),
        ("f64", "-0.0, 0.0"),
        ("f64", "1.0, nan, 2.0"),
        ("f32", "2.5, -0.0, 0.0, -3.0e38"),
        ("f32", "f32(nan), 1.0"),
    ] {
        for name in ["min", "max"] {
            add(
                name,
                format!(
                    "fn main() -> [{ty}?] {{ let xs: [{ty}] = [{items}]\nlet e: [{ty}] = []\nreturn [{name}(xs), {name}(e), xs.{name}(), {name}([xs[0]])] }}"
                ),
            );
        }
    }
    for b in ["[]", "[0]", "[7, 3, 255, 3, 0, 9]"] {
        for name in ["min", "max"] {
            add(name, format!("fn main() -> u8? {{ return Bytes({b}).{name}() }}"));
        }
    }
}

/// `startsWith` of lists and `Bytes`, with and without `at`, and the finds of a `Bytes`.
fn prefixes(add: &mut impl FnMut(&'static str, String)) {
    let ats = "xs.startsWith(p), xs.startsWith(p, 1), xs.startsWith(p, -3), xs.startsWith(p, 9), xs.startsWith(p, 2), xs.startsWith(xs), xs.startsWith(e), xs.startsWith(e, 3), xs.startsWith(e, 4)";
    for (ty, items, prefix) in [
        ("int", "1, 2, 3", "2, 3"),
        ("bool", "true, false, true", "false, true"),
        ("f64", "1.0, nan, -0.0", "nan, 0.0"),
        ("f64", "1.0, -0.0, 2.0", "0.0, 2.0"),
        ("String", "\"a\", \"bc\", \"d\"", "\"bc\", \"d\""),
        ("[int]", "[1], [2, 3], []", "[2, 3], []"),
        ("(int, String)", "(1, \"a\"), (2, \"b\"), (3, \"c\")", "(2, \"b\")"),
        ("Char", "'a', 'b', 'c'", "'b'"),
    ] {
        add(
            "startsWith",
            format!(
                "fn main() -> [bool] {{ let xs: [{ty}] = [{items}]\nlet p: [{ty}] = [{prefix}]\nlet e: [{ty}] = []\nreturn [{ats}] }}"
            ),
        );
    }
    add(
        "startsWith",
        "record P { x: int, s: String }\nfn main() -> [bool] { let xs = [P(x: 1, s: \"a\"), P(x: 2, s: \"b\")]\nreturn [xs.startsWith([P(x: 1, s: \"a\")]), xs.startsWith([P(x: 2, s: \"b\")], 1), xs.startsWith([P(x: 2, s: \"c\")], 1)] }".into(),
    );
    add(
        "startsWith",
        "fn main() -> [bool] { let b = Bytes([1, 2, 3, 4])\nlet p = Bytes([2, 3])\nlet l: [u8] = [3, 4]\nreturn [b.startsWith(p), b.startsWith(p, 1), b.startsWith(l, 2), b.startsWith(l, 3), b.startsWith(l, -1), b.startsWith(b), b.startsWith(Bytes(count: 0), 4), b.startsWith(Bytes(count: 0), 5), b.startsWith([1, 2])] }".into(),
    );
    add(
        "contains",
        "fn main() -> [int?] { let b = Bytes([5, 0, 255, 5])\nvar out: [int?] = []\nfor n in [u8(0), u8(5), u8(255), u8(9)] { out.push(b.indexOf(n))\nout.push(b.lastIndexOf(n))\nif b.contains(n) { out.push(1) } }\nreturn out + [Bytes(count: 0).indexOf(0)] }".into(),
    );
    add(
        "lastIndexOf",
        "fn main() -> int? { return Bytes([1, 2, 1]).lastIndexOf(1) }".into(),
    );
}

/// `Bytes(count:)`, the accessors beyond index (the bit casts), `filter` and `sorted` (which pack
/// their list), and `splitBefore` (`charsOf` and `joinChars`).
fn bytes(add: &mut impl FnMut(&'static str, String)) {
    for n in [-5, 0, 1, 15, 16, 17, 100] {
        add(
            "Bytes.count",
            format!(
                "fn main() -> Bytes {{ var b = Bytes(count: {n})\nif b.count > 0 {{ b[b.count - 1] = 9 }}\nreturn b }}"
            ),
        );
    }
    for (primitive, ty, name, set, value) in [
        ("Bytes.count", "u16", "u16le", "setU16le", "513"),
        ("Bytes.count", "u16", "u16be", "setU16be", "513"),
        ("Bytes.count", "u32", "u32le", "setU32le", "4000000000"),
        ("Bytes.count", "u32", "u32be", "setU32be", "4000000000"),
        ("Bytes.count", "int", "i32le", "setI32le", "-7"),
        ("Bytes.count", "int", "i32be", "setI32be", "-7"),
        ("f32Bits", "f32", "f32le", "setF32le", "-1.25"),
        ("f32Bits", "f32", "f32be", "setF32be", "1e30"),
        ("f64Half", "f64", "f64le", "setF64le", "-1.25"),
        ("f64Half", "f64", "f64be", "setF64be", "1e300"),
    ] {
        add(
            primitive,
            format!(
                "fn main() -> ({ty}, Bytes) {{ var b = Bytes(count: 12)\nb.{set}(1, {value})\nreturn (b.{name}(1), b) }}"
            ),
        );
    }
    // A signaling NaN's bits read as an `f32` come back quiet, as bench-rt's through an `f64`.
    for bytes in [
        "1, 0, 128, 127",
        "1, 0, 128, 255",
        "0, 0, 192, 127",
        "255, 255, 255, 127",
    ] {
        add(
            "f32FromBits",
            format!(
                "fn main() -> Bytes {{ let a = Bytes([{bytes}])\nvar b = Bytes(count: 4)\nb.setF32le(0, a.f32le(0))\nreturn b }}"
            ),
        );
    }
    add(
        "f64FromBits",
        "fn main() -> Bytes { let a = Bytes([1, 0, 0, 0, 0, 0, 240, 127])\nvar b = Bytes(count: 8)\nb.setF64le(0, a.f64le(0))\nreturn b }".into(),
    );
    add(
        "f32FromBits",
        "fn main() -> f32 { return Bytes([0, 0]).f32le(0) }".into(),
    );
    add(
        "rawBytes",
        "fn main() -> [Bytes] { let b = Bytes([3, 1, 2, 9, 1])\nreturn [b.filter((x) => x > 1), b.sorted((x, y) => x < y), Bytes(count: 0).sorted((x, y) => x < y)] }".into(),
    );
    for t in TEXTS {
        let s = q(t);
        add(
            "charsOf/joinChars",
            format!(
                "fn main() -> [[String]] {{ let s = {s}\nreturn [s.splitBefore((c) => c == ' ' || c == ','), s.splitBefore((c) => true), s.splitBefore((c) => false)] }}"
            ),
        );
    }
}

/// `show` of what the `view` package's generic gestures print: values of every kind of structure.
/// bench-eval keeps such a value as it is and does not print it, so these are held to the IR
/// interpreter (and bench-rt's `show`), not to bench-eval.
pub fn shown_cases() -> Vec<String> {
    let mut v = Vec::new();
    let head = "use view { over, Over }\nenum C { red, green }\nrecord P { x: int, s: String, c: C, f: f32, g: [f64] }\nunion U { a, b(n: int, t: (int, Char)) }\nrecord Tree { kids: [Tree], label: String }\n";
    for (ty, value) in [
        ("int", "-5"),
        ("u32", "4294967295"),
        ("u64", "18446744073709551615"),
        ("i64", "-9223372036854775807"),
        ("f64", "0.1"),
        ("f32", "0.1"),
        ("bool", "true"),
        ("String", "\"a\\\"b\""),
        ("Char", "'q'"),
        ("C", "C.green"),
        ("C?", "C.green"),
        ("int?", "none"),
        ("u64?", "18446744073709551615"),
        ("f32?", "0.1"),
        ("String?", "\"x\""),
        ("Char?", "'x'"),
        ("[int]", "[1, -2, 3]"),
        ("[int]", "[]"),
        ("[u64]", "[18446744073709551615, 1]"),
        ("[f32]", "[0.1, f32(nan), -f32(inf)]"),
        ("[String]", "[\"a\", \"\"]"),
        ("[Char]", "['a']"),
        ("[C?]", "[C.red, none]"),
        ("(int, String, bool)", "(1, \"a\", false)"),
        ("[String: int]", "[\"k\": 1, \"l\": 2]"),
        ("[String: int]", "[]"),
        ("Set<int>", "Set([3, 1, 3])"),
        ("Bytes", "Bytes([0, 255])"),
        ("Bytes", "Bytes(count: 0)"),
        ("vec2", "vec2(1.5, -2)"),
        ("vec3", "vec3(0.1, 2, 3)"),
        ("vec4", "vec4(1, 2, 3, 4)"),
        ("vec2f", "vec2f(0.1, 2)"),
        ("P", "P(x: 1, s: \"h\u{e9}\", c: C.green, f: 0.1, g: [1e21])"),
        ("[P]", "[P(x: 1, s: \"\", c: C.red, f: 2, g: [])]"),
        ("U", "U.a"),
        ("U", "U.b(n: 4, t: (5, 'z'))"),
        ("Tree", "Tree(kids: [Tree(kids: [], label: \"b\")], label: \"a\")"),
        ("[Tree?]", "[none, Tree(kids: [], label: \"c\")]"),
    ] {
        v.push(format!(
            "{head}fn main() -> Over {{ let v: {ty} = {value}\nreturn over(v) }}"
        ));
    }
    v
}

/// The blob reads (`[host.blob-read]`): each program with the hash of the blob it reads, which is
/// put in bench-rt's store first. A window inside, past the end, before the start and empty; text
/// with a byte-order mark, of one, two and three bytes, and not UTF-8.
pub fn blob_cases() -> Vec<(String, String)> {
    let blobs: [&[u8]; 9] = [
        b"",
        b"a",
        b"hello, world, and thirty-four bytes",
        b"\xEF\xBB\xBFhi",
        b"\xEF\xBB\xBF",
        b"\xEF\xBB",
        b"\xFF\xFEA",
        b"\xC3\xA9 caf\xC3\xA9",
        b"\xEF\xBBAbc",
    ];
    let mut v = Vec::new();
    for raw in blobs {
        let (hash, _) = bench_rt::blob::put(raw.to_vec());
        let windows: [(i64, i64); 9] = [
            (0, 100),
            (0, 0),
            (2, 3),
            (-1, 3),
            (-9_223_372_036_854_775_807, 5),
            (4, -2),
            (100, 1),
            (9_223_372_036_854_775_807, 9_223_372_036_854_775_807),
            (1, 9_223_372_036_854_775_807),
        ];
        for (from, count) in windows {
            v.push((
                format!("fn main() -> Bytes {{ return hostBlobRead(\"{hash}\", {from}, {count}) }}"),
                hash.clone(),
            ));
        }
        v.push((
            format!("fn main() -> String? {{ return hostBlobText(\"{hash}\") }}"),
            hash.clone(),
        ));
        v.push((
            format!("fn main() -> int {{ var n = 0\nfor i in 0 ..< 3 {{ n += (hostBlobText(\"{hash}\") ?? \"none\").chars.count + hostBlobRead(\"{hash}\", i64(i), 20).count }}\nreturn n }}"),
            hash.clone(),
        ));
    }
    v
}
