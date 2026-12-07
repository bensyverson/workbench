//! Review 64 probes of the trap proof pass: each case states what the proof must do (admit and agree, or refuse).

use crate::lir_interp::V;
use bench_check::check_source;
use bench_gpu::*;
use bench_ir::lower as lower_ir;

/// How a program fares when `p` reaches `call`: the checker's message, the refusal codes, or the lowered module.
enum Out {
    Rejected(String),
    Refused(Vec<Code>),
    Lowered(Box<crate::scalar::Rig>),
}

fn probe(helpers: &str, call: &str) -> Out {
    let src = format!("{helpers}\nfn p(uv: vec2f) -> vec4f {{\n  return vec4f({call}, 0.0, 0.0, 1.0)\n}}\n");
    let text = format!("bench 1\n{src}\n");
    let c = check_source(&text);
    if !c.ok() {
        return Out::Rejected(format!("{:?}", c.diagnostics));
    }
    let prog = lower_ir(&c, &["p"]).expect("lowers");
    let b = crate::common::Built { text, prog };
    match lower(&b.prog, b.entry("p", 0)) {
        Ok(m) => Out::Lowered(Box::new(crate::scalar::Rig { b, m })),
        Err(Failure::Refused(r)) => Out::Refused(r.iter().map(|n| n.code).collect()),
        Err(e) => panic!("{e:?}"),
    }
}

fn describe(o: &Out) -> String {
    match o {
        Out::Rejected(m) => format!("rejected: {m}"),
        Out::Refused(c) => format!("refused {c:?}"),
        Out::Lowered(_) => "lowered".into(),
    }
}

fn lowered(o: &Out) -> bool {
    matches!(o, Out::Lowered(_))
}

fn must_not_lower(helpers: &str, call: &str) {
    let o = probe(helpers, call);
    assert!(!lowered(&o), "admitted: {helpers}");
}

#[test]
fn probe_f64_range_on_f32_operand_rounds_up_past_i32() {
    // an f64 range whose upper bound is not an f32: the GPU's clamp bound rounds to 2^31
    let h = "fn cell(x: f32) -> int {\n  let c: f64 in -64.0...2147483600.0 = floor(x).clamped()\n  return int(c)\n}\n";
    let o = probe(h, "f32(cell(uv.x))");
    println!("P1 {}", describe(&o));
    assert!(!lowered(&o), "P1 admitted");
}

#[test]
fn probe_counter_assignment() {
    let h = "fn f() -> int {\n  var s = 0\n  for i in 0..<10 {\n    i = 2000000000\n    s = s + i * 2\n  }\n  return s\n}\n";
    println!("P3 {}", describe(&probe(h, "f32(f())")));
}

#[test]
fn probe_extremes_refused() {
    let r = "let k: int in -2147483648...2147483647 = n.clamped()";
    for body in [
        "-k", "abs(k)", "k * k", "k + k", "k - k", "k / 2", "k % 2", "k / -1", "k % -1", "k + 1",
    ] {
        let h = format!("fn f(n: int) -> int {{\n  {r}\n  return {body}\n}}\n");
        let o = probe(&h, "f32(f(3))");
        println!("P5 {body}: {}", describe(&o));
        assert!(!lowered(&o), "P5 admitted {body}");
    }
}

#[test]
fn probe_straddle_and_edges() {
    let ok = |body: &str, lo: i64, hi: i64| {
        let h = format!("fn f(n: int) -> int {{\n  let k: int in {lo}...{hi} = n.clamped()\n  return {body}\n}}\n");
        probe(&h, "f32(f(3))")
    };
    assert!(lowered(&ok("k * k", -46340, 46340)));
    assert!(!lowered(&ok("k * k", -46341, 46341)));
    assert!(lowered(&ok("k + 1", 0, 2147483646)));
    assert!(!lowered(&ok("k + 1", 0, 2147483647)));
    assert!(!lowered(&ok("k - 1", -2147483648, 0)));
    assert!(lowered(&ok("k - 1", -2147483647, 0)));
    assert!(!lowered(&ok("-k", -2147483648, 0)));
    assert!(lowered(&ok("-k", -2147483647, 0)));
    assert!(!lowered(&ok("k / 2", -1, 5)));
    assert!(lowered(&ok("k / 2", 0, 5)));
    assert!(!lowered(&ok("(k - 3) / 2", 0, 5)));
    assert!(!lowered(&ok("(k - 3) % 2", 0, 5)));
}

#[test]
fn probe_state_loops_params() {
    let f = "f32(f(3))";
    must_not_lower(
        "fn f(n: int) -> int {\n  var s = 5\n  for i in 0..<3 {\n    s = s - 4\n  }\n  return s / 2\n}\n",
        f,
    );
    must_not_lower(
        "fn f(n: int) -> int {\n  var s = 5\n  if n > 3 { s = -5 }\n  return s / 2\n}\n",
        f,
    );
    must_not_lower(
        "fn f(n: int) -> int {\n  var s = 5\n  if n > 3 { s = 2000000000 }\n  return s + s\n}\n",
        f,
    );
    must_not_lower(
        "fn f(n: int) -> int {\n  var s = 5\n  while s < 9 { s = s * 100000 }\n  return s * 7\n}\n",
        f,
    );
    must_not_lower(
        "fn f(n: int) -> int {\n  var s = 0\n  for i in 0..<n { s = s + i }\n  return s\n}\n",
        f,
    );
    must_not_lower(
        "fn f(n: int) -> int {\n  var s = 0\n  for i in 0..<n { s = i * i }\n  return s\n}\n",
        f,
    );
    must_not_lower(
        "fn f(n: int) -> int {\n  var s = 0\n  for i in -10..<10 { s = (i / 2) }\n  return s\n}\n",
        f,
    );
}

#[test]
fn probe_float_to_int() {
    let wrap = |body: &str| format!("fn f(x: f32) -> int {{\n  {body}\n}}\n");
    let call = "f32(f(uv.x))";
    must_not_lower(&wrap("return int(floor(x))"), call);
    must_not_lower(
        &wrap("let c: f32 in -3000000000.0...3000000000.0 = floor(x).clamped()\n  return int(c)"),
        call,
    );
    must_not_lower(
        &wrap("let c: f32 in -2147483648.0...2147483648.0 = floor(x).clamped()\n  return int(c)"),
        call,
    );
    must_not_lower(
        &wrap("let c: f32 in -100.0...100.0 = x.clamped()\n  return int(c)"),
        call,
    );
    must_not_lower(
        &wrap("let c: f32 in -100.0...100.0 = (floor(x) * 0.5).clamped()\n  return int(c)"),
        call,
    );
    must_not_lower(
        &wrap("let c: f32 in -100.0...100.0 = floor(x).clamped()\n  return int(c * 0.5)"),
        call,
    );
    must_not_lower(
        &wrap("let c: f32 in -100.0...100.0 = floor(x).clamped()\n  return int(c + 0.5)"),
        call,
    );
    let o = probe(
        &wrap("let c: f32 in -2147483648.0...2147483520.0 = floor(x).clamped()\n  return int(c)"),
        call,
    );
    println!("edge {}", describe(&o));
    if let Out::Lowered(r) = o {
        for x in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            -0.0,
            0.0,
            2147483520.0,
            2147483648.0,
            -2147483648.0,
            -3e9,
            3e9,
            1e30,
            0.5,
            -0.5,
        ] {
            r.agree("f", &[V::F(x)]);
        }
    }
}

#[test]
#[ignore = "red probe for a clamp of a narrower operand (u32, u8, f32) failing the IR verifier"]
fn red_probe_clamp_of_a_narrower_operand_verifies_in_ir() {
    // `[range.into]` clamps any number of the base's kind into the range's type: the operand's type is not the node's
    for src in [
        "fn f(n: u32) -> int {\n  let k: int in 0...100 = n.clamped()\n  return k\n}\n",
        "fn f(n: u8) -> int {\n  let k: int in 0...100 = n.clamped()\n  return k\n}\n",
        "fn f(n: f32) -> f64 {\n  let k: f64 in 0.0...100.0 = n.clamped()\n  return k\n}\n",
    ] {
        let text = format!("bench 1\n{src}\nfn p() -> int {{ return 3 }}\n");
        let c = check_source(&text);
        assert!(c.ok(), "{:?}", c.diagnostics);
        let prog = lower_ir(&c, &["p", "f"]).expect("lowers");
        let found = bench_ir::verify(&prog);
        assert!(found.is_empty(), "IR verifier on {src}: {found:?}");
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn gen_expr(r: &mut Rng, depth: u32) -> String {
    if depth == 0 || r.below(4) == 0 {
        return match r.below(7) {
            0 => "ka".into(),
            1 => "kb".into(),
            2 => "kc".into(),
            3 => format!(
                "{}",
                [0, 1, 2, 3, 7, 255, 65535, 46340, 1000000, 2147483647][r.below(10) as usize]
            ),
            4 => "(ka & 255)".into(),
            5 => format!("{}", -[1, 2, 5, 46341][r.below(4) as usize]),
            _ => "int(fc)".into(),
        };
    }
    let a = gen_expr(r, depth - 1);
    match r.below(9) {
        0 => format!("({a} + {})", gen_expr(r, depth - 1)),
        1 => format!("({a} - {})", gen_expr(r, depth - 1)),
        2 => format!("({a} * {})", gen_expr(r, depth - 1)),
        3 => format!("({a} / {})", [2, 3, 7, 1, -1, -2, 2147483647][r.below(7) as usize]),
        4 => format!("({a} % {})", [2, 3, 7, 1, -1, -2, 2147483647][r.below(7) as usize]),
        5 => format!("(-{a})"),
        6 => format!("abs({a})"),
        7 => format!("({a} & {})", [1, 255, 65535][r.below(3) as usize]),
        _ => format!("({a} + {})", gen_expr(r, depth - 1)),
    }
}

/// Random integer expressions over ranged operands: whatever the proof admits must not trap on the IR interpreter and
/// must agree with the GPU form on the range's edges.
#[test]
#[ignore = "prerelease"]
fn fuzz_admitted_integer_expressions_never_trap() {
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    let edges = [
        0,
        -1,
        1,
        2,
        -2,
        255,
        256,
        46340,
        -46340,
        46341,
        65535,
        i32::MAX,
        i32::MIN,
        i32::MAX - 1,
        i32::MIN + 1,
        1_000_000,
        -1_000_000,
    ];
    let bounds: [(i64, i64); 10] = [
        (0, 100),
        (-100, 100),
        (-46340, 46340),
        (0, 65535),
        (-2147483648, 2147483647),
        (0, 2147483647),
        (-2147483647, 0),
        (-3, 3),
        (1000, 1_000_000),
        (-2147483648, -2147483648),
    ];
    let (mut admitted, mut total) = (0, 0);
    for _ in 0..1500 {
        let (ba, bb, bc) = (
            bounds[r.below(10) as usize],
            bounds[r.below(10) as usize],
            bounds[r.below(10) as usize],
        );
        let body = gen_expr(&mut r, 3);
        let h = format!(
            "fn f(n: int, m: int, x: f32) -> int {{\n  let ka: int in {}...{} = n.clamped()\n  let kb: int in {}...{} = m.clamped()\n  let kc: int in {}...{} = (n + 0).clamped()\n  let fc: f32 in -70000.0...70000.0 = floor(x).clamped()\n  return {body}\n}}\n",
            ba.0, ba.1, bb.0, bb.1, bc.0, bc.1
        );
        total += 1;
        let o = probe(&h, "f32(f(3, 4, uv.x))");
        let Out::Lowered(rig) = o else { continue };
        admitted += 1;
        for &n in &edges {
            for &m in &[0, i32::MAX, i32::MIN, 7, -7] {
                for &x in &[0.0f32, -5.5, 1.0e9, f32::NAN, 69999.5] {
                    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        rig.agree("f", &[V::I(n), V::I(m), V::F(x)])
                    }));
                    assert!(
                        res.is_ok(),
                        "admitted but disagrees or traps at n={n} m={m} x={x}:\n{h}"
                    );
                }
            }
        }
    }
    println!("fuzz: {admitted} of {total} admitted");
    assert!(admitted > 50, "the fuzz exercised too little: {admitted}");
}

fn gen_u32(r: &mut Rng, depth: u32) -> String {
    if depth == 0 || r.below(4) == 0 {
        return match r.below(4) {
            0 => "u".into(),
            1 => "v".into(),
            2 => "(u & 65535)".into(),
            _ => format!(
                "{}",
                [0, 1, 2, 3, 65535, 65536, 4294967295u64, 2147483648][r.below(8) as usize]
            ),
        };
    }
    let a = gen_u32(r, depth - 1);
    match r.below(6) {
        0 => format!("({a} + {})", gen_u32(r, depth - 1)),
        1 => format!("({a} - {})", gen_u32(r, depth - 1)),
        2 => format!("({a} * {})", gen_u32(r, depth - 1)),
        3 => format!("({a} / {})", [1, 2, 3, 65536, 4294967295u64][r.below(5) as usize]),
        4 => format!("({a} % {})", [1, 2, 3, 65536, 4294967295u64][r.below(5) as usize]),
        _ => format!("({a} & {})", [1, 255, 65535][r.below(3) as usize]),
    }
}

/// The same over loop counters, a `let` chain and `u32` operands.
#[test]
#[ignore = "prerelease"]
fn fuzz_admitted_loop_and_unsigned_expressions_never_trap() {
    let mut r = Rng(0xD1B5_4A32_D192_ED03);
    let ranges = [
        (0, 10),
        (-10, 10),
        (0, 7000),
        (-700, 700),
        (0, 300),
        (-300, 0),
        (5, 5),
        (10, 0),
        (-46341, -46338),
    ];
    let edges = [0i32, 1, -1, 5, 100, i32::MAX, i32::MIN];
    let (mut admitted, mut total) = (0, 0);
    for _ in 0..1500 {
        let (s, e) = ranges[r.below(9) as usize];
        let e2 = ranges[r.below(9) as usize].1;
        let body = gen_expr(&mut r, 3)
            .replace("ka", "i")
            .replace("kb", "j")
            .replace("kc", "w")
            .replace("int(fc)", "5");
        let ubody = gen_u32(&mut r, 3);
        let h = format!(
            "fn f(n: int, x: f32) -> int {{\n  var acc = 0\n  let j = {e2} - 5\n  let w = j * 3\n  for i in {s}..<{e} {{\n    let t = {body}\n    acc = acc +% t\n  }}\n  return acc\n}}\nfn g(u: u32, n: int) -> u32 {{\n  let v = u32(n & 255)\n  return {ubody}\n}}\n"
        );
        total += 1;
        let o = probe(&h, "f32(f(3, uv.x)) + f32(g(u32(3), 4))");
        if total == 1 {
            println!("{}\n{}", h, describe(&o));
        }
        let Out::Lowered(rig) = o else { continue };
        admitted += 1;
        for &n in &edges {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| rig.agree("f", &[V::I(n), V::F(0.5)])));
            assert!(res.is_ok(), "f admitted but traps or disagrees:\n{h}");
            for &u in &[0u32, 1, 7, 65535, 0x8000_0000, u32::MAX] {
                let res =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| rig.agree("g", &[V::U(u), V::I(n)])));
                assert!(res.is_ok(), "g admitted but traps or disagrees at u={u} n={n}:\n{h}");
            }
        }
    }
    println!("fuzz2: {admitted} of {total} admitted");
}

#[test]
fn probe_index() {
    let c3 = "c(vec3f(1.0, 2.0, 3.0))";
    must_not_lower("fn c(v: vec3f) -> f32 { return v[3] }", c3);
    must_not_lower("fn c(v: vec3f) -> f32 { return v[-1] }", c3);
    must_not_lower("fn c(v: vec2f) -> f32 { return v[2] }", "c(vec2f(1.0, 2.0))");
}
