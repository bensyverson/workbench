// The verifier and the text operators of string stage A (`codes`, `fromcodes`): the CPU profile takes them and holds a
// kernel to recording the `text` need; the Bench profile refuses them (V013); their operand and result types are checked.
import { test } from "node:test";
import assert from "node:assert/strict";
import { verify, GROWABLE_MAX } from "../index.js";
import { lowerText, errorsOf, kernelsOf } from "../../define/test/text-layout.js";

/** A fresh copy of the kernel of one lowered lambda. @param {Parameters<typeof lowerText>[0]} p */
function kernelOf(p) {
  const low = lowerText(p);
  assert.deepEqual(errorsOf(low), []);
  return /** @type {import("../ir.js").Kernel} */ (structuredClone(kernelsOf(low).kernel));
}
const messages = (/** @type {any} */ k, /** @type {any} */ o = { tier: "cpu" }) => verify(k, o).map((d) => `${d.code} ${d.message}`);

/** The first `op` node named `name` anywhere in `node`. @param {any} node @param {string} name @returns {any} */
function find(node, name) {
  if (Array.isArray(node)) { for (const x of node) { const r = find(x, name); if (r) return r; } return null; }
  if (!node || typeof node !== "object") return null;
  if (node.k === "op" && node.op === name) return node;
  for (const [k, v] of Object.entries(node)) { if (k === "t" || k === "span") continue; const r = find(v, name); if (r) return r; }
  return null;
}

test("a kernel with codes and fromcodes is clean in the CPU profile and V013 in the Bench profile", () => {
  const a = kernelOf({ scan: "(s) => s.utf16Codes()" });
  assert.deepEqual(messages(a), []);
  assert.ok(messages(a, {}).some((m) => m.startsWith("V013")));
  const b = kernelOf({ label: "(cs) => fromUtf16Codes(cs, 0)" });
  assert.deepEqual(messages(b), []);
  assert.ok(messages(b, {}).some((m) => m.startsWith("V013")));
});

test("a CPU kernel that uses text and does not record the need is V013", () => {
  for (const p of [{ scan: "(s) => s.utf16Codes()" }, { label: "(cs) => fromUtf16Codes(cs, 0)" }]) {
    const k = kernelOf(p);
    k.needs = [];
    assert.ok(messages(k).some((m) => /^V013 .*uses 'text' but records no 'text' need/.test(m)), JSON.stringify(p));
  }
});

test("a recorded text need is accepted in the CPU profile, refused in Bench; fnref is still not built", () => {
  const k = kernelOf({ peek: "(s) => 1" });
  k.needs = [{ need: "text", span: k.span }];
  assert.deepEqual(messages(k), []);
  assert.ok(messages(k, {}).some((m) => /^V013 .*text/.test(m)));
  k.needs = [{ need: "fnref", span: k.span }];
  assert.ok(messages(k).some((m) => /^V013 .*fnref/.test(m)));
});

test("codes takes one str and gives a read-only growable list of numbers", () => {
  const ok = (/** @type {(op: any) => void} */ tamper) => { const k = kernelOf({ scan: "(s) => s.utf16Codes()" }); tamper(find(k.body, "codes")); return messages(k); };
  assert.deepEqual(ok(() => {}), []);
  assert.ok(ok((o) => { o.t = { list: "f64", max: GROWABLE_MAX, grow: true, mut: true }; }).some((m) => /codes: gives a read-only growable list/.test(m)), "mutable result");
  assert.ok(ok((o) => { o.t = { list: "str", max: GROWABLE_MAX, grow: true }; }).some((m) => /codes: /.test(m)), "list of str");
  assert.ok(ok((o) => { o.t = { list: "f64", max: 8 }; }).some((m) => /codes: /.test(m)), "not growable");
  assert.ok(ok((o) => { o.args = []; }).some((m) => /codes: takes 1 operand/.test(m)));
  assert.ok(ok((o) => { o.args[0] = { k: "num", v: 1, t: "f64", span: o.span }; }).some((m) => /codes: takes a str/.test(m)));
});

test("fromcodes takes a list of numbers, a number and an optional number, and gives str", () => {
  const ok = (/** @type {(op: any) => void} */ tamper) => { const k = kernelOf({ label: "(cs) => fromUtf16Codes(cs, 0, 1)" }); tamper(find(k.body, "fromcodes")); return messages(k); };
  assert.deepEqual(ok(() => {}), []);
  assert.deepEqual(ok((o) => { o.args.pop(); }), [], "two operands: to the end");
  assert.ok(ok((o) => { o.t = "f64"; }).some((m) => /fromcodes: gives str/.test(m)));
  assert.ok(ok((o) => { o.args.pop(); o.args.pop(); }).some((m) => /fromcodes: takes 2 or 3 operands/.test(m)));
  assert.ok(ok((o) => { o.args.push(o.args[1]); }).some((m) => /fromcodes: takes 2 or 3 operands/.test(m)));
  assert.ok(ok((o) => { o.args[0] = { k: "str", v: "a", t: "str", span: o.span }; }).some((m) => /fromcodes: takes a list of numbers/.test(m)));
  assert.ok(ok((o) => { o.args[1] = { k: "str", v: "a", t: "str", span: o.span }; }).some((m) => /fromcodes: takes .*numbers/.test(m)));
});
