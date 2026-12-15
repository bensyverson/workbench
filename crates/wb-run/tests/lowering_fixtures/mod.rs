//! Forms the checker accepts that lowering once refused, so the run silently used the tree walker.
//! Each fixture is a source whose named Programs must run on the engine asked for and give the
//! tree's record. Included by `tests/it/lowering_forms.rs` (tree, IR, LIR, C) and by bench-wasmi's
//! `tests/it/lowering_forms.rs` (wasm).

/// A source and the Programs of it to hold.
pub struct Fixture {
    pub name: &'static str,
    pub source: &'static str,
    pub programs: &'static [&'static str],
}

macro_rules! program {
    ($builder:literal, $decls:literal, $step:literal, $programs:literal) => {
        concat!(
            "bench 1\n",
            $builder,
            "\npub record State { n: int = 0, m: int = 0 }\n",
            $decls,
            "\npub language C {\n",
            "  fn clock(p: C) -> Clock { return .tick(seconds: 0.25) }\n",
            "  fn init(p: C) -> State { return State() }\n",
            "  fn step(st: inout State, p: C) {\n",
            $step,
            "\n  }\n",
            "  fn text(st: State, p: C) -> String { return \"{st.n} {st.m}\" }\n",
            "}\n",
            $programs
        )
    };
}

/// An optional function field, called every way a test can open it.
const OPTIONAL_CALL: &str = program!(
    "pub builder Inner { g: ((int) -> int)? }\n\
     pub builder C { bot: ((int) -> int)?, risky: ((int) -> int fails)?, hs: [Inner] }",
    "fn twice(x: int) -> int { return x * 2 }",
    "    if p.bot != none { st.n = p.bot(st.n) }
    let f = p.bot
    if f != none {
      st.n = f(st.n)
    } else {
      st.n += 1
    }
    if p.bot != none && p.bot(st.n) > 0 { st.m += p.bot(1) }
    st.m += if p.bot != none { p.bot(st.n) } else { 1 }
    for h in p.hs {
      if h.g != none { st.n = h.g(st.n) % 1000 }
    }
    if p.risky != none {
      match p.risky(st.n % 7) {
        .ok(v) => { st.m += v }
        .failed(why) => { st.m -= 1 }
      }
    }
    if p.bot != none {
      let k = st.n
      st.n = [1, 2].map((v) => v + k + p.bot(v)).reduce(0, (a, b) => a + b) % 1000
    }
    let g = p.bot
    if g == none { return }
    st.m = (g(st.m) + [1, 2].map(g).reduce(0, (a, b) => a + b)) % 1000",
    "pub let unset = C()
pub let set = C()
  .bot((x) => x + 3)
  .risky((x) => if x > 3 { fail(\"big\") } else { x })
  .hs(Inner().g((x) => x * 5))
  .hs(Inner())
pub let named = C().bot(twice)
pub let refusing = C().risky((x) => fail(\"no\"))
"
);

/// A function value chosen by `??`, assigned after its `let`, given to a function that takes it,
/// and passed to a lambda that calls what it is given.
const RUNTIME_VALUES: &str = program!(
    "pub builder C { bot: ((int) -> int)? }",
    "fn app(h: ((int) -> int) -> int, x: int) -> int { return h((y) => y + x) }\n\
     fn pass(h: ((int) -> int) -> int, g: (int) -> int) -> int { return h(g) }\n\
     fn run(g: (int) -> int, k: int) -> int { return pass((f) => f(k), g) }",
    "    let k = st.n
    let f = p.bot ?? ((x) => x + k + 5)
    st.n = f(st.n) % 1000
    let g: (int) -> int
    if st.n % 2 == 0 {
      g = (x) => x * 3 + k
    } else {
      g = (x) => x - k
    }
    st.m = (st.m + g(st.n)) % 1000
    st.m += app((h) => h(2), st.m % 10)
    st.n += unwrap(p.bot, (h) => h(k), else: 7)
    let own = (x: int) => x + k
    st.m = (st.m + pass((h) => h(3), own) + run((x) => x * 2, st.m % 7)) % 1000",
    "pub let unset = C()
pub let set = C().bot((x) => x + 1)
"
);

/// A core function held in a builder's field, and a changed copy of a builder with another lambda.
const HELD_AND_CHANGED: &str = program!(
    "pub builder C { a: (int) -> int, b: ((int, int) -> int)?, h: (((int) -> int) -> int)? }",
    "fn mk(g: (int) -> int, k: int) -> C { return C().a((x) => g(x) + k) }\n\
     fn over(g: (int, int) -> int) -> C { return mk((x) => g(x, 3), 1) }",
    "    st.n = p.a(st.n - 9)
    if p.b != none { st.m = p.b(st.m + 4, st.n) }
    let q = p.with(a: (x) => x + st.n)
    st.m += q.a(1)
    if p.h != none { st.m += p.h((x) => x + st.n) % 100 }",
    "pub let held = C().a(abs).b(max)
pub let wrapped: C = mk(abs, 2)
pub let twice_wrapped: C = over(max)
pub let plain = C().a((x) => x + 1).h((g) => g(1) + g(2))
"
);

/// The list functions on a `Bytes`.
const BYTES: &str = program!(
    "pub builder C {}",
    "",
    "    var b = Bytes(count: 5)
    b[0] = u8(st.n % 200)
    b[3] = u8(9)
    let k = st.n % 3
    st.m = b.map((x) => int(x) + k).reduce(0, (a, c) => a + c)
    st.m += b.reduce(1, (a, c) => a + int(c))
    st.m += b.flatMap((c) => [int(c), 1]).count
    if b.any((c) => c > 8) { st.m += 100 }
    if b.all((c) => c < 250) { st.m += 1000 }
    st.m += int(b.find((c) => c > 0) ?? u8(3))
    st.m += b.findIndex((c) => c == 9) ?? 99
    st.n += 1 + b.filter((c) => c == 0).count",
    "pub let only = C()
"
);

/// A tuple `let` with no value, assigned later.
const LATE_TUPLE: &str = program!(
    "pub builder C {}",
    "",
    "    var (a, b): (int, int)
    if st.n > 2 {
      a = 1
      b = 2
    } else {
      a = 3
      b = 4
    }
    st.n += a
    st.m += b",
    "pub let only = C()
"
);

pub const FIXTURES: &[Fixture] = &[
    Fixture {
        name: "optional-call",
        source: OPTIONAL_CALL,
        programs: &["unset", "set", "named", "refusing"],
    },
    Fixture {
        name: "runtime-values",
        source: RUNTIME_VALUES,
        programs: &["unset", "set"],
    },
    Fixture {
        name: "held-and-changed",
        source: HELD_AND_CHANGED,
        programs: &["held", "plain", "wrapped", "twice_wrapped"],
    },
    Fixture {
        name: "bytes",
        source: BYTES,
        programs: &["only"],
    },
    Fixture {
        name: "late-tuple",
        source: LATE_TUPLE,
        programs: &["only"],
    },
];
