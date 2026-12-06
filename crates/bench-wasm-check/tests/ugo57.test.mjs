// The bridge's string reuse through the real wasm (UGO1tU): a call's strings come from a pool the
// bridge keeps, and a constant string argument is read once and remembered by its address in the
// module's image. Successive calls of one cached module, with constants and with arguments that
// change, short strings and strings past what either keeps, must agree with bench-eval every call.
import assert from "node:assert/strict";
import test from "node:test";
import { ask, load } from "./harness.mjs";

const LONG = "x".repeat(5000);
const SRC = [
  "bench 1",
  'fn const2(n: int) -> int { var c = 0\nvar i = 0\nwhile i < n { if "_ab".startsWith("_") { c += 1 }\nif "_ab".startsWith("b") { c += 100 }\ni += 1 }\nreturn c }',
  "fn dyn(s: String, p: String) -> bool { return s.startsWith(p) }",
  'fn mixed(s: String) -> String { return s.replace("a", "<a>").replace("b", s) }',
  'fn both(s: String, n: int) -> String { var out = ""\nvar i = 0\nwhile i < n { out = s.replace("l", "L") + "|" + "hello".replace("l", s)\ni += 1 }\nreturn out }',
  "fn count(s: String) -> int { return s.units.count + s.replace(\"x\", \"yy\").units.count }",
  "",
].join("\n");

test("bridged strings agree on every call of a cached module, pooled or remembered", () => {
  const core = load();
  const run = (entry, args) => ask(core, { src: SRC, entry, args, steps: 10000000, depth: 60, cells: 10000000 });
  const strings = ["", "a", "ab", "_ab", "hello", "héllo wörld", "aabbaabb", LONG];
  for (let round = 0; round < 3; round++) {
    for (const n of [0, 1, 5]) {
      const got = run("const2", [n]);
      assert.ok(got.startsWith("ok compiled"), `round ${round} const2(${n}): ${got}`);
    }
    for (const s of strings) {
      for (const p of ["", "_", "a", "hé", s]) {
        const got = run("dyn", [s, p]);
        assert.ok(got.startsWith("ok compiled"), `round ${round} dyn(${s.slice(0, 8)}, ${p}): ${got}`);
      }
      for (const entry of ["mixed", "count"]) {
        const got = run(entry, [s]);
        assert.ok(got.startsWith("ok compiled"), `round ${round} ${entry}(${s.slice(0, 8)}): ${got}`);
      }
      const got = run("both", [s, 3]);
      assert.ok(got.startsWith("ok compiled"), `round ${round} both(${s.slice(0, 8)}): ${got}`);
    }
  }
});
