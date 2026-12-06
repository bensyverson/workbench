// Slice 2's forms through the real wasm: maps and sets (past the index threshold, with float, record
// and list keys), recursive unions and records, equality and string order, `contains`/`indexOf`,
// `Bytes`, and the list changes. Each program must run compiled (not fall back to the IR
// interpreter) and agree with bench-eval on the value, the trap and the counts at the budget and
// with steps and depth each cut one short, which `ask` checks.
import assert from "node:assert/strict";
import test from "node:test";
import { ask, load } from "./harness.mjs";

const PROGRAMS = {
  map: 'fn main() -> int { var m: [int: int] = []\nfor i in 0 ..< 200 { m[i * 7] = i }\nfor i in 0 ..< 60 { if i % 3 == 0 { m.remove(i * 7) } }\nvar s = 0\nfor i in 0 ..< 200 { s += m[i * 7] ?? 0 }\nreturn s + m.count }',
  mapOfStrings: 'fn main() -> ([String], int) { var m: [String: [int]] = []\nfor i in 0 ..< 30 { m["k{i % 11}", default: []].push(i) }\nm.remove("k3")\nreturn (m.keys, m["k4"]?.count ?? -1) }',
  floatKeys: "fn main() -> (int, int?, int?) { var m: [f64: int] = []\nfor i in 0 ..< 30 { m[f64(i)] = i }\nm[nan] = 1\nm[nan] = 2\nm[-0.0] = 3\nm[0.0] = 4\nreturn (m.count, m[nan], m[0.0]) }",
  recordKeys: 'record K { name: String, n: int }\nfn main() -> (int, int?) { var m: [K: int] = []\nfor i in 0 ..< 40 { m[K(name: "n{i % 9}", n: i % 4)] = i }\nreturn (m.count, m[K(name: "n1", n: 1)]) }',
  sets: "fn main() -> (int, bool, [int]) { var s = Set<int>()\nfor i in 0 ..< 100 { s.insert(i % 37) }\ns.remove(5)\nreturn (s.count, s.contains(6), Set([3, 1, 3, 2]).items) }",
  mapEquality: 'fn main() -> (bool, bool) { let a: [String: [f64]] = ["a": [nan], "b": [1.0]]\nlet b: [String: [f64]] = ["b": [1.0], "a": [nan]]\nreturn (a == b, Set([1, 2]) == Set([2, 1])) }',
  recursive:
    "union L { nil, cons(h: int, t: L) }\nfn build(n: int) -> L { var l: L = .nil\nfor i in 0 ..< n { l = .cons(h: i, t: l) }\nreturn l }\nfn sum(l: L) -> int { var s = 0\nvar cur = l\nwhile true { match cur {\n.nil => { return s }\n.cons(h, t) => { s += h\ncur = t }\n} }\nreturn -1 }\nfn main() -> (int, bool) { return (sum(build(500)), build(50) == build(50)) }",
  recursiveRecord:
    "record N { v: int, next: N? }\nfn main() -> (N, N) { let a = N(v: 1, next: N(v: 2, next: none))\nvar b = a\nif b.next != none { b.next.v = 7 }\nreturn (a, b) }",
  equality:
    'fn main() -> (bool, bool, bool, bool) { return ([[1], [2, 3]] == [[1], [2, 3]], "ab" < "abc", "é" > "z", ["a", "b"].contains("b")) }',
  find: "fn main() -> (bool, int?, int?) { let xs = [[nan], [0.0], [nan]]\nreturn (xs.contains([-0.0]), xs.indexOf([nan]), xs.lastIndexOf([nan])) }",
  bytes: "fn main() -> (int, u8, bool) { let b = Bytes([1, 2, 3]) + Bytes([4])\nvar s = 0\nfor x in b { s += int(x) }\nreturn (s, b[3], b == Bytes([1, 2, 3, 4])) }",
  listChanges:
    'fn main() -> ([String], String) { var xs = ["a", "bb", "ccc", "dddd"]\nlet f = xs.removeFirst()\nxs.swapAt(0, 2)\nxs.truncate(2)\nreturn (xs, f + xs.removeLast()) }',
  trapInMap: 'fn main() -> int { var m: [int: [int]] = []\nm[1] = [1, 2]\nlet i = 5\nreturn m[1, default: []][i] }',
  matchOnString:
    'fn f(s: String) -> int { return match s {\n"a" => 1\n"b", "c" => 2\n_ => 3\n} }\nfn main() -> int { return f("a") * 100 + f("c") * 10 + f("zz") }',
};

test("slice 2's forms run compiled through the real wasm and agree with bench-eval", () => {
  const core = load();
  for (const [name, body] of Object.entries(PROGRAMS)) {
    const got = ask(core, { src: `bench 1\n${body}\n`, entry: "main" });
    assert.ok(got.startsWith("ok compiled"), `${name}: ${got}`);
  }
});
