// String stage A in the LIR: a kernel that reads text has no GLSL form, so it is refused with R002 and a message that
// names text (a CPU-tier slot never reaches the LIR: D035 refuses it at definition, kit/define's cpu-tier.test.js).
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerToLir } from "../index.js";
import { verify } from "../../ir/index.js";
import * as c from "../../interp/test/build.js";
import { lowerText, errorsOf, kernelsOf } from "../../define/test/text-layout.js";

/** @import { Type, Stmt, Kernel } from "../../ir/ir.js" */

const CODES = /** @type {Type} */ ({ list: "f32", max: 10_000_000, grow: true });
const LIST = /** @type {Type} */ ({ list: "f32", max: 4 });
const lower = (/** @type {Kernel} */ main) => lowerToLir({ name: "t", main, helpers: [], uniforms: {} }, { spell: () => null });

/** A CPU-profile kernel recording the text need (the builder's `kernel` verifies in Bench, which refuses text). @param {Type} returns @param {Array<[string, Type]>} params @param {Stmt[]} body */
function textKernel(returns, params, body) {
  const k = /** @type {Kernel} */ ({
    ir: "kernel", name: "t#0", slot: "test", space: "test", tier: "cpu",
    params: params.map(([name, t]) => ({ name, t, kind: "param" })),
    returns, locals: body.flatMap((s) => (s.k === "let" ? [{ name: s.name, t: s.t, kind: "let" }] : [])), body, effects: [],
    needs: [{ need: "text", span: [0, 1] }], src: " ".repeat(100), span: [0, 1],
  });
  assert.deepEqual(verify(k, { tier: "cpu" }).map((d) => `${d.code} ${d.message}`), [], "a valid CPU kernel");
  return k;
}

test("codes in a kernel is R002, naming text", () => {
  const r = lower(textKernel("f32", [], [c.do_(c.op("codes", CODES, c.str("ab"))), c.ret(c.f32(1))]));
  assert.equal(r.program, null);
  assert.deepEqual([...new Set(r.diagnostics.map((d) => d.code))], ["R002"]);
  assert.ok(r.diagnostics.some((d) => /text/.test(d.message)), r.diagnostics.map((d) => d.message).join("; "));
});

test("fromcodes in a kernel is R002, naming text", () => {
  const r = lower(textKernel("str", [["cs", LIST]], [c.ret(c.op("fromcodes", "str", c.local("cs", LIST), c.f32(0)))]));
  assert.equal(r.program, null);
  assert.ok(r.diagnostics.some((d) => d.code === "R002" && /text/.test(d.message)), r.diagnostics.map((d) => d.message).join("; "));
});

test("a lowered text kernel is refused as a whole, whatever else it does", () => {
  const low = lowerText({ width: "(s, adv) => { const cs = s.utf16Codes(); return adv[cs[0] ?? 0] ?? 0; }" });
  assert.deepEqual(errorsOf(low), []);
  const r = lower(kernelsOf(low).kernel);
  assert.equal(r.program, null);
  assert.ok(r.diagnostics.length > 0);
  assert.ok(r.diagnostics.every((d) => d.code === "R002" || d.code === "R001"), JSON.stringify(r.diagnostics.map((d) => d.code)));
});
