// What lowering accepts, the IR verifier accepts: a finished program's kernels verify without `partial`. Each case
// here once lowered clean and did not. The Environment is a surveyed telemetry log's, no founding workbench's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerProgram } from "../index.js";
import { run } from "../../interp/index.js";
import { emitKernel, emitHelpers, instantiate } from "../../emit/js/index.js";
import { verify } from "../../ir/verify.js";

/** @import { Type, Kernel } from "../../ir/ir.js" */
/** @import { Environment, SlotDecl } from "../environment.js" */

/** @param {Type[]} params @param {Type} returns @param {"cpu"} [tier] @returns {SlotDecl} */
const slot = (params, returns, tier) => ({ params, returns, space: "calc", forbid: [], ...(tier ? { tier } : {}) });

/** @type {Record<string, SlotDecl>} */
const SLOTS = {
  total: slot(["f64"], "f64", "cpu"),
  spread: slot(["f64"], { list: "f64", max: 8 }),
  nothing: slot(["f64"], "f64", "cpu"),
  count: slot(["f64"], "void"),
};

/** @type {Environment} */
const log = {
  name: "telemetry",
  objects: {
    Log: { label: "log", members: { stamp: { kind: "fn", params: [], returns: { list: "f64", max: 2 }, effects: ["emit stamp"] }, open: { kind: "fn", params: [], returns: { obj: "Tally" }, effects: ["emit open"] } } },
    Tally: { label: "tally", members: { seen: { kind: "value", t: "f64", bump: true } } },
  },
  queries: [],
  globals: { log: { obj: "Log" } },
  slot: ({ kind }) => (kind === "helper" ? { params: [], inferParams: true, returns: "infer", space: "calc", forbid: [] } : SLOTS[kind]),
};

/**
 * Lowers one slot's lambda with its helpers, asserting no diagnostics and that every kernel verifies as finished.
 * @param {string} kind @param {string} src @param {Record<string, string>} helpers
 */
function program(kind, src, helpers) {
  const p = lowerProgram(log, [{ src, slot: { id: `s.${kind}`, kind, on: "s" } }], Object.entries(helpers).map(([name, h]) => ({ name, kind: /** @type {const} */ ("fn"), src: h })));
  const all = [p.results[0], ...p.helpers.map((h) => h.result)];
  assert.deepEqual(all.flatMap((r) => r.diagnostics.map((d) => `${d.code} ${d.message}`)), []);
  const kernels = all.map((r) => /** @type {Kernel} */ (r.kernel));
  assert.deepEqual(kernels.flatMap((k) => verify(k, k.tier ? { tier: k.tier } : {}).map((d) => `${k.name}: ${d.code} ${d.path} ${d.message}`)), []);
  const [main, ...rest] = kernels;
  return {
    main,
    helpers: Object.fromEntries(p.helpers.map((h, i) => [h.name, rest[i]])),
    /** @param {unknown[]} inputs */
    both(inputs) {
      const env = { helpers: Object.fromEntries(p.helpers.map((h, i) => [h.name, rest[i]])), globals: { log: { stamp: () => [7] } } };
      const fromInterp = run(main, structuredClone(inputs), env);
      const emitted = emitHelpers(rest.map((k) => emitKernel(k)));
      assert.deepEqual(instantiate(emitKernel(main), { ...emitted, log: env.globals.log })(...structuredClone(inputs)), fromInterp, "emitted JS and the interpreter agree");
      return fromInterp;
    },
  };
}

test("a record with a pushed list, handed from one helper's result to another helper, keeps the list's item type", () => {
  // `read`'s parameter is first typed before the list's item is known; the record handed to it later must replace
  // that, not be rebuilt as it.
  const p = program("total", "(x) => read(make(x).trace) + read(make(x + 1).trace)", {
    make: "(x) => ({ found: true, trace: wrap(x) })",
    wrap: "(x) => { const pts = [[x, x]]; pts.push([x, 1]); return keep(pts); }",
    keep: "(pts) => ({ n: pts.length, pts: pts })",
    read: "(r) => r.n",
  });
  assert.equal(p.both([3]), 4);
});

test("a spread of a helper's or a method's result records the call's effect", () => {
  const p = program("spread", "(x) => [x, ...mk(x)]", { mk: "(x) => [x, x]" });
  assert.deepEqual(p.main.effects, ["call mk"]);
  assert.deepEqual(p.both([2]), [2, 2, 2]);
  const q = program("spread", "(x) => [...log.stamp(), x]", {});
  assert.deepEqual(q.main.effects, ["emit stamp"]);
});

test("an empty list written as an argument that nothing types is refused where it is written", () => {
  for (const [src, helpers] of /** @type {Array<[string, Record<string, string>]>} */ ([
    ["(x) => count([]) + x", { count: "(xs) => xs.length" }],
    ["(x) => count({ seen: [] }) + x", { count: "(r) => r.seen.length" }],
    ["(x) => walk(x, [])", { walk: "(n, xs) => { if (n < 1) return xs.length; return walk(n - 1, xs); }" }],
  ])) {
    const p = lowerProgram(log, [{ src, slot: { id: "s.nothing", kind: "nothing", on: "s" } }], Object.entries(helpers).map(([name, h]) => ({ name, kind: /** @type {const} */ ("fn"), src: h })));
    const r = p.results[0];
    assert.deepEqual(r.diagnostics.map((d) => d.code), ["L003"], src);
    assert.equal(r.diagnostics[0].range[0], src.indexOf("[]"), src);
    assert.equal(r.kernel, null, src);
  }
});

test("an empty list written as an argument takes the item type the helper pushes onto it", () => {
  const p = program("total", "(x) => fill([], x)", { fill: "(xs, x) => { xs.push(x); return xs.length; }" });
  assert.equal(p.both([2]), 1);
});

test("an empty list written as an argument still takes the item type of another call", () => {
  const p = program("total", "(x) => count([]) + count([x]) + x", { count: "(xs) => xs.length" });
  assert.equal(p.both([2]), 3);
});

test("a bump through a call's result records the call's effect", () => {
  const p = program("count", "(x) => { log.open().seen += x; }", {});
  assert.deepEqual(p.main.effects, ["emit open", "bump Tally.seen"]);
});
