// A program's helpers share one list: a lambda owns it and hands it to helpers that push (project/2026-12-01-strings-
// design-draft.md, the arena note). Three rules: a list handed to a helper parameter the helper changes is growable;
// an empty list takes its item type from the first push anywhere on it, in a later source line or in a helper; and a
// growable list is capped wherever a bounded one is expected, inside a record a helper returned too. Over the text
// and page Dialects the tests declare (a word layout, a line breaker), never a game's vocabulary.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerLayout, pageLayout } from "../../define/test/page-layout.js";
import { lowerText, errorsOf, kernelsOf } from "../../define/test/text-layout.js";
import { list, struct } from "../../define/index.js";
import { verify } from "../../ir/index.js";

const ADD = { add: "(ns, v) => { ns.push({ a: v }); return 0; }" };

test("a list literal the lambda hands to a helper that pushes is growable, without a push of its own", () => {
  const low = lowerText({ scan: "(s) => { const nodes = [{ a: 0 }]; add(nodes, 1); add(nodes, 2); return [nodes.length]; }", fns: ADD });
  assert.deepEqual(errorsOf(low), []);
  const { kernel, helpers } = kernelsOf(low);
  assert.deepEqual(verify(kernel, { tier: "cpu" }), []);
  assert.deepEqual(verify(helpers.add, { tier: "cpu" }), []);
});

test("a helper that changes its list through another helper counts, down any chain", () => {
  const low = lowerText({ scan: "(s) => { const nodes = [{ a: 0 }]; outer(nodes, 1); return [nodes.length]; }", fns: { ...ADD, outer: "(ms, v) => add(ms, v)" } });
  assert.deepEqual(errorsOf(low), []);
});

test("a list handed only to a helper that reads it stays read-only, and a helper that pushes onto a read-only list is still L020", () => {
  const read = lowerText({ scan: "(s) => { const nodes = [{ a: 0 }]; return [count(nodes)]; }", fns: { count: "(ns) => ns.length" } });
  assert.deepEqual(errorsOf(read), []);
  assert.equal(JSON.stringify(kernelsOf(read).kernel.locals).includes("grow"), false, "a list nobody changes is not made growable");
  const arg = lowerText({ scan: "(s) => { return [add(s.utf16Codes().length, 1)]; }", fns: { add: "(n, v) => n + v" } });
  assert.deepEqual(errorsOf(arg), []);
  const items = lowerText({ scan: "(s) => { const codes = s.utf16Codes(); push1(codes); return [codes.length]; }", fns: { push1: "(xs) => { xs.push(1); return 0; }" } });
  assert.deepEqual(errorsOf(items).map((e) => e.slice(0, 4)), ["L020"], "a list the text made is read-only; copy it first");
});

test("a list passed to a helper that pushes is refused in a Bench slot, with the tier named", () => {
  const low = lowerText({ peek: "(s) => { const nodes = [{ a: 0 }]; add(nodes, 1); return nodes.length; }", fns: ADD });
  assert.deepEqual(errorsOf(low).map((e) => e.slice(0, 4)), ["L012"]);
  assert.match(errorsOf(low)[0], /CPU-only/);
});

test("an empty list read before its first push, in source order, takes its item type from that push", () => {
  const low = lowerText({ scan: "(s) => { const xs = []; let t = 0; for (let k = 0; k < 3; k++) { for (let i = 0; i < xs.length; i++) { t += xs[i]; } xs.push(k); } return [t]; }" });
  assert.deepEqual(errorsOf(low), []);
  const n = lowerText({ scan: "(s) => { const xs = []; const before = xs.length; xs.push(1); return [before]; }" });
  assert.deepEqual(errorsOf(n), []);
});

test("an empty list nothing ever pushes onto is still L003", () => {
  const low = lowerText({ scan: "(s) => { const xs = []; return [xs.length]; }" });
  assert.deepEqual(errorsOf(low).map((e) => e.slice(0, 4)), ["L003"]);
});

test("an empty list a helper pushes onto takes its item type from that push", () => {
  const low = lowerText({ scan: "(s) => { const nodes = []; add(nodes, 1); add(nodes, 2); return [nodes.length]; }", fns: ADD });
  assert.deepEqual(errorsOf(low), []);
});

test("a read of an empty list that follows only the one helper's push of another type is still a type error", () => {
  const low = lowerText({ scan: "(s) => { const nodes = []; add(nodes, 1); nodes.push(5); return [nodes.length]; }", fns: ADD });
  assert.deepEqual(errorsOf(low).map((e) => e.slice(0, 4)), ["L003"]);
});

const WORD = struct({ start: "f64", width: "f64" });
const result = struct({ total: "f64", words: list(WORD, 2048) });
const wordsDialect = (/** @type {any} */ ret) => pageLayout({ slots: { breaks: { params: [list("f64", 512), "f64", "f64"], returns: ret, space: "page", tier: "cpu" } } });
const MAKE = { make: "(w) => { const words = []; words.push({ start: 0, width: w }); return words; }" };
const LAY = { lay: "(w) => { const words = []; words.push({ start: 0, width: w }); return { total: 1, words: words }; }" };

test("a growable list is capped at a bounded boundary however it got there: inline, returned from a helper, or inside a record a helper returned", () => {
  const cases = /** @type {Array<[string, any, any]>} */ ([
    ["inline record", result, { breaks: "(a, w, t) => { const words = []; words.push({ start: 0, width: w }); return { total: 1, words: words }; }" }],
    ["helper list in a record", result, { breaks: "(a, w, t) => { const words = make(w); return { total: 1, words: words }; }", fns: MAKE }],
    ["helper list", list(WORD, 2048), { breaks: "(a, w, t) => make(w)", fns: MAKE }],
    ["record from a helper", result, { breaks: "(a, w, t) => lay(w)", fns: LAY }],
    ["record from a helper, bound first", result, { breaks: "(a, w, t) => { const r = lay(w); return r; }", fns: LAY }],
  ]);
  for (const [what, ret, p] of cases) {
    const low = lowerLayout({ ...p, dialect: wordsDialect(ret) });
    assert.deepEqual(errorsOf(low), [], what);
    const kernel = /** @type {any} */ (low.lambdas[0].result.kernel);
    assert.match(JSON.stringify(kernel.body), /"k":"cap"/, what);
    assert.deepEqual(verify(kernel, { tier: "cpu" }), [], what);
  }
});

test("a record from a helper that does not fit the bounded one is still L003", () => {
  const low = lowerLayout({ breaks: "(a, w, t) => lay(w)", fns: { lay: "(w) => { const words = []; words.push({ start: 0 }); return { total: 1, words: words }; }" }, dialect: wordsDialect(result) });
  assert.deepEqual(errorsOf(low).map((e) => e.slice(0, 4)), ["L003"]);
});

test("a parser's shape lowers: one arena made empty in the entry lambda, pushed onto by helpers, read by another in a counted loop through a const alias", () => {
  const low = lowerText({
    scan: "(s) => { const cs = s.utf16Codes(); const nodes = []; const names = []; let at = 0; for (let k = 0; k < cs.length; k++) { at = leaf(nodes, names, cs[k] ?? 0, at); } return [total(nodes), names.length]; }",
    fns: {
      leaf: "(ns, names, code, prev) => { names.push(\"\"); if (code > 64) { names.push(\"v\" + code); } ns.push({ tag: code, name: names.length, left: prev }); return ns.length - 1; }",
      total: "(ns) => { let t = 0; for (let i = 0; i < ns.length; i++) { const nd = ns[i]; t += nd.tag + nd.left; } return t; }",
    },
  });
  assert.deepEqual(errorsOf(low), []);
  const { kernel, helpers } = kernelsOf(low);
  for (const k of [kernel, ...Object.values(helpers)]) assert.deepEqual(verify(k, { tier: "cpu" }), []);
});

// A name table the lambda owns empty: one helper searches it then adds to it, another only hands it on.
const INTERN = "(names, code) => { for (let i = 0; i < names.length; i++) { if (names[i] === code) { return i; } } names.push(code); return names.length - 1; }";
const HAND_ON = "(ns, names) => { const a = intern(names, \"x\"); ns.push({ v: a }); return a; }";
const CHAIN = { scan: "(s) => { const nodes = []; const names = []; const r = handOn(nodes, names); return [r, names.length]; }", fns: { intern: INTERN, handOn: HAND_ON } };

test("an empty list handed through a helper that only hands it on takes its item type from the push further down, whatever the helpers' order", () => {
  for (const fns of [CHAIN.fns, { handOn: HAND_ON, intern: INTERN }]) {
    const low = lowerText({ scan: CHAIN.scan, fns });
    assert.deepEqual(errorsOf(low), []);
    const { kernel, helpers } = kernelsOf(low);
    for (const k of [kernel, ...Object.values(helpers)]) assert.deepEqual(verify(k, { tier: "cpu" }), []);
  }
});

test("a push onto a parameter nothing has typed is not reported as a value, and a push onto a typed non-list names that", () => {
  const unknown = lowerText({ scan: "(s) => [0]", fns: { add: "(names, v) => { names.push(v); return 0; }" } });
  assert.deepEqual(errorsOf(unknown).filter((e) => !e.startsWith("L014")), [], "an uncalled helper is L014, never a push reported as a value");
  const number = lowerText({ scan: "(s) => { const n = 3; n.push(1); return [n]; }" });
  assert.deepEqual(errorsOf(number).map((e) => e.slice(0, 4)), ["L003"]);
  assert.match(errorsOf(number)[0], /push needs a list/);
});

test("a push used as a value is L012 and says so: an arrow's expression body, a return and a const all use it", () => {
  const ok = lowerText({ scan: "(s) => { const names = []; return [add(names, \"x\")]; }", fns: { add: "(names, v) => { names.push(v); return names.length - 1; }" } });
  assert.deepEqual(errorsOf(ok), [], "a length read after a push on its own line is accepted");
  const bad = lowerText({ scan: "(s) => { const names = []; return [add(names, \"x\")]; }", fns: { add: "(names, v) => names.push(v)" } });
  assert.deepEqual(errorsOf(bad).map((e) => e.slice(0, 4)), ["L012"]);
  assert.match(errorsOf(bad)[0], /used as a value/);
  assert.match(errorsOf(bad)[0], /expression body/);
});

