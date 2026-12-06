#![allow(dead_code)]
//! A seeded generator of checked Bench programs, for the parity sweep (`tests/it/parity_gen.rs`).
//!
//! **Its shape: type-directed generation of source text.** Every expression is made for a type it
//! must have, from the variables in scope of that type, literals, operators, calls and the core
//! functions; every statement keeps a scoped environment of typed names, each name used once, so a
//! program checks by construction (the sweep asserts it: a program that does not check is a bug
//! here). Source text rather than an AST or IR, so each program goes through the whole pipeline
//! both engines share (parser, checker) and the lowering under test, and a failing seed prints a
//! program a person can read and paste into a test.
//!
//! **No undefined behavior by design**: Bench has none, so every program is defined, traps
//! included; the generator only keeps a program's traps from being so common that the code after
//! them never runs: a trap-prone form (a raw index, a division by a value that may be zero, a
//! conversion that may not fit, an exponent that may be negative, an `int` multiplication) is
//! chosen less often than its guarded twin (`get(..) ?? 0`, a divisor `| 1`, a wrapping operator).
//! A loop always ends: a `while` counts up to a bound, and a loop or recursion with a large bound
//! is how a program runs out of a budget (a `for` of 100,000 passes, `deep(400)` past the default
//! depth, a list grown in a loop); the sweep also cuts each budget to one short of what each run
//! used, so every program that counts something runs out of each budget it counts.

use std::fmt::Write;

/// SplitMix64: small, seedable and the same on every machine.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    /// True `percent` times in a hundred.
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
    pub fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
}

/// The types a generated program uses: each has a literal form, so an expression of any of them
/// can always be made.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ty {
    Int,
    U8,
    F64,
    Bool,
    Str,
    List,
    Map,
    Opt,
    Rec,
    Color,
    Chr,
    F32,
    Tup,
    Set,
    Bytes,
    Vec3,
    Un,
    Map2,
}

impl Ty {
    fn name(self) -> &'static str {
        match self {
            Ty::Int => "int",
            Ty::U8 => "u8",
            Ty::F64 => "f64",
            Ty::Bool => "bool",
            Ty::Str => "String",
            Ty::List => "[int]",
            Ty::Map => "[int: int]",
            Ty::Opt => "int?",
            Ty::Rec => "R",
            Ty::Color => "Color",
            Ty::Chr => "Char",
            Ty::F32 => "f32",
            Ty::Tup => "(int, String)",
            Ty::Set => "Set<int>",
            Ty::Bytes => "Bytes",
            Ty::Vec3 => "vec3",
            Ty::Un => "U",
            Ty::Map2 => "[int: [int: int]]",
        }
    }
}

const ALL: [Ty; 18] = [
    Ty::Map2,
    Ty::Chr,
    Ty::F32,
    Ty::Tup,
    Ty::Set,
    Ty::Bytes,
    Ty::Vec3,
    Ty::Un,
    Ty::Int,
    Ty::U8,
    Ty::F64,
    Ty::Bool,
    Ty::Str,
    Ty::List,
    Ty::Map,
    Ty::Opt,
    Ty::Rec,
    Ty::Color,
];

const PRELUDE: &str = "record R { a: int, xs: [int], k: int = 3 }
enum Color { red, green, blue }
union U { num(x: int, y: int), word(s: String), nil }
let K: int = 3 * 4
let KL: [int] = [4, 5, 6]
fn twice(x: int) -> int { return x * 2 }
fn apply(f: (int) -> int, x: int) -> int { return f(x) }
fn walk(c: inout int, k: int) -> int fails {
  c += 1
  if k > 2 { fail(\"deep\") }
  return (try walk(&c, k + 1)) + k
}
fn tryer(a: int, b: int) -> int fails {
  let q = try safeDiv(a, b)
  return q + (try safeDiv(b, 2))
}
fn bump(x: inout int, d: int) { x += d }
fn grow(xs: inout [int], v: int) { xs.push(v) }
fn safeDiv(a: int, b: int) -> int fails {
  if b == 0 { fail(\"zero\") }
  return a / b
}
fn deep(n: int) -> int {
  if n <= 0 { return 0 }
  return deep(n - 1) + 1
}
";

#[derive(Clone)]
struct Var {
    name: String,
    ty: Ty,
    mutable: bool,
}

/// How big a program grows.
#[derive(Clone, Copy)]
pub struct Size {
    pub helpers: usize,
    pub stmts: usize,
    pub depth: usize,
}

pub const SIZE: Size = Size {
    helpers: 3,
    stmts: 10,
    depth: 3,
};

struct Gen<'r> {
    rng: &'r mut Rng,
    scopes: Vec<Vec<Var>>,
    /// The helpers a body may call: those declared before it, so no helper recurses.
    helpers: usize,
    fresh: usize,
    /// Loop nesting, for `break` and `continue`.
    loops: usize,
    /// Inside a string's braces, where a line may not end (so no `match`).
    one_line: usize,
    size: Size,
}

/// A program for `seed`: the prelude, a few helpers and `main`, which returns every variable it
/// declared at its top level, so the whole final state is compared.
pub fn program(seed: u64, size: Size) -> String {
    let mut rng = Rng::new(seed);
    let mut g = Gen {
        rng: &mut rng,
        scopes: Vec::new(),
        helpers: 0,
        fresh: 0,
        loops: 0,
        one_line: 0,
        size,
    };
    let mut out = String::from(PRELUDE);
    for k in 0..size.helpers {
        out.push_str(&g.helper(k));
        g.helpers = k + 1;
    }
    out.push_str(&g.main());
    out
}

impl Gen<'_> {
    fn name(&mut self, stem: &str) -> String {
        self.fresh += 1;
        format!("{stem}{}", self.fresh)
    }

    fn bind(&mut self, name: &str, ty: Ty, mutable: bool) {
        if let Some(s) = self.scopes.last_mut() {
            s.push(Var {
                name: name.to_string(),
                ty,
                mutable,
            });
        }
    }

    fn vars(&self, ty: Ty, mutable: bool) -> Vec<String> {
        self.scopes
            .iter()
            .flatten()
            .filter(|v| v.ty == ty && (v.mutable || !mutable))
            .map(|v| v.name.clone())
            .collect()
    }

    fn var(&mut self, ty: Ty, mutable: bool) -> Option<String> {
        let vs = self.vars(ty, mutable);
        if vs.is_empty() {
            None
        } else {
            Some(self.rng.pick(&vs).clone())
        }
    }

    // ---- declarations ----

    fn helper(&mut self, k: usize) -> String {
        self.scopes.push(Vec::new());
        self.bind("a", Ty::Int, false);
        self.bind("b", Ty::Int, false);
        let mut body = String::new();
        let n = 1 + self.rng.below(self.size.stmts / 2 + 1);
        for _ in 0..n {
            body.push_str(&self.stmt(1));
        }
        let ret = self.expr(Ty::Int, self.size.depth);
        self.scopes.pop();
        format!("fn f{k}(a: int, b: int) -> int {{\n{body}return {ret}\n}}\n")
    }

    fn main(&mut self) -> String {
        self.scopes.push(Vec::new());
        let mut body = String::new();
        for (name, ty, init) in [
            ("n", Ty::Int, "0"),
            ("xs", Ty::List, "[1, 2, 3]"),
            ("m", Ty::Map, "[1: 10]"),
            ("r", Ty::Rec, "R(a: 1, xs: [])"),
            ("s", Ty::Str, "\"ab\""),
            ("f", Ty::F64, "1.5"),
            ("c", Ty::Color, "Color.green"),
            ("o", Ty::Opt, "none"),
            ("u", Ty::U8, "7"),
            ("t", Ty::Bool, "true"),
            ("ch", Ty::Chr, "'b'"),
            ("g", Ty::F32, "f32(0.5)"),
            ("tp", Ty::Tup, "(1, \"x\")"),
            ("st", Ty::Set, "Set([1, 2])"),
            ("by", Ty::Bytes, "Bytes([1, 2, 3])"),
            ("vc", Ty::Vec3, "vec3(1.0, 2.0, 3.0)"),
            ("un", Ty::Un, "U.num(x: 1, y: 2)"),
            ("mm", Ty::Map2, "[1: [2: 3]]"),
        ] {
            let _ = writeln!(body, "var {name}: {} = {init}", ty.name());
            self.bind(name, ty, true);
        }
        for _ in 0..self.size.stmts {
            body.push_str(&self.stmt(1));
        }
        let top = self.scopes.pop().unwrap_or_default();
        let names: Vec<&str> = top.iter().map(|v| v.name.as_str()).collect();
        let tys: Vec<&str> = top.iter().map(|v| v.ty.name()).collect();
        format!(
            "fn main() -> ({}) {{\n{body}return ({})\n}}\n",
            tys.join(", "),
            names.join(", ")
        )
    }

    // ---- statements ----

    fn block(&mut self, depth: usize) -> String {
        self.scopes.push(Vec::new());
        let mut out = String::new();
        let n = 1 + self.rng.below(3);
        for _ in 0..n {
            out.push_str(&self.stmt(depth + 1));
        }
        self.scopes.pop();
        out
    }

    fn stmt(&mut self, depth: usize) -> String {
        let d = self.size.depth;
        let nested = depth < 3;
        loop {
            let choice = self.rng.below(36);
            let s = match choice {
                0 | 1 => {
                    let ty = *self.rng.pick(&ALL);
                    let e = self.expr(ty, d);
                    let mutable = self.rng.chance(60);
                    let name = self.name("v");
                    self.bind(&name, ty, mutable);
                    let kw = if mutable { "var" } else { "let" };
                    format!("{kw} {name}: {} = {e}\n", ty.name())
                }
                2 | 3 => {
                    let ty = *self.rng.pick(&ALL);
                    let Some(x) = self.var(ty, true) else { continue };
                    format!("{x} = {}\n", self.expr(ty, d))
                }
                4 | 5 => {
                    let ty = *self.rng.pick(&[Ty::Int, Ty::Int, Ty::F64, Ty::Str, Ty::U8]);
                    let Some(x) = self.var(ty, true) else { continue };
                    let op = match ty {
                        Ty::Str => "+=",
                        Ty::Int if self.rng.chance(30) => *self.rng.pick(&["*=", "/=", "%="]),
                        _ => *self.rng.pick(&["+=", "-="]),
                    };
                    format!("{x} {op} {}\n", self.expr(ty, d))
                }
                6 => {
                    let Some(xs) = self.var(Ty::List, true) else { continue };
                    format!("{xs}.push({})\n", self.expr(Ty::Int, d))
                }
                7 => {
                    let Some(xs) = self.var(Ty::List, true) else { continue };
                    let i = self.index(&xs);
                    format!("{xs}[{i}] = {}\n", self.expr(Ty::Int, d))
                }
                8 => {
                    let Some(xs) = self.var(Ty::List, true) else { continue };
                    match self.rng.below(4) {
                        0 => format!("{xs}.truncate({})\n", self.small()),
                        1 => format!("{xs}.swapAt({}, {})\n", self.index(&xs), self.index(&xs)),
                        _ => {
                            let name = self.name("p");
                            let end = if self.rng.chance(50) {
                                "removeLast"
                            } else {
                                "removeFirst"
                            };
                            let s = format!("let {name}: int = {xs}.{end}()\n");
                            self.bind(&name, Ty::Int, false);
                            s
                        }
                    }
                }
                9 => {
                    let Some(m) = self.var(Ty::Map, true) else { continue };
                    let k = self.key();
                    match self.rng.below(3) {
                        0 => format!("{m}[{k}] = {}\n", self.expr(Ty::Int, d)),
                        1 => format!(
                            "{m}[{k}, default: {}] += {}\n",
                            self.leaf(Ty::Int),
                            self.expr(Ty::Int, d)
                        ),
                        _ => format!("{m}.remove({k})\n"),
                    }
                }
                10 => {
                    let Some(r) = self.var(Ty::Rec, true) else { continue };
                    match self.rng.below(4) {
                        0 => format!("{r}.a = {}\n", self.expr(Ty::Int, d)),
                        1 => format!("{r}.a += {}\n", self.expr(Ty::Int, d)),
                        2 => format!("{r}.xs.push({})\n", self.expr(Ty::Int, d)),
                        _ => {
                            let i = self.index(&format!("{r}.xs"));
                            format!("{r}.xs[{i}] = {}\n", self.expr(Ty::Int, d))
                        }
                    }
                }
                11 => {
                    // `inout` through a place: a variable, a field, a list item or a map entry.
                    // The amount is a literal: a read of the place would overlap it (A051).
                    let lit = (*self.rng.pick(&["1", "(-2)", "100", "2147483647"])).to_string();
                    let place = match self.rng.below(4) {
                        0 => self.var(Ty::Int, true),
                        1 => self.var(Ty::Rec, true).map(|r| format!("{r}.a")),
                        2 => self.var(Ty::List, true).map(|xs| {
                            let i = self.small();
                            format!("{xs}[{i}]")
                        }),
                        _ => self.var(Ty::Map, true).map(|m| {
                            let k = self.key();
                            format!("{m}[{k}, default: 0]")
                        }),
                    };
                    let Some(place) = place else { continue };
                    format!("bump(&{place}, {lit})\n")
                }
                12 => {
                    let Some(xs) = self.var(Ty::List, true) else { continue };
                    format!("grow(&{xs}, {})\n", self.leaf(Ty::Int))
                }
                13 | 14 if nested => {
                    let c = self.expr(Ty::Bool, d);
                    let a = self.block(depth);
                    if self.rng.chance(50) {
                        let b = self.block(depth);
                        format!("if {c} {{\n{a}}} else {{\n{b}}}\n")
                    } else {
                        format!("if {c} {{\n{a}}}\n")
                    }
                }
                15 if nested => {
                    let i = self.name("i");
                    let n = if self.rng.chance(4) {
                        // Runs out of steps under the sweep's budget.
                        "100000".to_string()
                    } else if self.rng.chance(70) {
                        self.small()
                    } else {
                        self.expr(Ty::Int, 1)
                    };
                    self.scopes.push(Vec::new());
                    self.bind(&i, Ty::Int, false);
                    self.loops += 1;
                    let body = self.block(depth);
                    self.loops -= 1;
                    self.scopes.pop();
                    format!("for {i} in 0 ..< {n} {{\n{body}}}\n")
                }
                16 if nested => {
                    let Some(xs) = self.var(Ty::List, false) else { continue };
                    let v = self.name("e");
                    self.scopes.push(Vec::new());
                    self.bind(&v, Ty::Int, false);
                    self.loops += 1;
                    let body = self.block(depth);
                    self.loops -= 1;
                    self.scopes.pop();
                    format!("for {v} in {xs} {{\n{body}}}\n")
                }
                17 if nested => {
                    let w = self.name("w");
                    let n = self.small();
                    self.scopes.push(Vec::new());
                    self.loops += 1;
                    let c = if self.rng.chance(50) {
                        String::new()
                    } else {
                        format!(" && {}", self.expr(Ty::Bool, 1))
                    };
                    let body = self.block(depth);
                    self.loops -= 1;
                    self.scopes.pop();
                    format!("var {w} = 0\nwhile {w} < {n}{c} {{\n{w} += 1\n{body}}}\n")
                }
                18 if self.loops > 0 => {
                    let c = self.expr(Ty::Bool, 1);
                    let kw = if self.rng.chance(50) { "break" } else { "continue" };
                    format!("if {c} {{ {kw} }}\n")
                }
                19 if nested => {
                    let Some(c) = self.var(Ty::Color, false) else { continue };
                    let a = self.block(depth);
                    let b = self.block(depth);
                    let z = self.block(depth);
                    format!("match {c} {{\n.red => {{\n{a}}}\n.green => {{\n{b}}}\n_ => {{\n{z}}}\n}}\n")
                }
                20 => {
                    // Large enough to run out of depth under the default budget, now and then.
                    let n = if self.rng.chance(15) {
                        "400".to_string()
                    } else {
                        self.small()
                    };
                    let name = self.name("d");
                    self.bind(&name, Ty::Int, false);
                    format!("let {name}: int = deep({n})\n")
                }
                21 if nested => {
                    // A list grown in a loop: cells.
                    let Some(xs) = self.var(Ty::List, true) else { continue };
                    let i = self.name("g");
                    let n = if self.rng.chance(20) { "5000" } else { "20" };
                    format!("for {i} in 0 ..< {n} {{ {xs}.push({i}) }}\n")
                }
                22 => {
                    let Some(s) = self.var(Ty::Str, true) else { continue };
                    format!("{s} = \"{{{s}}}{{{s}}}\"\n")
                }
                23 => {
                    let Some(o) = self.var(Ty::Opt, false) else { continue };
                    let a = self.block(depth);
                    format!("if {o} != none {{\n{a}}}\n")
                }
                24 => {
                    let Some(s) = self.var(Ty::Set, true) else { continue };
                    let op = if self.rng.chance(70) { "insert" } else { "remove" };
                    format!("{s}.{op}({})\n", self.expr(Ty::Int, d))
                }
                25 => {
                    let Some(b) = self.var(Ty::Bytes, true) else { continue };
                    match self.rng.below(3) {
                        0 => format!("{b}.push({})\n", self.expr(Ty::U8, d)),
                        1 => format!("{b}[{}] = {}\n", self.index(&b), self.expr(Ty::U8, d)),
                        _ => format!("{b}.truncate({})\n", self.small()),
                    }
                }
                26 => {
                    // A write through a tuple item, a vector component or a field with a default.
                    match self.rng.below(3) {
                        0 => {
                            let Some(t) = self.var(Ty::Tup, true) else { continue };
                            format!("{t}.0 += {}\n", self.expr(Ty::Int, d))
                        }
                        1 => {
                            let Some(v) = self.var(Ty::Vec3, true) else { continue };
                            format!("{v}.y = {}\n", self.expr(Ty::F64, d))
                        }
                        _ => {
                            let Some(r) = self.var(Ty::Rec, true) else { continue };
                            format!("{r}.k = {}\n", self.expr(Ty::Int, d))
                        }
                    }
                }
                27 if self.one_line == 0 => {
                    // A failing call that takes a place `inout`, taken apart.
                    let Some(c) = self.var(Ty::Int, true) else { continue };
                    let (ok, err) = (self.name("q"), self.name("z"));
                    let name = self.name("w");
                    self.bind(&name, Ty::Int, false);
                    format!(
                        "let {name}: int = match walk(&{c}, {}) {{\n.ok({ok}) => {ok}\n.failed({err}) => -3\n}}\n",
                        self.small()
                    )
                }
                28 => {
                    let Some(xs) = self.var(Ty::List, true) else { continue };
                    format!("{xs} = {xs}.map(twice)\n")
                }
                29 => {
                    let Some(c) = self.var(Ty::Chr, true) else { continue };
                    format!("{c} = {}\n", self.expr(Ty::Chr, d))
                }
                30 => {
                    let Some(u) = self.var(Ty::Un, true) else { continue };
                    format!("{u} = {}\n", self.expr(Ty::Un, d))
                }
                31 | 32 => {
                    // Nested maps: two defaults in one place walk, stored, compound-stored,
                    // changed and passed `inout`.
                    let Some(m) = self.var(Ty::Map2, true) else { continue };
                    let (k1, k2) = (self.key(), self.key());
                    let dflt = (*self.rng.pick(&["0", "5", "2147483647"])).to_string();
                    let place = format!("{m}[{k1}, default: []][{k2}, default: {dflt}]");
                    match self.rng.below(4) {
                        0 => format!("{place} = {}\n", self.expr(Ty::Int, d)),
                        1 => format!("{place} += {}\n", self.expr(Ty::Int, d)),
                        2 => format!("bump(&{place}, {})\n", (*self.rng.pick(&["1", "(-2)", "100"]))),
                        _ => format!("{m}[{k1}, default: []].remove({k2})\n"),
                    }
                }
                _ => continue,
            };
            return s;
        }
    }

    // ---- expressions ----

    /// A small non-negative literal.
    fn small(&mut self) -> String {
        self.rng.below(6).to_string()
    }

    /// A map key: a small literal, so keys meet.
    fn key(&mut self) -> String {
        self.rng.below(4).to_string()
    }

    /// An index into `xs`, mostly in range.
    fn index(&mut self, xs: &str) -> String {
        match self.rng.below(10) {
            0 => self.expr(Ty::Int, 1),
            1 | 2 => format!("max({xs}.count - 1, 0)"),
            _ => self.rng.below(3).to_string(),
        }
    }

    fn leaf(&mut self, ty: Ty) -> String {
        if self.rng.chance(55)
            && let Some(v) = self.var(ty, false)
        {
            return v;
        }
        let r = &mut *self.rng;
        match ty {
            Ty::Int => (*r.pick(&[
                "0",
                "1",
                "2",
                "3",
                "7",
                "10",
                "(-1)",
                "(-5)",
                "100",
                "46341",
                "2147483647",
                "(-2147483648)",
            ]))
            .to_string(),
            Ty::U8 => (*r.pick(&["0", "1", "7", "128", "200", "255"])).to_string(),
            Ty::F64 => (*r.pick(&["0.0", "1.5", "(-2.25)", "0.1", "1e300", "3.0", "(-0.0)"])).to_string(),
            Ty::Bool => (*r.pick(&["true", "false"])).to_string(),
            Ty::Str => (*r.pick(&["\"\"", "\"ab\"", "\"héllo\"", "\"a,b\""])).to_string(),
            Ty::List => (*r.pick(&["[int]()", "[1, 2, 3]", "[5]", "[0, -1]"])).to_string(),
            Ty::Map => (*r.pick(&["[int: int]()", "[1: 10, 2: 20]", "[0: 0]"])).to_string(),
            Ty::Opt => (*r.pick(&["[int]().first", "[3].first", "[-1].get(0)"])).to_string(),
            Ty::Rec => "R(a: 2, xs: [1])".to_string(),
            Ty::Color => (*r.pick(&["Color.red", "Color.green", "Color.blue"])).to_string(),
            Ty::Chr => (*r.pick(&["'a'", "'b'", "'é'", "'\\n'", "' '", "'7'"])).to_string(),
            Ty::F32 => (*r.pick(&["f32(0.1)", "f32(1.5)", "f32(-2.25)", "f32(16777216.0)", "f32(3.4e38)"])).to_string(),
            Ty::Tup => (*r.pick(&["(1, \"a\")", "(0, \"\")", "(-5, \"héllo\")"])).to_string(),
            Ty::Set => (*r.pick(&["Set<int>()", "Set([1, 2, 3])", "Set([5])"])).to_string(),
            Ty::Bytes => (*r.pick(&["Bytes([])", "Bytes([1, 2, 3])", "Bytes([255, 0])"])).to_string(),
            Ty::Vec3 => (*r.pick(&["vec3(1.0, 2.0, 3.0)", "vec3(0.0, 0.0, 0.0)", "vec3(-1.5, 0.5, 4.0)"])).to_string(),
            Ty::Un => (*r.pick(&["U.num(x: 1, y: 2)", "U.word(s: \"w\")", "U.nil"])).to_string(),
            Ty::Map2 => (*r.pick(&["[int: [int: int]]()", "[1: [2: 3]]", "[0: [0: 0], 1: [1: 1]]"])).to_string(),
        }
    }

    fn expr(&mut self, ty: Ty, depth: usize) -> String {
        if depth == 0 || self.rng.chance(25) {
            return self.leaf(ty);
        }
        let d = depth - 1;
        match ty {
            Ty::Int => self.int(d),
            Ty::U8 => match self.rng.below(5) {
                0 => format!("({} +% {})", self.expr(Ty::U8, d), self.expr(Ty::U8, d)),
                1 if self.rng.chance(50) => format!("({} + {})", self.expr(Ty::U8, d), self.expr(Ty::U8, d)),
                2 if self.rng.chance(40) => format!("u8({})", self.expr(Ty::Int, d)),
                3 => format!("({} & {})", self.expr(Ty::U8, d), self.expr(Ty::U8, d)),
                _ => format!("({} -| {})", self.expr(Ty::U8, d), self.expr(Ty::U8, d)),
            },
            Ty::F64 => match self.rng.below(15) {
                9 => format!("f64({})", self.expr(Ty::F32, d)),
                10 => format!("{}.x", self.expr(Ty::Vec3, d)),
                11 => format!("dot({}, {})", self.expr(Ty::Vec3, d), self.expr(Ty::Vec3, d)),
                12 => format!("length({})", self.expr(Ty::Vec3, d)),
                13 => format!("{}[{}]", self.expr(Ty::Vec3, d), self.rng.below(3)),
                14 => format!("f64({})", self.expr(Ty::F32, d)),
                0 => format!("({} + {})", self.expr(Ty::F64, d), self.expr(Ty::F64, d)),
                1 => format!("({} * {})", self.expr(Ty::F64, d), self.expr(Ty::F64, d)),
                2 => format!("({} / {})", self.expr(Ty::F64, d), self.expr(Ty::F64, d)),
                3 => format!("f64({})", self.expr(Ty::Int, d)),
                4 => format!("sqrt({})", self.expr(Ty::F64, d)),
                5 => format!("sin({})", self.expr(Ty::F64, d)),
                6 => format!("floor({})", self.expr(Ty::F64, d)),
                7 => format!("({} % {})", self.expr(Ty::F64, d), self.expr(Ty::F64, d)),
                _ => format!("pow({}, {})", self.expr(Ty::F64, d), self.expr(Ty::F64, d)),
            },
            Ty::Bool => match self.rng.below(16) {
                9 => format!("{}.contains({})", self.expr(Ty::Set, d), self.expr(Ty::Int, d)),
                10 => format!("({} is .nil)", self.expr(Ty::Un, d)),
                11 => format!("({} < {})", self.expr(Ty::Chr, d), self.expr(Ty::Chr, d)),
                12 => format!("({} == {})", self.expr(Ty::Un, d), self.expr(Ty::Un, d)),
                13 => format!("({} == {})", self.expr(Ty::Bytes, d), self.expr(Ty::Bytes, d)),
                14 => format!("({} == {})", self.expr(Ty::Tup, d), self.expr(Ty::Tup, d)),
                15 => format!("({} < {})", self.expr(Ty::F32, d), self.expr(Ty::F32, d)),
                0 => format!("({} < {})", self.expr(Ty::Int, d), self.expr(Ty::Int, d)),
                1 => format!("({} == {})", self.expr(Ty::Int, d), self.expr(Ty::Int, d)),
                2 => format!("({} <= {})", self.expr(Ty::F64, d), self.expr(Ty::F64, d)),
                3 => format!("!{}", self.expr(Ty::Bool, d)),
                4 => format!("({} && {})", self.expr(Ty::Bool, d), self.expr(Ty::Bool, d)),
                5 => format!("({} || {})", self.expr(Ty::Bool, d), self.expr(Ty::Bool, d)),
                6 => format!("{}.contains({})", self.expr(Ty::List, d), self.expr(Ty::Int, d)),
                7 => format!("({} != none)", self.expr(Ty::Opt, d)),
                _ => format!("({} == {})", self.expr(Ty::Color, d), self.leaf(Ty::Color)),
            },
            Ty::Str => match self.rng.below(9) {
                6 => format!("{}.1", self.expr(Ty::Tup, d)),
                7 | 8 => {
                    let ty = if self.rng.chance(50) { Ty::Chr } else { Ty::F32 };
                    self.one_line += 1;
                    let e = self.expr(ty, d);
                    self.one_line -= 1;
                    format!("\"<{{{e}}}>\"")
                }
                0 => format!("({} + {})", self.expr(Ty::Str, d), self.expr(Ty::Str, d)),
                1 => format!("\"<{}>\"", self.interp(d)),
                2 => format!("{}.slice({}, {})", self.expr(Ty::Str, d), self.small(), self.small()),
                3 => format!("{}.replace(\"a\", \"bb\")", self.expr(Ty::Str, d)),
                4 => format!("{}.repeat({})", self.expr(Ty::Str, d), self.small()),
                _ => format!("{}.join(\"-\")", self.strs(d)),
            },
            Ty::List => match self.rng.below(8) {
                0 => format!("[{}, {}]", self.expr(Ty::Int, d), self.expr(Ty::Int, d)),
                1 => format!("({} + {})", self.expr(Ty::List, d), self.expr(Ty::List, d)),
                2 => {
                    let v = self.name("x");
                    let body = self.lambda_body(&v, d);
                    format!("{}.map(({v}) => {body})", self.expr(Ty::List, d))
                }
                3 => {
                    let v = self.name("x");
                    let k = self.expr(Ty::Int, d);
                    format!("{}.filter(({v}) => {v} > {k})", self.expr(Ty::List, d))
                }
                4 => {
                    let v = self.name("x");
                    let body = self.lambda_body(&v, d);
                    format!("List({}, ({v}) => {body})", self.small())
                }
                5 => {
                    let (p, q) = (self.name("x"), self.name("y"));
                    format!("{}.sorted(({p}, {q}) => {p} > {q})", self.expr(Ty::List, d))
                }
                6 => format!("{}.slice({}, {})", self.expr(Ty::List, d), self.small(), self.small()),
                _ => format!("{}.reversed()", self.expr(Ty::List, d)),
            },
            Ty::Map => format!("[{}: {}]", self.key(), self.expr(Ty::Int, d)),
            Ty::Opt => match self.rng.below(5) {
                4 => format!("{}.first?.a", self.opt_recs(d)),
                0 => format!("{}.first", self.expr(Ty::List, d)),
                1 => format!("{}.get({})", self.expr(Ty::List, d), self.small()),
                2 => match self.var(Ty::Map, false) {
                    Some(m) => format!("{m}[{}]", self.key()),
                    None => self.leaf(Ty::Opt),
                },
                _ => format!("{}.indexOf({})", self.expr(Ty::List, d), self.small()),
            },
            Ty::Rec => match self.rng.below(2) {
                0 if self.rng.chance(40) => format!(
                    "R(xs: {}, a: {}, k: {})",
                    self.expr(Ty::List, d),
                    self.expr(Ty::Int, d),
                    self.expr(Ty::Int, d)
                ),
                0 => format!("R(a: {}, xs: {})", self.expr(Ty::Int, d), self.expr(Ty::List, d)),
                _ if self.rng.chance(30) => format!("{}.with(k: {})", self.expr(Ty::Rec, d), self.expr(Ty::Int, d)),
                _ => format!("{}.with(a: {})", self.expr(Ty::Rec, d), self.expr(Ty::Int, d)),
            },
            Ty::Color => {
                let c = self.expr(Ty::Bool, d);
                format!("(if {c} {{ Color.red }} else {{ Color.blue }})")
            }
            Ty::Chr => match self.rng.below(3) {
                0 => format!("(Char({}) ?? 'x')", self.expr(Ty::Int, d)),
                1 => format!("({}.chars.first ?? 'q')", self.expr(Ty::Str, d)),
                _ => format!("(Char(int({}) % 128 + 32) ?? '?')", self.expr(Ty::U8, d)),
            },
            Ty::F32 => match self.rng.below(7) {
                0 => format!("({} + {})", self.expr(Ty::F32, d), self.expr(Ty::F32, d)),
                1 => format!("({} * {})", self.expr(Ty::F32, d), self.expr(Ty::F32, d)),
                2 => format!("({} / {})", self.expr(Ty::F32, d), self.expr(Ty::F32, d)),
                3 => format!("f32({})", self.expr(Ty::F64, d)),
                4 => format!("f32({})", self.expr(Ty::Int, d)),
                5 => format!("sqrt({})", self.expr(Ty::F32, d)),
                _ => format!("sin({})", self.expr(Ty::F32, d)),
            },
            Ty::Tup => format!("({}, {})", self.expr(Ty::Int, d), self.expr(Ty::Str, d)),
            Ty::Set => match self.rng.below(3) {
                0 => format!("Set({})", self.expr(Ty::List, d)),
                1 => format!("Set([{}, {}])", self.expr(Ty::Int, d), self.expr(Ty::Int, d)),
                _ => format!("Set({}.items.map((x) => x + 1))", self.expr(Ty::Set, d)),
            },
            Ty::Bytes => match self.rng.below(5) {
                0 => format!("Bytes([{}, {}])", self.expr(Ty::U8, d), self.expr(Ty::U8, d)),
                1 => format!("({} + {})", self.expr(Ty::Bytes, d), self.expr(Ty::Bytes, d)),
                2 => format!("{}.slice({}, {})", self.expr(Ty::Bytes, d), self.small(), self.small()),
                3 => format!("{}.reversed()", self.expr(Ty::Bytes, d)),
                _ => format!("Bytes({}.map((x) => u8(x & 255)))", self.expr(Ty::List, d)),
            },
            Ty::Vec3 => match self.rng.below(6) {
                0 => format!(
                    "vec3({}, {}, {})",
                    self.expr(Ty::F64, d),
                    self.expr(Ty::F64, d),
                    self.expr(Ty::F64, d)
                ),
                1 => format!("({} + {})", self.expr(Ty::Vec3, d), self.expr(Ty::Vec3, d)),
                2 => format!("({} * {})", self.expr(Ty::Vec3, d), self.expr(Ty::F64, d)),
                3 => format!("{}.with(y: {})", self.expr(Ty::Vec3, d), self.expr(Ty::F64, d)),
                4 => format!("cross({}, {})", self.expr(Ty::Vec3, d), self.expr(Ty::Vec3, d)),
                _ => format!("normalize({})", self.expr(Ty::Vec3, d)),
            },
            Ty::Map2 => format!("[{}: [{}: {}]]", self.key(), self.key(), self.expr(Ty::Int, d)),
            Ty::Un => match self.rng.below(3) {
                0 => format!("U.num(x: {}, y: {})", self.expr(Ty::Int, d), self.expr(Ty::Int, d)),
                1 => format!("U.word(s: {})", self.expr(Ty::Str, d)),
                _ => format!(
                    "(if {} {{ U.nil }} else {{ {} }})",
                    self.expr(Ty::Bool, d),
                    self.leaf(Ty::Un)
                ),
            },
        }
    }

    fn lambda_body(&mut self, v: &str, d: usize) -> String {
        self.scopes.push(Vec::new());
        self.bind(v, Ty::Int, false);
        let e = format!("({v} + {})", self.expr(Ty::Int, d));
        self.scopes.pop();
        e
    }

    /// A list of zero or one records, for `?.` through `first`.
    fn opt_recs(&mut self, d: usize) -> String {
        if self.rng.chance(25) {
            "[R]()".to_string()
        } else {
            format!("[R(a: {}, xs: {})]", self.expr(Ty::Int, d), self.expr(Ty::List, d))
        }
    }

    fn strs(&mut self, d: usize) -> String {
        format!("[{}, {}]", self.expr(Ty::Str, d), self.expr(Ty::Str, d))
    }

    fn interp(&mut self, d: usize) -> String {
        self.one_line += 1;
        let s = self.interp_part(d);
        self.one_line -= 1;
        s
    }

    fn interp_part(&mut self, d: usize) -> String {
        match self.rng.below(4) {
            0 => format!("{{{}}}", self.expr(Ty::Int, d)),
            1 => format!("{{{}:.2}}", self.expr(Ty::F64, d)),
            2 => format!("{{{}}}", self.expr(Ty::F64, d)),
            _ => format!("{{{}}}", self.expr(Ty::Color, d)),
        }
    }

    fn int(&mut self, d: usize) -> String {
        let e = |g: &mut Self| g.expr(Ty::Int, d);
        match self.rng.below(44) {
            0 | 1 => format!("({} + {})", e(self), e(self)),
            2 => format!("({} - {})", e(self), e(self)),
            3 if self.rng.chance(50) => format!("({} * {})", e(self), e(self)),
            4 => format!("({} *% {})", e(self), e(self)),
            5 => format!("({} +| {})", e(self), e(self)),
            6 => format!("({} / ({} | 1))", e(self), e(self)),
            7 => format!("({} % {})", e(self), e(self)),
            8 => format!("({} ^ {})", e(self), e(self)),
            9 => format!("({} << {})", e(self), e(self)),
            10 => format!("({} ** ({} % 3))", e(self), e(self)),
            11 => format!("abs({})", e(self)),
            12 => format!("max({}, {})", e(self), e(self)),
            13 => format!("{}.count", self.expr(Ty::List, d)),
            14 => {
                let xs = self.expr(Ty::List, d);
                if self.rng.chance(12) {
                    format!("{xs}[{}]", self.small())
                } else {
                    format!("({xs}.get({}) ?? 0)", self.small())
                }
            }
            15 => match self.var(Ty::Map, false) {
                Some(m) => format!("{m}[{}, default: {}]", self.key(), e(self)),
                None => self.leaf(Ty::Int),
            },
            16 => format!("({} ?? {})", self.expr(Ty::Opt, d), e(self)),
            17 => format!("{}.a", self.expr(Ty::Rec, d)),
            18 => format!(
                "(if {} {{ {} }} else {{ {} }})",
                self.expr(Ty::Bool, d),
                e(self),
                e(self)
            ),
            19 if self.one_line == 0 => {
                let c = self.expr(Ty::Color, d);
                format!(
                    "(match {c} {{\n.red => {}\n.green => {}\n.blue => {}\n}})",
                    e(self),
                    e(self),
                    e(self)
                )
            }
            20 | 21 if self.helpers > 0 => {
                let k = self.rng.below(self.helpers);
                format!("f{k}({}, {})", e(self), e(self))
            }
            22 if self.one_line == 0 => {
                let ok = self.name("q");
                let err = self.name("z");
                format!(
                    "(match safeDiv({}, {}) {{\n.ok({ok}) => {ok}\n.failed({err}) => -1\n}})",
                    e(self),
                    e(self)
                )
            }
            23 if self.rng.chance(40) => format!("int({})", self.expr(Ty::F64, d)),
            24 => format!("int({})", self.expr(Ty::U8, d)),
            25 => format!("{}.chars.count", self.expr(Ty::Str, d)),
            26 => {
                let (acc, v) = (self.name("acc"), self.name("x"));
                format!("{}.reduce(0, ({acc}, {v}) => {acc} +% {v})", self.expr(Ty::List, d))
            }
            27 => format!("(-{})", self.leaf(Ty::Int)),
            28 => format!("{}.xs.count", self.expr(Ty::Rec, d)),
            30 => "K".to_string(),
            31 => format!("KL[{}]", self.rng.below(3)),
            32 => format!("{}.k", self.expr(Ty::Rec, d)),
            33 => format!("apply(twice, {})", e(self)),
            34 => format!("{}.0", self.expr(Ty::Tup, d)),
            35 => format!("{}.count", self.expr(Ty::Set, d)),
            36 => format!("int({}.get({}) ?? 0)", self.expr(Ty::Bytes, d), self.small()),
            37 => format!("{}.count", self.expr(Ty::Bytes, d)),
            38 => format!("{}.code", self.expr(Ty::Chr, d)),
            39 => format!("int({})", self.expr(Ty::F32, d)),
            40 => format!("({}.first?.a ?? 0)", self.opt_recs(d)),
            41 => format!("({}.first?.xs.count ?? -1)", self.opt_recs(d)),
            42 if self.one_line == 0 => {
                let u = self.expr(Ty::Un, d);
                let (x, y, s) = (self.name("x"), self.name("y"), self.name("s"));
                format!(
                    "(match {u} {{\n.num(x: {x}, y: {y}) => {x} + {y}\n.word(s: {s}) => {s}.chars.count\n.nil => {}\n}})",
                    e(self)
                )
            }
            43 if self.one_line == 0 => {
                let ok = self.name("q");
                let err = self.name("z");
                format!(
                    "(match tryer({}, {}) {{\n.ok({ok}) => {ok}\n.failed({err}) => -2\n}})",
                    e(self),
                    e(self)
                )
            }
            _ => format!("deep({})", self.small()),
        }
    }
}
