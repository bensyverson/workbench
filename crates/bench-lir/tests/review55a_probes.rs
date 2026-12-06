//! Probes from review 55a of commit d2386bed (live params): each program runs in bench-eval, the IR
//! interpreter and the LIR engine through a script of set_param calls and runs; a refused lowering
//! is listed, never counted as agreeing.

#[path = "../../bench-ir/tests/live_params_common/mod.rs"]
mod live_params_common;
use bench_lir::lower::LirEngine;
use bench_rt::{Budget, Engine, Val};
use live_params_common::*;

const HEAD: &str = "bench 1
let boost = param(10, in: 0...100)
let gain = param(0.5, in: 0.0...1.0)
record Inner { speed: Param<int> }
record Mid { inner: Inner, g: Param<f64> }
record Outer { mid: Mid, n: int = 3 }
record Box2 { a: Param<int>, b: int }
let cfgs: [Inner] = [Inner(speed: boost), Inner(speed: boost)]
let dbl: f64 = gain.value * 2.0
fn mkOuter() -> Outer { return Outer(mid: Mid(inner: Inner(speed: boost), g: gain)) }
let c2: Outer = mkOuter()
let d2: int = boost.value + c2.mid.inner.speed.value
let c3: [Inner] = [1, 2].map((x) => Inner(speed: boost))
let c4: Param<int> = boost
";

fn all_engines<'a>(
    c: &'a bench_check::Checked,
    ir: &'a bench_ir::Program,
    entry: &str,
) -> Result<
    (
        bench_eval::Program<'a>,
        bench_ir::interp::Interp<'a>,
        Option<LirEngine<'a>>,
    ),
    String,
> {
    let tree = bench_eval::Program::new(c, Budget::default()).map_err(|e| format!("{e:?}"))?;
    let it = bench_ir::interp::Interp::new(ir).unwrap().with_checked(c);
    let lir = LirEngine::new(ir, &[entry]).ok().map(|l| l.with_checked(c));
    Ok((tree, it, lir))
}

fn setp(c: &bench_check::Checked, e: &mut dyn Engine, name: &str, nth: usize, v: Val) -> bool {
    e.set_param(pid(c, name), param_record(c, nth, v))
}

type Step = (&'static str, f64);

/// Runs `entry` after each step of the script (a set of boost (int) or gain (f64), or a bare run).
fn script(src: &str, entry: &str, steps: &[Step]) -> Vec<String> {
    let c = bench_check::check_source(&format!("{HEAD}{src}"));
    if !c.ok() {
        panic!(
            "probe does not check: {:?}",
            c.diagnostics
                .iter()
                .map(|d| d.diagnostic.message.clone())
                .collect::<Vec<_>>()
        );
    }
    let ir = bench_ir::lower(&c, &[entry]).unwrap();
    let (mut tree, mut it, mut lir) = match all_engines(&c, &ir, entry) {
        Ok(x) => x,
        Err(e) => return vec![e],
    };
    let mut out = Vec::new();
    for (what, x) in steps {
        let mut seen = Vec::new();
        let mut engines: Vec<&mut dyn Engine> = vec![&mut tree, &mut it];
        if let Some(l) = lir.as_mut() {
            engines.push(l);
        }
        let lir_present = engines.len() == 3;
        for e in engines {
            match *what {
                "boost" => assert!(setp(&c, e, "boost", 0, Val::Int(*x as i64))),
                "gain" => assert!(setp(&c, e, "gain", 1, Val::F64(*x))),
                _ => {}
            }
            seen.push(run(e, entry, Vec::new()));
        }
        if seen[0] != seen[1] || (lir_present && seen[0] != seen[2]) {
            out.push(format!(
                "DIFF after {what} {x}:\n eval {}\n ir   {}\n lir  {}",
                seen[0],
                seen[1],
                seen.get(2).map_or("-", |s| s.as_str())
            ));
        } else {
            out.push(format!(
                "agree{} {what} {x}: {}",
                if lir_present { "" } else { "(no lir)" },
                seen[0]
            ));
        }
    }
    if let Some(l) = lir.as_ref() {
        assert_eq!(l.live_blocks(), Some(0), "the LIR run leaks a heap block");
    }
    out
}

const S: &[Step] = &[
    ("run", 0.0),
    ("boost", 20.0),
    ("run", 0.0),
    ("gain", 0.75),
    ("boost", 33.0),
    ("run", 0.0),
];

fn probe(name: &str, src: &str, entry: &str) {
    let r = script(src, entry, S);
    let bad = r.iter().any(|l| l.starts_with("DIFF"));
    assert!(!bad, "{name}:\n{}", r.join("\n"));
}

#[test]
fn probes() {
    probe(
        "nested",
        "fn t() -> int { let o = mkOuter()\n return o.mid.inner.speed.value + o.n }",
        "t",
    );
    probe(
        "nestedf",
        "fn t() -> f64 { let o = mkOuter()\n return o.mid.g.value }",
        "t",
    );
    probe(
        "nestedwrite",
        "fn t() -> int { var o = mkOuter()\n o.mid.inner.speed.value = 5\n return o.mid.inner.speed.value }",
        "t",
    );
    probe(
        "nestedwritef",
        "fn t() -> f64 { var o = mkOuter()\n o.mid.g.value += 0.25\n return o.mid.g.value }",
        "t",
    );
    probe("retouter", "fn t() -> Outer { return mkOuter() }", "t");
    probe(
        "lst",
        "fn lst() -> [Inner] { return [Inner(speed: boost), Inner(speed: boost)] }\nfn t() -> int { var s = 0\n for c in lst() { s += c.speed.value }\n return s }",
        "t",
    );
    probe(
        "lstret",
        "fn t() -> [Inner] { return [Inner(speed: boost), Inner(speed: boost)] }",
        "t",
    );
    probe(
        "lwrite",
        "fn t() -> int { var xs = [Inner(speed: boost), Inner(speed: boost)]\n xs[0].speed.value = 1\n return xs[0].speed.value * 1000 + xs[1].speed.value }",
        "t",
    );
    probe(
        "cow",
        "fn t() -> int { let a = Inner(speed: boost)\n var b = a\n b.speed.value = 7\n return a.speed.value * 100 + b.speed.value }",
        "t",
    );
    probe(
        "cowlist",
        "fn t() -> int { let a = [Inner(speed: boost)]\n var b = a\n b[0].speed.value = 7\n return a[0].speed.value * 100 + b[0].speed.value }",
        "t",
    );
    probe(
        "constlist",
        "fn t() -> int { return cfgs[0].speed.value + cfgs[1].speed.value }",
        "t",
    );
    probe("constlistret", "fn t() -> [Inner] { return cfgs }", "t");
    probe(
        "constlistcopy",
        "fn t() -> int { var c = cfgs\n c[0].speed.value = 1\n return cfgs[0].speed.value * 100 + c[0].speed.value }",
        "t",
    );
    probe("dbl", "fn t() -> f64 { return dbl }", "t");
    probe(
        "fnarg",
        "fn rd(p: Param<int>) -> int { return p.value }\nfn t() -> int { return rd(boost) }",
        "t",
    );
    probe(
        "fnret",
        "fn id(p: Param<int>) -> Param<int> { return p }\nfn t() -> int { return id(boost).value }",
        "t",
    );
    probe(
        "fnretshow",
        "fn id(p: Param<int>) -> Param<int> { return p }\nfn t() -> Param<int> { return id(boost) }",
        "t",
    );
    probe(
        "tuple",
        "fn t() -> int { let x = (boost, 2)\n return x.0.value + x.1 }",
        "t",
    );
    probe(
        "opt",
        "fn t() -> int { let o: Inner? = Inner(speed: boost)\n if o != none { return o.speed.value }\n return -1 }",
        "t",
    );
    probe(
        "optfield",
        "record W { p: Param<int>? }\nfn t() -> int { let w = W(p: boost)\n if w.p != none { return w.p.value }\n return -1 }",
        "t",
    );
    probe(
        "box2",
        "fn t() -> int { let b = Box2(a: boost, b: 4)\n let c = b\n return c.a.value + c.b }",
        "t",
    );
    probe(
        "liststate",
        "fn t() -> int { var xs: [Inner] = []\n for i in 0 ..< 3 { xs.push(Inner(speed: boost)) }\n xs[1].speed.value = 9\n var s = 0\n for x in xs { s += x.speed.value }\n return s }",
        "t",
    );
    probe(
        "listeq",
        "fn t() -> bool { let a = [Inner(speed: boost)]\n let b = [Inner(speed: boost)]\n return a == b }",
        "t",
    );
    probe(
        "listeqmix",
        "fn t() -> bool { let a = [Inner(speed: boost)]\n var b = [Inner(speed: boost)]\n b[0].speed.value = 10\n return a == b }",
        "t",
    );
    probe(
        "recseq",
        "fn t() -> bool { let a = Inner(speed: boost)\n var b = a\n b.speed.value = 10\n return a == b }",
        "t",
    );
    probe(
        "mapfn",
        "fn t() -> int { let xs = [1, 2].map((x) => x + boost.value)\n return xs[0] * 1000 + xs[1] }",
        "t",
    );
    probe(
        "mapcap",
        "fn t() -> int { let c = Inner(speed: boost)\n let xs = [1, 2].map((x) => x + c.speed.value)\n return xs[0] * 1000 + xs[1] }",
        "t",
    );
    probe(
        "mapparam",
        "fn t() -> [Inner] { return [1, 2].map((x) => Inner(speed: boost)) }",
        "t",
    );
    probe(
        "union",
        "union U { a(i: Inner), b(n: int) }\nfn t() -> int { let u: U = .a(i: Inner(speed: boost))\n return match u {\n.a(i) => i.speed.value\n.b(n) => n\n} }",
        "t",
    );
    probe(
        "unionret",
        "union U { a(i: Inner), b(n: int) }\nfn t() -> [U] { return [.a(i: Inner(speed: boost)), .b(n: 2)] }",
        "t",
    );
    probe(
        "inout",
        "fn bump(c: inout Inner) { c.speed.value += 1 }\nfn t() -> int { var c = Inner(speed: boost)\n bump(&c)\n return c.speed.value }",
        "t",
    );
    probe(
        "inoutread",
        "fn rd(c: inout Inner) -> int { return c.speed.value }\nfn t() -> int { var c = Inner(speed: boost)\n return rd(&c) }",
        "t",
    );
    probe(
        "inoutlist",
        "fn bump(xs: inout [Inner]) { xs[1].speed.value = 77 }\nfn t() -> int { var xs = [Inner(speed: boost), Inner(speed: boost)]\n bump(&xs)\n return xs[0].speed.value * 1000 + xs[1].speed.value }",
        "t",
    );
    probe(
        "tupret",
        "fn t() -> (Inner, int) { return (Inner(speed: boost), 1) }",
        "t",
    );
    probe("paramtop", "fn t() -> Param<int> { return boost }", "t");
    probe("paramtopf", "fn t() -> Param<f64> { return gain }", "t");
    probe("listparam", "fn t() -> [Param<int>] { return [boost, boost] }", "t");
    probe(
        "listparamval",
        "fn t() -> int { let xs = [boost, boost]\n var s = 0\n for p in xs { s += p.value }\n return s }",
        "t",
    );
    probe(
        "push",
        "fn t() -> int { var xs: [Param<int>] = []\n xs.push(boost)\n xs.push(boost)\n return xs[0].value + xs[1].value }",
        "t",
    );
    probe(
        "pushrec",
        "fn t() -> int { var xs: [Inner] = [Inner(speed: boost)]\n var y = xs[0]\n y.speed.value = 3\n xs.push(y)\n xs.push(Inner(speed: boost))\n return xs[0].speed.value * 10000 + xs[1].speed.value * 100 + xs[2].speed.value }",
        "t",
    );
    probe(
        "compound",
        "fn t() -> int { var c = Box2(a: boost, b: 1)\n c.a.value *= 2\n return c.a.value }",
        "t",
    );
    probe(
        "whileread",
        "fn t() -> int { var c = Inner(speed: boost)\n var i = 0\n var s = 0\n while i < 3 { s += c.speed.value\n i += 1 }\n return s }",
        "t",
    );
    probe(
        "overwrite",
        "fn t() -> int { var c = Inner(speed: boost)\n c.speed.value = 4\n c = Inner(speed: boost)\n return c.speed.value }",
        "t",
    );
    probe(
        "overwritelist",
        "fn t() -> int { var xs = [Inner(speed: boost)]\n xs[0].speed.value = 4\n xs[0] = Inner(speed: boost)\n return xs[0].speed.value }",
        "t",
    );
    probe(
        "swapparam",
        "fn t() -> int { var c = Box2(a: boost, b: 1)\n c.a = boost\n return c.a.value }",
        "t",
    );
    probe(
        "wholewrite",
        "fn t() -> int { var c = Box2(a: boost, b: 1)\n c.a.value = 5\n c.a = boost\n return c.a.value }",
        "t",
    );
    probe(
        "recwithlisteq",
        "record H { xs: [Inner] }\nfn t() -> bool { let a = H(xs: [Inner(speed: boost)])\n var b = H(xs: [Inner(speed: boost)])\n b.xs[0].speed.value = 10\n return a == b }",
        "t",
    );
    probe(
        "optlisteq",
        "record H { xs: [Inner] }\nfn t() -> bool { let a: H? = H(xs: [Inner(speed: boost)])\n var b = H(xs: [Inner(speed: boost)])\n b.xs[0].speed.value = 10\n return a == b }",
        "t",
    );
    probe(
        "mapkey",
        "fn t() -> int { var b = Box2(a: boost, b: 1)\n let m: [Box2: int] = [b: 5]\n b.a.value = 10\n return m[b] ?? 0 }",
        "t",
    );
    probe(
        "mapkeyref",
        "fn t() -> int { let b = Box2(a: boost, b: 1)\n let m: [Box2: int] = [b: 5]\n var c = Box2(a: boost, b: 1)\n c.a.value = 10\n return (m[b] ?? 0) * 10 + (m[c] ?? 0) }",
        "t",
    );
    probe(
        "tupeq",
        "fn t() -> bool { let a = (Inner(speed: boost), 1)\n var b = (Inner(speed: boost), 1)\n b.0.speed.value = 10\n return a == b }",
        "t",
    );
    probe(
        "min",
        "fn t() -> int { let a = [Box2(a: boost, b: 3)]\n return a.count }",
        "t",
    );
    probe("c2ret", "fn t() -> Outer { return c2 }", "t");
    probe("c2val", "fn t() -> int { return c2.mid.inner.speed.value }", "t");
    probe("d2", "fn t() -> int { return d2 }", "t");
    probe("c3ret", "fn t() -> [Inner] { return c3 }", "t");
    probe("c3val", "fn t() -> int { return c3[1].speed.value }", "t");
    probe("c4ret", "fn t() -> Param<int> { return c4 }", "t");
    probe("c4val", "fn t() -> int { return c4.value }", "t");
    probe(
        "c2write",
        "fn t() -> int { var o = c2\n o.mid.inner.speed.value = 1\n return o.mid.inner.speed.value * 100 + c2.mid.inner.speed.value }",
        "t",
    );
    probe(
        "withrec",
        "fn t() -> int { let c = Box2(a: boost, b: 1)\n let d = c.with(b: 2)\n return d.a.value * 10 + d.b }",
        "t",
    );
    probe(
        "withrecret",
        "fn t() -> Box2 { let c = Box2(a: boost, b: 1)\n return c.with(b: 2) }",
        "t",
    );
    probe("interp", "fn t() -> String { return \"{boost.value}\" }", "t");
}

/// A value `set_param` cannot hold in the param's own form is refused by every engine alike, so
/// none reads what another truncates or mistypes.
#[test]
fn a_param_value_out_of_its_form_is_refused_by_every_engine() {
    let c = checked(&format!("{HEAD}fn t() -> int {{ return boost.value }}\n"));
    let ir = bench_ir::lower(&c, &["t"]).unwrap();
    let mut tree = bench_eval::Program::new(&c, Budget::default()).unwrap();
    let mut it = bench_ir::interp::Interp::new(&ir).unwrap().with_checked(&c);
    let mut lir = LirEngine::new(&ir, &["t"]).unwrap().with_checked(&c);
    let engines: [&mut dyn Engine; 3] = [&mut tree, &mut it, &mut lir];
    let names = ["eval", "ir", "lir"];
    for (e, n) in engines.into_iter().zip(names) {
        assert!(
            !setp(&c, e, "boost", 0, Val::Int(5_000_000_000)),
            "{n}: an int past i32"
        );
        assert!(
            !setp(&c, e, "boost", 0, Val::Int(-2_147_483_649)),
            "{n}: an int below i32"
        );
        assert!(!setp(&c, e, "gain", 1, Val::Int(1)), "{n}: an int in an f64 param");
        assert!(!setp(&c, e, "boost", 0, Val::F64(1.5)), "{n}: an f64 in an int param");
        assert!(setp(&c, e, "boost", 0, Val::Int(2_147_483_647)), "{n}: the largest i32");
        assert!(
            setp(&c, e, "boost", 0, Val::Int(-2_147_483_648)),
            "{n}: the smallest i32"
        );
        assert!(setp(&c, e, "gain", 1, Val::F64(-0.0)), "{n}: an f64");
    }
}
