// The string comparison charge (string-compare-charge.test.js) also applies when an operand is optional: an `opt str`
// param, a narrowed local that keeps its opt type in the IR, an optional struct field. A null operand compares in O(1)
// and is free; both backends charge the same. A non-text Dialect, so the case is not DMG's or fields' vocabulary.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, lambda, exact, name, opt, struct } from "../../../define/index.js";
import { run } from "../../../interp/index.js";
import { emitKernel, instantiate, withBudget, usage } from "../index.js";

/** @param {any[]} params @param {string} src */
function both(params, src) {
  const d = defineDialect({ name: "t", numberType: "f64", text: () => "", spaces: { page: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } },
    slots: { s: { params, returns: "f64", space: "page", tier: "cpu" } } });
  const g = defineGrammar(d, { root: "doc", constructs: { doc: { opens: [name()], slots: { s: { kind: "decl", args: [lambda("s")], once: true } } } } });
  const low = g.lower({ name: "p", s: src, units: [] });
  assert.deepEqual(low.diagnostics.filter((x) => x.severity === "error").map((x) => `${x.code} ${x.message}`), []);
  const kernel = /** @type {any} */ (low.lambdas[0].result.kernel);
  const fn = instantiate(emitKernel(kernel), {});
  /** @param {any[]} args */
  return (args) => {
    const meter = { steps: 0, cells: 0 };
    const value = run(kernel, args, { helpers: {}, globals: {}, meter });
    const js = withBudget({}, () => fn(...args));
    assert.deepEqual({ value: js, steps: usage().steps }, { value, steps: meter.steps }, "the backends agree");
    return { value, steps: meter.steps };
  };
}

const big = "x".repeat(2560);
const loop = (/** @type {string} */ cmp) => `(a, b) => { let n = 0; for (let i = 0; i < 10; i++) { if (${cmp}) n += 1; } return n; }`;
const charged = 1 + 10 + 10 * 10;

test("an opt str param compared with a str is charged", () => {
  const f = both([opt("str"), "str"], loop("a === b"));
  assert.deepEqual(f([big, big]), { value: 10, steps: charged });
});

test("two opt str operands are charged", () => {
  const f = both([opt("str"), opt("str")], loop("a === b"));
  assert.deepEqual(f([big, big]), { value: 10, steps: charged });
});

test("a narrowed local that keeps its opt type is charged", () => {
  const f = both([opt("str"), "str"], "(a, b) => { let n = 0; for (let i = 0; i < 10; i++) { if (a != null) { if (a === b) n += 1; } } return n; }");
  assert.deepEqual(f([big, big]), { value: 10, steps: charged });
});

test("a null operand compares in O(1): free, and the answer is JavaScript's", () => {
  const f = both([opt("str"), "str"], loop("a === b"));
  assert.deepEqual(f([null, big]), { value: 0, steps: 11 });
  const g = both([opt("str"), opt("str")], loop("a === b"));
  assert.deepEqual(g([null, null]), { value: 10, steps: 11 });
  assert.deepEqual(g([big, null]), { value: 0, steps: 11 });
});

test("an optional struct field is charged", () => {
  const T = struct({ name: opt("str") });
  const f = both([T, T], loop("a.name === b.name"));
  assert.deepEqual(f([{ name: big }, { name: big }]), { value: 10, steps: charged });
  assert.deepEqual(f([{ name: null }, { name: big }]), { value: 0, steps: 11 });
});

test("an opt str compared with a literal stays free", () => {
  const f = both([opt("str")], "(a) => { let n = 0; for (let i = 0; i < 10; i++) { if (a === \"x\") n += 1; } return n; }");
  assert.equal(f([big]).steps, 11);
});
