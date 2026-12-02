// Adversarial review of `absorb` (kit/ir/types.js; reviewer absorb-reviewer, leaf YkqcEG, 2026-12-02): a record field's
// string literal is an open enum that check widens in place. A record let that a list takes, then is given another
// string, must leave one type for the let and the list, or the finished Kernel does not verify (V002). Each program
// lowered clean; every Kernel is verified without `partial`, as a finished program's is, and runs in the interpreter and
// in emitted JS, which agree. Over the text Dialect the tests declare; the records are a typesetter's tokens, not a game's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerText, errorsOf, kernelsOf } from "../../define/test/text-layout.js";
import { verify } from "../../ir/verify.js";
import { run } from "../../interp/index.js";
import { emitKernel, emitHelpers, instantiate } from "../../emit/js/index.js";

/**
 * Lowers a `scan` body over the one string `s`, with helper sources, asserts nothing refused it and every Kernel verifies,
 * and returns what the interpreter gives, which the emitted JS must too.
 * @param {string} body @param {string} s @param {Record<string, string>} [fns]
 */
function both(body, s, fns = {}) {
  const low = lowerText({ scan: `(s) => { ${body} }`, fns });
  assert.deepEqual(errorsOf(low), []);
  const { kernel, helpers } = kernelsOf(low);
  for (const [name, k] of Object.entries({ scan: kernel, ...helpers })) assert.deepEqual(verify(k, { tier: "cpu" }).map((d) => `${d.code} ${d.message}`), [], name);
  const viaInterp = run(kernel, [s], { helpers, globals: {} });
  const viaJs = instantiate(emitKernel(kernel), emitHelpers(Object.values(helpers).map((k) => emitKernel(k))))(s);
  assert.deepEqual(viaJs, viaInterp, "the emitted JS agrees with the interpreter");
  return viaInterp;
}

test("a record let pushed onto a list, then given another string, leaves one type for both", () => {
  assert.deepEqual(both("let r = { k: \"a\", w: 1 }; const xs = []; xs.push(r); xs.push({ k: \"a\", w: 2 }); r = { k: s, w: 3 }; return [xs.length, r.k === s ? 1 : 0];", "zz"), [2, 1]);
});

test("a record let pushed in a loop, then given another string, leaves one type for both", () => {
  assert.deepEqual(both("let r = { k: \"a\", w: 1 }; const xs = []; for (let i = 0; i < 3; i++) { xs.push(r); r = { k: i > 1 ? s : \"b\", w: i }; } return [xs.length];", "zz"), [3]);
});

test("a record let held by a list literal, then given another string, leaves one type for both", () => {
  assert.deepEqual(both("let r = { k: \"a\", w: 1 }; const xs = [r]; xs.push({ k: \"a\", w: 1 }); r = { k: s, w: 2 }; return [xs.length, r.k === s ? 1 : 0];", "zz"), [2, 1]);
});

test("a record let pushed onto two lists, then given another string, leaves one type for all three", () => {
  assert.deepEqual(both("let r = { k: \"a\", w: 1 }; const xs = []; const ys = []; xs.push(r); ys.push(r); r = { k: s, w: 2 }; ys.push(r); return [xs.length, ys.length];", "zz"), [1, 2]);
});

test("a record let a list took keeps a literal field a literal until another string arrives", () => {
  assert.deepEqual(both("let r = { k: \"a\", w: 1 }; const xs = []; xs.push(r); r = { k: \"b\", w: 2 }; xs.push(r); const z = xs[1]; return [z != null && z.k === \"b\" ? 1 : 0];", "zz"), [1]);
});
