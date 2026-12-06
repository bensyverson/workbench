// Live params on the real compiled engine (`[param.id]`, leaf BBesb8): with `params` in the request,
// the check cdylib sets each top-level param on bench-eval and on the compiled engine, which writes
// the module's param table before each call; every read of a param (top-level, held in a constant,
// a local or a list, and through a place) must agree with bench-eval and run compiled.
// The same program is held to the IR interpreter and the LIR engine in
// crates/bench-lir/tests/it/lower_params.rs.
import assert from "node:assert/strict";
import test from "node:test";
import { ask, load } from "./harness.mjs";

const SRC = `bench 1
let boost = param(10, in: 0...100)
let gain = param(0.5, in: 0.0...1.0)
record Cfg { speed: Param<int>, k: int = 1 }
let cfg: Cfg = Cfg(speed: boost)
let start: int = boost.value + 1
fn top() -> int { return boost.value }
fn topf() -> f64 { return gain.value * 2.0 }
fn held() -> int { return cfg.speed.value }
fn local() -> int {
  let c = Cfg(speed: boost)
  return c.speed.value
}
fn hold() -> Cfg { return Cfg(speed: boost) }
fn read(c: Cfg) -> int { return c.speed.value }
fn built() -> int { return start }
fn listed() -> int {
  let xs = [boost, boost]
  return xs[1].value
}
fn mutated() -> int {
  let c = Cfg(speed: boost)
  var x = c.speed.value
  x += 1
  return x
}
`;

const ENTRIES = ["top", "topf", "held", "local", "hold", "built", "listed", "mutated"];
const SET = [["boost", 20], ["gain", 0.75]];

test("every read of a param agrees with bench-eval on the compiled engine, before and after a set", () => {
  const core = load();
  for (const entry of ENTRIES) {
    for (const params of [[], SET, [["boost", 70]]]) {
      const answer = ask(core, { src: SRC, entry, params });
      assert.ok(answer.startsWith("ok compiled"), `${entry} with ${JSON.stringify(params)}: ${answer}`);
    }
  }
});

test("a plain Param record passed in reads its own value on the compiled engine", () => {
  const core = load();
  const answer = ask(core, { src: SRC, entry: "read", args: [{ speed: { value: 33 }, k: 2 }], params: SET });
  assert.ok(answer.startsWith("ok compiled"), answer);
});

test("a param set after a call with another set reaches the same cached module", () => {
  const core = load();
  const first = ask(core, { src: SRC, entry: "top", params: SET, fresh: true });
  const back = ask(core, { src: SRC, entry: "top" });
  assert.ok(first.startsWith("ok compiled") && back.startsWith("ok compiled"), `${first} / ${back}`);
  assert.equal(core.counters.instantiate, 1, "one module served both calls");
});
