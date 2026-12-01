// String stage A in the CPU tier (project/2026-12-01-strings-design-draft.md, sections 1 and 3.1): `s.utf16Codes()` and
// `fromUtf16Codes(xs, a, b)` lower in a tier: "cpu" slot, record the `text` need, type as the draft says, and are refused
// in Bench with the tier named. Over a text Dialect the test declares (a word layout, no game vocabulary).
import { test } from "node:test";
import assert from "node:assert/strict";
import { field } from "../../dialects/fields/index.js";
import { verify } from "../../ir/index.js";
import { lowerText, errorsOf, kernelsOf } from "./text-layout.js";

const needs = (/** @type {any} */ k) => k.needs.map((/** @type {any} */ n) => [n.need, n.via]);

test("s.utf16Codes() records the text need and is a read-only growable list of the Dialect's numbers", () => {
  const low = lowerText({ scan: "(s) => s.utf16Codes()" });
  assert.deepEqual(errorsOf(low), []);
  const { kernel } = kernelsOf(low);
  assert.deepEqual(needs(kernel), [["text", undefined]]);
  assert.equal(kernel.tier, "cpu");
  const body = JSON.stringify(kernel.body);
  assert.match(body, /"op":"codes"/);
  assert.deepEqual(verify(kernel, { tier: "cpu" }), []);
});

test("the need's span is the call, and it is recorded once for two uses", () => {
  const src = "(s) => { const a = s.utf16Codes(); const b = s.utf16Codes(); return b; }";
  const { kernel } = kernelsOf(lowerText({ scan: src }));
  assert.equal(kernel.needs.length, 1);
  assert.equal(src.slice(kernel.needs[0].span[0], kernel.needs[0].span[1]), "s.utf16Codes()");
});

test("a counted loop over the codes reads without a check, and is bounded: text is the only need", () => {
  const src = "(s, adv) => { const cs = s.utf16Codes(); let w = 0; for (let i = 0; i < cs.length; i++) { w += adv[cs[i]] ?? 0; } return w; }";
  const low = lowerText({ width: src });
  assert.deepEqual(errorsOf(low), []);
  assert.deepEqual(needs(kernelsOf(low).kernel), [["text", undefined]]);
});

test("a read past the end stays possibly empty", () => {
  const low = lowerText({ width: "(s, adv) => { const cs = s.utf16Codes(); return cs[0]; }" });
  assert.equal(errorsOf(low).length, 1);
  assert.match(errorsOf(low)[0], /^L003/);
  assert.deepEqual(errorsOf(lowerText({ width: "(s, adv) => { const cs = s.utf16Codes(); return cs[0] ?? 0; }" })), []);
});

test("the codes are read-only: a push onto them is L020", () => {
  const low = lowerText({ scan: "(s) => { const cs = s.utf16Codes(); cs.push(1); return cs; }" });
  assert.deepEqual(errorsOf(low).map((e) => e.slice(0, 4)), ["L020"]);
  assert.deepEqual(errorsOf(lowerText({ scan: "(s) => { const cs = [...s.utf16Codes()]; cs.push(1); return cs; }" })), [], "a copy changes");
});

test("fromUtf16Codes(xs, a, b) is a str; b is optional; xs may be a list with a max", () => {
  for (const src of ["(cs) => fromUtf16Codes(cs, 0, cs.length)", "(cs) => fromUtf16Codes(cs, 1)", "(cs) => fromUtf16Codes([72, 105], 0, 2) + \"!\""]) {
    const low = lowerText({ label: src });
    assert.deepEqual(errorsOf(low), [], src);
    const { kernel } = kernelsOf(low);
    assert.deepEqual(needs(kernel), [["text", undefined]], src);
    assert.equal(kernel.returns, "str");
    assert.deepEqual(verify(kernel, { tier: "cpu" }), [], src);
  }
});

test("a codes list from one call goes straight into fromUtf16Codes (scan then rebuild)", () => {
  const low = lowerText({ label: "(cs) => { const t = fromUtf16Codes(cs, 0); return t.utf16Codes().length > 0 ? t : \"\"; }" });
  assert.deepEqual(errorsOf(low), []);
});

test("wrong calls: arity L015, a non-list L003, a non-number index L003, no such member L002", () => {
  const code = (/** @type {string} */ label) => errorsOf(lowerText({ label })).map((e) => e.slice(0, 4));
  assert.deepEqual(code("(cs) => fromUtf16Codes()"), ["L015"]);
  assert.deepEqual(code("(cs) => fromUtf16Codes(cs)"), ["L015"]);
  assert.deepEqual(code("(cs) => fromUtf16Codes(cs, 0, 1, 2)"), ["L015"]);
  assert.deepEqual(code("(cs) => fromUtf16Codes(5, 0)"), ["L003"]);
  assert.deepEqual(code("(cs) => fromUtf16Codes([\"a\"], 0)"), ["L003"]);
  assert.deepEqual(code("(cs) => fromUtf16Codes(cs, \"a\")"), ["L003"]);
  assert.deepEqual(code("(cs) => fromUtf16Codes(cs, 0, \"a\")"), ["L003"]);
  assert.deepEqual(errorsOf(lowerText({ scan: "(s) => s.utf16Codes(1)" })).map((e) => e.slice(0, 4)), ["L015"]);
  assert.deepEqual(errorsOf(lowerText({ width: "(s, adv) => s.codePoints().length" })).map((e) => e.slice(0, 4)), ["L002"]);
  assert.deepEqual(errorsOf(lowerText({ width: "(s, adv) => adv.utf16Codes().length" })).map((e) => e.slice(0, 4)), ["L002"]);
});

test("a Bench slot is refused with the tier named, once per use, and the same text in a cpu slot is not", () => {
  const codes = lowerText({ peek: "(s) => s.utf16Codes().length" });
  assert.equal(errorsOf(codes).length, 1);
  assert.match(errorsOf(codes)[0], /^L012 .*utf16Codes/);
  const d = /** @type {any} */ (codes.diagnostics.find((/** @type {any} */ x) => x.severity === "error"));
  assert.match(d.tip, /tier: "cpu"/);
  assert.match(d.message, /CPU-only/);
  const from = lowerText({ peek: "(s) => fromUtf16Codes([65], 0) === s ? 1 : 0" });
  assert.equal(errorsOf(from).length, 1);
  assert.match(errorsOf(from)[0], /^L012 .*fromUtf16Codes/);
  assert.match(/** @type {any} */ (from.diagnostics.find((/** @type {any} */ x) => x.severity === "error")).tip, /tier: "cpu"/);
});

test("a helper with text is CPU-only: its cpu caller takes the need through it, a Bench caller is L019", () => {
  const fns = { codeAt: "(s, k) => s.utf16Codes()[k] ?? 0" };
  const cpu = lowerText({ width: "(s, adv) => codeAt(s, 0)", fns });
  assert.deepEqual(errorsOf(cpu), []);
  const { kernel, helpers } = kernelsOf(cpu);
  assert.deepEqual(needs(kernel), [["text", "codeAt"]]);
  assert.deepEqual(needs(helpers.codeAt), [["text", undefined]]);
  // Shared with a Bench slot, the helper is CPU-only (the cpu slot reaches it) and the Bench caller is refused by chain.
  const shared = lowerText({ width: "(s, adv) => codeAt(s, 0)", peek: "(s) => codeAt(s, 0)", fns });
  assert.deepEqual(errorsOf(shared).map((e) => e.slice(0, 4)), ["L019"]);
  assert.match(errorsOf(shared)[0], /codeAt/);
  // Reached from a Bench slot alone, the helper is Bench: its own text is the refusal, named at the helper.
  const alone = lowerText({ peek: "(s) => codeAt(s, 0)", fns });
  assert.deepEqual(errorsOf(alone).map((e) => e.slice(0, 4)), ["L012"]);
  assert.match(errorsOf(alone)[0], /utf16Codes/);
});

test("an f32 Dialect's codes are f32, so they index and add with its own numbers", () => {
  const src = "(s, adv) => { const cs = s.utf16Codes(); let w = 0; for (let i = 0; i < cs.length; i++) { w += adv[cs[i]] ?? 0; } return w; }";
  const low = lowerText({ width: src, numberType: "f32" });
  assert.deepEqual(errorsOf(low), []);
  const { kernel } = kernelsOf(low);
  assert.equal(kernel.returns, "f32");
  const codes = kernel.locals.find((l) => l.name === "cs");
  assert.deepEqual(codes?.t, { list: "f32", max: 10_000_000, grow: true });
  assert.deepEqual(verify(kernel, { tier: "cpu" }), []);
  assert.deepEqual(errorsOf(lowerText({ label: "(cs) => fromUtf16Codes(cs, 0, cs.length)", numberType: "f32" })), []);
});

test("a Dialect's own name wins: a library unit called fromUtf16Codes is called, not the kit's operation", () => {
  const low = lowerText({ label: "(cs) => fromUtf16Codes(cs, 0)", library: { fromUtf16Codes: { fn: "(xs, a) => \"lib\"" } } });
  assert.deepEqual(errorsOf(low), []);
  assert.match(JSON.stringify(kernelsOf(low).kernel.body), /"k":"helper","name":"fromUtf16Codes"/);
  assert.deepEqual(kernelsOf(low).kernel.needs, []);
});

test("fromUtf16Codes passes the free-name rule (B008) as `Math` does, with no declaration", () => {
  const codes = field("c").pixel("(uv, u) => color(fromUtf16Codes([65], 0).length, 0, 0)").check().map((/** @type {any} */ d) => d.code);
  assert.ok(!codes.includes("B008"), codes.join());
  assert.ok(field("c").pixel("(uv, u) => color(fromUtf16Codess([65], 0), 0, 0)").check().some((/** @type {any} */ d) => d.code === "B008"), "a misspelling is still an unknown name");
});
