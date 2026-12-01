// Probe 4 of project/2026-12-01-strings-design-draft.md, decided: comparing two strings is O(n) work the step budget
// does not see, so a CPU kernel's comparison of two plain strings is charged one extra step per 256 units of the shorter
// (rounded down), by the interpreter and by emitted JS alike. An enum or a literal compares in O(1) and is not charged;
// a Bench kernel counts nothing. Figures: scripts-less probe, 35 us per compare of two distinct equal 1 MB strings in V8.
import { test } from "node:test";
import assert from "node:assert/strict";
import { run } from "../../../interp/index.js";
import { emitKernel, instantiate, withBudget, usage } from "../index.js";
import { lowerText, errorsOf, kernelsOf } from "../../../define/test/text-layout.js";

/** @param {string} width */
function both(width) {
  const low = lowerText({ width });
  assert.deepEqual(errorsOf(low), []);
  const { kernel } = kernelsOf(low);
  const fn = instantiate(emitKernel(kernel), {});
  return {
    /** @param {any[]} args @param {number} [maxSteps] */
    interp: (args, maxSteps) => {
      const meter = { steps: 0, cells: 0 };
      const value = run(kernel, args, { helpers: {}, globals: {}, meter, ...(maxSteps ? { maxSteps } : {}) });
      return { value, steps: meter.steps };
    },
    /** @param {any[]} args @param {number} [steps] */
    js: (args, steps) => {
      const value = withBudget(steps ? { steps } : {}, () => fn(...args));
      return { value, steps: usage().steps };
    },
  };
}

/** @param {number} n */
const units = (n) => Array.from({ length: n }, (_, i) => 97 + (i % 26));
const loop = (/** @type {string} */ cmp) => `(s, adv) => { const a = fromUtf16Codes(adv, 0); const b = fromUtf16Codes(adv, 0, ${"adv.length"}); let n = 0; for (let i = 0; i < 10; i++) { if (${cmp}) n += 1; } return n; }`;

test("a comparison of two long strings costs a step per 256 units of the shorter, in both runners", () => {
  for (const op of ["===", "!==", "<", "<=", ">", ">="]) {
    const b = both(loop(`a ${op} b`));
    const want = { "===": 10, "!==": 0, "<": 0, "<=": 10, ">": 0, ">=": 10 }[/** @type {"==="} */ (op)];
    const a = b.interp(["", units(2560)]);
    assert.equal(a.value, want, op);
    assert.equal(a.steps, 1 + 10 + 10 * 10, `${op}: a call, ten passes, ten compares of 10 charges`);
    assert.deepEqual(b.js(["", units(2560)]), a, op);
  }
});

test("under 256 units a comparison is free; the shorter operand sets the charge", () => {
  const b = both(loop("a === b"));
  assert.equal(b.interp(["", units(255)]).steps, 11);
  assert.deepEqual(b.js(["", units(255)]), b.interp(["", units(255)]));
  const mixed = both("(s, adv) => { const a = fromUtf16Codes(adv, 0); const b = fromUtf16Codes(adv, 0, 600); let n = 0; for (let i = 0; i < 4; i++) { if (a === b) n += 1; } return n; }");
  const r = mixed.interp(["", units(5000)]);
  assert.equal(r.steps, 1 + 4 + 4 * 2, "min(5000, 600) / 256 = 2");
  assert.deepEqual(mixed.js(["", units(5000)]), r);
});

test("the charge ends a runaway comparison loop at the same node with kind steps", () => {
  const b = both("(s, adv) => { const a = fromUtf16Codes(adv, 0); const c = fromUtf16Codes(adv, 0); let n = 0; while (true) { if (a === c) n += 1; } return n; }");
  const trap = (/** @type {() => unknown} */ f) => { try { f(); } catch (e) { return /** @type {any} */ (e).trap; } return assert.fail("did not trap"); };
  const x = trap(() => b.interp(["", units(25_600)], 1000));
  assert.equal(x.kind, "steps");
  assert.deepEqual(trap(() => b.js(["", units(25_600)], 1000)), x);
  // 100 charges a compare: 1000 steps allow nine compares, so the trap is at the tenth, not after a thousand passes.
  const loose = both("(s, adv) => { const a = fromUtf16Codes(adv, 0); const c = fromUtf16Codes(adv, 0); let n = 0; while (n < 9) { if (a === c) n += 1; } return n; }");
  assert.equal(loose.interp(["", units(25_600)], 1000).value, 9);
  assert.equal(loose.interp(["", units(25_600)], 1000).steps, 1 + 9 + 9 * 100);
});

test("an enum or a literal compared with a string is O(1) and free", () => {
  const b = both("(s, adv) => { const a = fromUtf16Codes(adv, 0); let n = 0; for (let i = 0; i < 10; i++) { if (a === \"x\") n += 1; } return n; }");
  assert.equal(b.interp(["", units(2560)]).steps, 11);
  assert.deepEqual(b.js(["", units(2560)]), b.interp(["", units(2560)]));
});
