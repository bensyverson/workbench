// Review 55a (rev55a) probes: the programs of crates/bench-lir/tests/it/review55a_probes.rs on the
// compiled engine, through a script of param sets and bare calls on one cached module. Each must
// agree with bench-eval and run compiled, except the ones that hold `==` on a Param or a list of
// one, which fall back to the IR interpreter by design (and must still agree). `interp` (a string
// made by `show`) fell back too until the primitive bridge (leaf LAGjfu) compiled `show`.
import assert from "node:assert/strict";
import test from "node:test";
import { ask, load } from "../harness.mjs";

const HEAD = "bench 1\nlet boost = param(10, in: 0...100)\nlet gain = param(0.5, in: 0.0...1.0)\nrecord Inner { speed: Param<int> }\nrecord Mid { inner: Inner, g: Param<f64> }\nrecord Outer { mid: Mid, n: int = 3 }\nrecord Box2 { a: Param<int>, b: int }\nlet cfgs: [Inner] = [Inner(speed: boost), Inner(speed: boost)]\nlet dbl: f64 = gain.value * 2.0\nfn mkOuter() -> Outer { return Outer(mid: Mid(inner: Inner(speed: boost), g: gain)) }\nlet c4: Param<int> = boost\n";
const PROGRAMS = [["nested", "fn t() -> int { let o = mkOuter()\n return o.mid.inner.speed.value + o.n }"], ["nestedf", "fn t() -> f64 { let o = mkOuter()\n return o.mid.g.value }"], ["nestedwrite", "fn t() -> int { var o = mkOuter()\n o.n = 5\n return o.mid.inner.speed.value + o.n }"], ["nestedwritef", "fn t() -> f64 { var o = mkOuter()\n o.mid.g = gain\n return o.mid.g.value }"], ["retouter", "fn t() -> Outer { return mkOuter() }"], ["lst", "fn lst() -> [Inner] { return [Inner(speed: boost), Inner(speed: boost)] }\nfn t() -> int { var s = 0\n for c in lst() { s += c.speed.value }\n return s }"], ["lstret", "fn t() -> [Inner] { return [Inner(speed: boost), Inner(speed: boost)] }"], ["lwrite", "fn t() -> int { var xs = [Inner(speed: boost), Inner(speed: boost)]\n xs[0].speed = boost\n return xs[0].speed.value * 1000 + xs[1].speed.value }"], ["cow", "fn t() -> int { let a = Inner(speed: boost)\n var b = a\n b.speed = boost\n return a.speed.value * 100 + b.speed.value }"], ["cowlist", "fn t() -> int { let a = [Inner(speed: boost)]\n var b = a\n b[0].speed = boost\n return a[0].speed.value * 100 + b[0].speed.value }"], ["constlist", "fn t() -> int { return cfgs[0].speed.value + cfgs[1].speed.value }"], ["constlistret", "fn t() -> [Inner] { return cfgs }"], ["constlistcopy", "fn t() -> int { var c = cfgs\n c[0].speed = boost\n return cfgs[0].speed.value * 100 + c[0].speed.value }"], ["dbl", "fn t() -> f64 { return dbl }"], ["fnarg", "fn rd(p: Param<int>) -> int { return p.value }\nfn t() -> int { return rd(boost) }"], ["fnret", "fn id(p: Param<int>) -> Param<int> { return p }\nfn t() -> int { return id(boost).value }"], ["fnretshow", "fn id(p: Param<int>) -> Param<int> { return p }\nfn t() -> Param<int> { return id(boost) }"], ["tuple", "fn t() -> int { let x = (boost, 2)\n return x.0.value + x.1 }"], ["opt", "fn t() -> int { let o: Inner? = Inner(speed: boost)\n if o != none { return o.speed.value }\n return -1 }"], ["optfield", "record W { p: Param<int>? }\nfn t() -> int { let w = W(p: boost)\n if w.p != none { return w.p.value }\n return -1 }"], ["box2", "fn t() -> int { let b = Box2(a: boost, b: 4)\n let c = b\n return c.a.value + c.b }"], ["liststate", "fn t() -> int { var xs: [Inner] = []\n for i in 0 ..< 3 { xs.push(Inner(speed: boost)) }\n xs[1].speed = boost\n var s = 0\n for x in xs { s += x.speed.value }\n return s }"], ["listeq", "fn t() -> bool { let a = [Inner(speed: boost)]\n let b = [Inner(speed: boost)]\n return a == b }"], ["listeqmix", "fn t() -> bool { let a = [Inner(speed: boost)]\n var b = [Inner(speed: boost)]\n b[0].speed = boost\n return a == b }"], ["recseq", "fn t() -> bool { let a = Inner(speed: boost)\n var b = a\n b.speed = boost\n return a == b }"], ["mapfn", "fn t() -> int { let xs = [1, 2].map((x) => x + boost.value)\n return xs[0] * 1000 + xs[1] }"], ["mapcap", "fn t() -> int { let c = Inner(speed: boost)\n let xs = [1, 2].map((x) => x + c.speed.value)\n return xs[0] * 1000 + xs[1] }"], ["mapparam", "fn t() -> [Inner] { return [1, 2].map((x) => Inner(speed: boost)) }"], ["union", "union U { a(i: Inner), b(n: int) }\nfn t() -> int { let u: U = .a(i: Inner(speed: boost))\n return match u {\n.a(i) => i.speed.value\n.b(n) => n\n} }"], ["unionret", "union U { a(i: Inner), b(n: int) }\nfn t() -> [U] { return [.a(i: Inner(speed: boost)), .b(n: 2)] }"], ["inout", "fn bump(c: inout Inner) { c.speed = boost }\nfn t() -> int { var c = Inner(speed: boost)\n bump(&c)\n return c.speed.value }"], ["inoutread", "fn rd(c: inout Inner) -> int { return c.speed.value }\nfn t() -> int { var c = Inner(speed: boost)\n return rd(&c) }"], ["inoutlist", "fn bump(xs: inout [Inner]) { xs[1].speed = boost }\nfn t() -> int { var xs = [Inner(speed: boost), Inner(speed: boost)]\n bump(&xs)\n return xs[0].speed.value * 1000 + xs[1].speed.value }"], ["tupret", "fn t() -> (Inner, int) { return (Inner(speed: boost), 1) }"], ["paramtop", "fn t() -> Param<int> { return boost }"], ["paramtopf", "fn t() -> Param<f64> { return gain }"], ["listparam", "fn t() -> [Param<int>] { return [boost, boost] }"], ["listparamval", "fn t() -> int { let xs = [boost, boost]\n var s = 0\n for p in xs { s += p.value }\n return s }"], ["push", "fn t() -> int { var xs: [Param<int>] = []\n xs.push(boost)\n xs.push(boost)\n return xs[0].value + xs[1].value }"], ["pushrec", "fn t() -> int { var xs: [Inner] = [Inner(speed: boost)]\n var y = xs[0]\n y.speed = boost\n xs.push(y)\n xs.push(Inner(speed: boost))\n return xs[0].speed.value * 10000 + xs[1].speed.value * 100 + xs[2].speed.value }"], ["compound", "fn t() -> int { var c = Box2(a: boost, b: 1)\n c.b *= 2\n return c.a.value * 10 + c.b }"], ["whileread", "fn t() -> int { var c = Inner(speed: boost)\n var i = 0\n var s = 0\n while i < 3 { s += c.speed.value\n i += 1 }\n return s }"], ["overwrite", "fn t() -> int { var c = Inner(speed: boost)\n c.speed = boost\n c = Inner(speed: boost)\n return c.speed.value }"], ["overwritelist", "fn t() -> int { var xs = [Inner(speed: boost)]\n xs[0].speed = boost\n xs[0] = Inner(speed: boost)\n return xs[0].speed.value }"], ["swapparam", "fn t() -> int { var c = Box2(a: boost, b: 1)\n c.a = boost\n return c.a.value }"], ["wholewrite", "fn t() -> int { var c = Box2(a: boost, b: 1)\n c.b = 5\n c.a = boost\n return c.a.value }"], ["recwithlisteq", "record H { xs: [Inner] }\nfn t() -> bool { let a = H(xs: [Inner(speed: boost)])\n var b = H(xs: [Inner(speed: boost)])\n b.xs[0].speed = boost\n return a == b }"], ["optlisteq", "record H { xs: [Inner] }\nfn t() -> bool { let a: H? = H(xs: [Inner(speed: boost)])\n var b = H(xs: [Inner(speed: boost)])\n b.xs[0].speed = boost\n return a == b }"], ["mapkey", "fn t() -> int { var b = Box2(a: boost, b: 1)\n let m: [Box2: int] = [b: 5]\n b.b = 10\n return m[b] ?? 0 }"], ["mapkeyref", "fn t() -> int { let b = Box2(a: boost, b: 1)\n let m: [Box2: int] = [b: 5]\n var c = Box2(a: boost, b: 1)\n c.b = 10\n return (m[b] ?? 0) * 10 + (m[c] ?? 0) }"], ["tupeq", "fn t() -> bool { let a = (Inner(speed: boost), 1)\n var b = (Inner(speed: boost), 1)\n b.0.speed = boost\n return a == b }"], ["min", "fn t() -> int { let a = [Box2(a: boost, b: 3)]\n return a.count }"], ["c4ret", "fn t() -> Param<int> { return c4 }"], ["c4val", "fn t() -> int { return c4.value }"], ["withrec", "fn t() -> int { let c = Box2(a: boost, b: 1)\n let d = c.with(b: 2)\n return d.a.value * 10 + d.b }"], ["withrecret", "fn t() -> Box2 { let c = Box2(a: boost, b: 1)\n return c.with(b: 2) }"], ["interp", "fn t() -> String { return \"{boost.value}\" }"]];
const INTERPRETED = new Set(["listeq", "listeqmix", "recseq", "recwithlisteq", "optlisteq", "mapkey", "mapkeyref", "tupeq"]);
const SEQ = [[["boost", 20], ["gain", 0.75]], [], [["boost", 70]], [], [["gain", 0.125]], []];

test("review55a: every param probe agrees with bench-eval, compiled or by design interpreted", () => {
  const core = load();
  for (const [name, src] of PROGRAMS) {
    for (const params of SEQ) {
      const got = ask(core, { src: HEAD + src, entry: "t", params });
      const want = INTERPRETED.has(name) ? "ok interpreted: not compiled" : "ok compiled";
      assert.ok(got.startsWith(want), `${name} with ${JSON.stringify(params)}: ${got}`);
    }
  }
});

test("review55a: a param value an int cannot hold is refused, not truncated", () => {
  const core = load();
  const src = `bench 1
let boost = param(10, in: 0...100)
let gain = param(0.5, in: 0.0...1.0)
fn t() -> int { return boost.value }
fn tf() -> f64 { return gain.value }
fn mul() -> int { return boost.value * 3 }
`;
  for (const v of [5000000000, 2147483648]) {
    const got = ask(core, { src, entry: "t", params: [["boost", v]] });
    assert.match(got, /refuses param/, `${v}: ${got}`);
  }
  for (const [entry, params] of [
    ["t", [["boost", -5]]], ["t", [["boost", 2147483647]]], ["t", [["boost", -2147483648]]], ["mul", [["boost", 100]]],
    ["tf", [["gain", 1e308]]], ["tf", [["gain", -0]]], ["tf", [["gain", 5e-324]]],
  ]) {
    const got = ask(core, { src, entry, params });
    assert.ok(got.startsWith("ok compiled"), `${entry} ${JSON.stringify(params)}: ${got}`);
  }
});

// Since 883d5323 the cache keys on a program's shape, which leaves out a param's build-time value: the two programs
// share one module, and the hit rebases its param table and copies to each program's value (each value held to
// bench-eval by tests/shape_cache.test.mjs). This probe once held the opposite, when a shared module kept a stale slot.
test("review55a: programs that differ only in a param's starting value share one module", () => {
  const core = load();
  const src = `bench 1
let boost = param(10, in: 0...100)
fn t() -> int { return boost.value }
`;
  const a = ask(core, { src, entry: "t", params: [] });
  const b = ask(core, { src: src.replace("param(10,", "param(11,"), entry: "t", params: [] });
  assert.ok(a.startsWith("ok compiled") && b.startsWith("ok compiled"), `${a} / ${b}`);
  assert.equal(a, b, "one module (the shape cache's hit)");
});
