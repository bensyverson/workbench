//! The core library: a typed table of built-in functions, written as Bench declarations with
//! empty bodies and checked like any file (the last file of a program, named `core`). A name may
//! have several declarations: the core is overloaded by its first argument's type
//! (`[decide.core-builtins]`), which your code may not do.
//!
//! What a signature cannot say lives here as lists of names: which functions take any number of
//! trailing items, and which accept a lambda that fails (`[decide.failing-lambdas]`). Constructors
//! (`Set`, `List`, `Bytes`, `String`, `Char`, `vec2` and `vec2f`, the number conversions), `unwrap` and
//! `with` have typing rules of their own and are handled in `ctor.rs` and `call.rs`.

use crate::checked::DeclRef;
use bench_syntax::ast::Decl;
use wb_base::OrderedMap;

pub(crate) const CORE_PATH: &str = "core";

const NUMBERS: [&str; 9] = ["int", "u8", "u16", "i16", "u32", "i64", "u64", "f64", "f32"];
const FLOATS: [&str; 2] = ["f64", "f32"];

/// Functions that take any number of items after the first argument.
pub(crate) fn is_variadic(name: &str) -> bool {
    name == "push"
}

/// Functions that accept a lambda that fails and then fail with its failure type.
pub(crate) fn is_passthrough(name: &str) -> bool {
    matches!(
        name,
        "map" | "filter" | "flatMap" | "reduce" | "any" | "all" | "find" | "findIndex" | "sorted" | "List" | "unwrap"
    )
}

/// The functions that change their first argument in place on a `var`
/// (`[settle.collections]`).
pub(crate) fn is_changing(name: &str) -> bool {
    matches!(
        name,
        "push" | "swapAt" | "truncate" | "removeFirst" | "removeLast" | "insert" | "remove" | "next" | "fill" | "copy"
    ) || is_bytes_setter(name)
}

/// `setU16le` ... `setF64be`: the `Bytes` setters (`[decide.bytes-accessors]`).
fn is_bytes_setter(name: &str) -> bool {
    name.strip_prefix("set").is_some_and(|r| {
        ["U16", "U32", "I32", "F32", "F64"]
            .iter()
            .any(|t| r.strip_prefix(t).is_some_and(|e| e == "le" || e == "be"))
    })
}

/// The source of the core file.
pub(crate) fn core_source() -> String {
    let mut s = String::from("bench 1\n");
    s.push_str(FIXED);
    for n in NUMBERS {
        s.push_str(&format!(
            "fn abs(x: {n}) -> {n} {{}}\nfn min(a: {n}, b: {n}) -> {n} {{}}\nfn max(a: {n}, b: {n}) -> {n} {{}}\nfn min(xs: [{n}]) -> {n}? {{}}\nfn max(xs: [{n}]) -> {n}? {{}}\n"
        ));
    }
    for f in FLOATS {
        for name in [
            "floor",
            "ceil",
            "trunc",
            "sqrt",
            "exp",
            "log",
            "sin",
            "cos",
            "tan",
            "asin",
            "acos",
            "cbrt",
            "sign",
            "roundHalfUp",
            "roundHalfAway",
            "roundHalfEven",
        ] {
            s.push_str(&format!("fn {name}(x: {f}) -> {f} {{}}\n"));
        }
        for name in ["atan2", "pow", "hypot"] {
            s.push_str(&format!("fn {name}(a: {f}, b: {f}) -> {f} {{}}\n"));
        }
        s.push_str(&format!(
            "fn hypot(a: {f}, b: {f}, c: {f}) -> {f} {{}}\nfn mix(a: {f}, b: {f}, t: {f}) -> {f} {{}}\n"
        ));
    }
    for (name, ty) in [
        ("u16", "u16"),
        ("u32", "u32"),
        ("i32", "int"),
        ("f32", "f32"),
        ("f64", "f64"),
    ] {
        let set = format!("set{}{}", name[..1].to_ascii_uppercase(), &name[1..]);
        for e in ["le", "be"] {
            s.push_str(&format!(
                "fn {name}{e}(b: Bytes, at: int) -> {ty} {{}}\nfn {set}{e}(b: inout Bytes, at: int, value: {ty}) {{}}\n"
            ));
        }
    }
    // The host's blob reads (`[host.blob-read]`): the `host` package's `asBytes`, `window` and `asText` call these two.
    s.push_str("fn hostBlobRead(hash: String, from: i64, count: i64) -> Bytes {}\nfn hostBlobText(hash: String) -> String? {}\n");
    s.push_str("fn f64RoundHalfEven(x: i64) -> f64 {}\nfn f64RoundHalfEven(x: u64) -> f64 {}\n");
    s.push_str("fn cross(a: vec3, b: vec3) -> vec3 {}\n");
    for v in ["vec2", "vec3", "vec4"] {
        s.push_str(&format!(
            "fn dot(a: {v}, b: {v}) -> f64 {{}}\nfn length(v: {v}) -> f64 {{}}\nfn normalize(v: {v}) -> {v} {{}}\nfn mix(a: {v}, b: {v}, t: f64) -> {v} {{}}\n"
        ));
    }
    s.push_str("fn cross(a: vec3f, b: vec3f) -> vec3f {}\n");
    for v in ["vec2f", "vec3f", "vec4f"] {
        s.push_str(&format!(
            "fn dot(a: {v}, b: {v}) -> f32 {{}}\nfn length(v: {v}) -> f32 {{}}\nfn normalize(v: {v}) -> {v} {{}}\nfn mix(a: {v}, b: {v}, t: f32) -> {v} {{}}\n"
        ));
    }
    s
}

const FIXED: &str = "\
pub enum Level { error, warning }
pub record Site { id: int }
pub record Report { level: Level = .error, message: String, tip: String? = none, at: Site? = none }
pub union Clock { tick(seconds: f64), frame, demand, audio(rate: int, block: int) }
pub record Mono { samples: [f32] }
pub record Stereo { left: [f32], right: [f32] }
pub record Time { now: f64, dt: f64 }
pub record Rng { state: u32 }
pub record ParamF64 { value: f64 }
pub record ParamInt { value: int }
let pi: f64 = 0.0
let inf: f64 = 0.0
let nan: f64 = 0.0
fn next(r: inout Rng) -> f64 {}
fn trim(s: String) -> String {}
fn trimStart(s: String) -> String {}
fn trimEnd(s: String) -> String {}
fn split(s: String, sep: String) -> [String] {}
fn words(s: String) -> [String] {}
fn splitBefore(s: String, test: (Char) -> bool) -> [String] {}
fn startsWith(s: String, p: String) -> bool {}
fn endsWith(s: String, p: String) -> bool {}
fn contains(s: String, sub: String) -> bool {}
fn replace(s: String, old: String, new: String) -> String {}
fn slice(s: String, a: int, b: int = 0) -> String {}
fn indexOf(s: String, sub: String) -> int? {}
fn repeat(s: String, n: int) -> String {}
fn toF64(s: String) -> f64? {}
fn toInt(s: String) -> int? {}
fn slice(b: Bytes, a: int, c: int = 0) -> Bytes {}
fn reversed(b: Bytes) -> Bytes {}
fn min(b: Bytes) -> u8? {}
fn max(b: Bytes) -> u8? {}
fn filter(b: Bytes, test: (u8) -> bool) -> Bytes {}
fn sorted(b: Bytes, less: (u8, u8) -> bool) -> Bytes {}
fn map<T, R>(xs: [T], f: (T) -> R) -> [R] {}
fn filter<T>(xs: [T], test: (T) -> bool) -> [T] {}
fn flatMap<T, R>(xs: [T], f: (T) -> [R]) -> [R] {}
fn reduce<T, R>(xs: [T], initial: R, f: (R, T) -> R) -> R {}
fn any<T>(xs: [T], test: (T) -> bool) -> bool {}
fn all<T>(xs: [T], test: (T) -> bool) -> bool {}
fn find<T>(xs: [T], test: (T) -> bool) -> T? {}
fn findIndex<T>(xs: [T], test: (T) -> bool) -> int? {}
fn contains<T>(xs: [T], x: T) -> bool {}
fn indexOf<T>(xs: [T], x: T) -> int? {}
fn lastIndexOf<T>(xs: [T], x: T) -> int? {}
fn slice<T>(xs: [T], a: int, b: int = 0) -> [T] {}
fn startsWith<T>(xs: [T], ys: [T], at: int = 0) -> bool {}
fn reversed<T>(xs: [T]) -> [T] {}
fn sorted<T>(xs: [T], less: (T, T) -> bool) -> [T] {}
fn join(xs: [String], sep: String) -> String {}
fn indexed<T>(xs: [T]) -> [(int, T)] {}
fn get<T>(xs: [T], i: int) -> T? {}
fn fill(b: inout Bytes, value: u8, from: int = 0, to: int? = none) {}
fn copy(b: inout Bytes, from: Bytes, at: int = 0) {}
fn push<T>(xs: inout [T], x: T) {}
fn swapAt<T>(xs: inout [T], i: int, j: int) {}
fn truncate<T>(xs: inout [T], n: int) {}
fn removeFirst<T>(xs: inout [T]) -> T {}
fn removeLast<T>(xs: inout [T]) -> T {}
fn contains<K, V>(m: [K: V], k: K) -> bool {}
fn contains<T>(s: Set<T>, x: T) -> bool {}
fn remove<K, V>(m: inout [K: V], k: K) {}
fn remove<T>(s: inout Set<T>, x: T) {}
fn insert<T>(s: inout Set<T>, x: T) {}
";

/// Names in the core file, by name: functions (every overload, in declaration order) and
/// constants.
#[derive(Default)]
pub(crate) struct CoreIndex {
    pub fns: OrderedMap<String, Vec<DeclRef>>,
    pub consts: OrderedMap<String, DeclRef>,
}

pub(crate) fn index_core(decls: &[Decl], file: crate::checked::FileId) -> CoreIndex {
    let mut idx = CoreIndex::default();
    for (i, d) in decls.iter().enumerate() {
        let r = DeclRef { file, index: i as u32 };
        match d {
            Decl::Fn(f) => {
                let mut v = idx.fns.get(&f.head.name).cloned().unwrap_or_default();
                v.push(r);
                idx.fns.insert(f.head.name.clone(), v);
            }
            Decl::Const { head, .. } => {
                idx.consts.insert(head.name.clone(), r);
            }
            _ => {}
        }
    }
    idx
}
