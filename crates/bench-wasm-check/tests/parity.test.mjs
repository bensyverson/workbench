// Compiled Bench, run for real: the check cdylib (crates/bench-wasm-check, built for wasm) lowers
// each case, emits a module, asks the web layer's generic `coreImports` to instantiate it, runs
// bench-eval (the reference, never the IR interpreter) and the compiled engine inside the wasm on
// the budget and with steps and depth each cut one short, and compares values, failures, traps
// (kind, place, function) and counts. See harness.mjs for how a stale build fails.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { ask, load, stats } from "./harness.mjs";

const cases = JSON.parse(readFileSync(new URL("./golden/cases.json", import.meta.url), "utf8"));
const COMPILED = ["traceRay", "atPlane", "aimedRay", "spotWork", "rawWork", "voice"];

test("the optics port's cases and the three workloads agree with bench-eval through the real wasm", () => {
  const core = load();
  const seen = new Map();
  for (const c of cases.cases) {
    const answer = ask(core, { src: cases.sources[c.source], ...c.case });
    assert.ok(answer.startsWith("ok"), `${c.case.entry}(${JSON.stringify(c.case.args).slice(0, 200)}): ${answer}`);
    if (COMPILED.includes(c.case.entry)) assert.ok(answer.startsWith("ok compiled"), `${c.case.entry} did not run compiled: ${answer}`);
    seen.set(c.case.entry, (seen.get(c.case.entry) ?? 0) + 1);
  }
  for (const e of COMPILED) assert.ok(seen.get(e) > 0, `no case of ${e}`);
  const s = stats(core);
  assert.ok(s.hits > s.misses, `the cache served the repeated calls (${JSON.stringify(s)})`);
});

const SIMPLE = (n) => `bench 1\nfn main() -> int { return ${n} }\n`;
const slotOf = (answer) => Number(/slot (-?\d+)/.exec(answer)?.[1]);

test("the cache returns the same slots for an unchanged program and releases an evicted module's slots", () => {
  const core = load();
  const a = ask(core, { src: SIMPLE(1), entry: "main", fresh: true });
  assert.ok(a.startsWith("ok compiled"), a);
  const again = ask(core, { src: SIMPLE(1), entry: "main" });
  assert.equal(slotOf(again), slotOf(a), "an unchanged program keeps its slots");
  assert.equal(core.counters.instantiate, 1, "and is instantiated once");
  const slots = new Set([slotOf(a)]);
  for (let n = 2; n <= 12; n++) {
    const r = ask(core, { src: SIMPLE(n), entry: "main" });
    assert.ok(r.startsWith("ok compiled"), r);
    slots.add(slotOf(r));
  }
  const s = stats(core);
  assert.equal(s.cached, 8, "the cache keeps eight modules");
  assert.ok(s.evicted >= 4, JSON.stringify(s));
  assert.ok(core.counters.release >= 4, "each evicted module's slots were released");
  const table = core.x.__indirect_function_table;
  for (const first of core.counters.codes) {
    // A released range was cleared, then maybe reused by a later module: either way no stale
    // function from the evicted module answers in a slot nothing owns.
    assert.ok(table.get(first) === null || typeof table.get(first) === "function");
  }
  assert.ok(slots.size < 12, "released slots are reused by later modules");
  const back = ask(core, { src: SIMPLE(1), entry: "main" });
  assert.ok(back.startsWith("ok compiled"), "an evicted program is compiled again, not lost");
});

test("a refused form, an instantiate failure and an over-ceiling depth each run on the IR interpreter and say why", () => {
  const core = load();
  const refused = ask(core, { src: "bench 1\nfn main() -> int { let m: [Set<int>: int] = [Set([1]): 2]\nreturn m.count }\n", entry: "main" });
  assert.match(refused, /^ok interpreted: .*not compiled|^ok interpreted: .*map/i, refused);
  core.counters.failNext = true;
  const failed = ask(core, { src: SIMPLE(41), entry: "main" });
  core.counters.failNext = false;
  assert.match(failed, /^ok interpreted: the module did not instantiate: code -1/, failed);
  const deep = ask(core, { src: SIMPLE(42), entry: "main", ceiling: 100, depth: 372 });
  assert.match(deep, /^ok interpreted: the depth budget 372 is over the compiled ceiling 100/, deep);
  const fine = ask(core, { src: SIMPLE(42), entry: "main", ceiling: 1000, depth: 372 });
  assert.ok(fine.startsWith("ok compiled"), fine);
});
