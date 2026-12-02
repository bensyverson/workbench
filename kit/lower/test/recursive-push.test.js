// Review probe (reviewer-lower, 2026-12-01): a recursive helper that pushes onto its list parameter, handed a non-empty list
// literal, is refused L020 at the helper (the list stays read-only), though the same helper without the recursion, or
// handed an empty list, builds. The kit/lower/README says a push down any chain makes the caller's list growable.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerText, errorsOf } from "../../define/test/text-layout.js";

const REC = "(xs, n) => { if (n > 0) { xs.push(n); a(xs, n - 1); } return 0; }";

test("a list literal handed to a self-recursive helper that pushes is growable", () => {
  assert.deepEqual(errorsOf(lowerText({ scan: "(s) => { const xs = [1]; a(xs, 3); return [xs.length]; }", fns: { a: REC } })), []);
});

test("a list literal handed to two helpers that push and call each other is growable", () => {
  const fns = { a: "(xs, n) => { if (n > 0) { xs.push(n); b(xs, n - 1); } return 0; }", b: "(xs, n) => { if (n > 0) { a(xs, n - 1); } return 0; }" };
  assert.deepEqual(errorsOf(lowerText({ scan: "(s) => { const xs = [1]; a(xs, 3); return [xs.length]; }", fns })), []);
});

const HAND_ON = { a: "(xs, n) => { if (n > 0) { xs.push(n); b(xs, n - 1); } return 0; }", b: "(xs, n) => { if (n > 0) { a(xs, n - 1); } return 0; }" };

test("the helpers' declaration order does not change whether a seeded list is growable", () => {
  const swapped = { b: HAND_ON.b, a: HAND_ON.a };
  assert.deepEqual(errorsOf(lowerText({ scan: "(s) => { const xs = [1]; a(xs, 3); return [xs.length]; }", fns: swapped })), []);
  assert.deepEqual(errorsOf(lowerText({ scan: "(s) => { const xs = [1]; b(xs, 3); return [xs.length]; }", fns: swapped })), []);
});

test("a recursive pusher still refuses a list some call passes read-only", () => {
  const errs = errorsOf(lowerText({ scan: "(s) => { const xs = [1]; a(xs, 3); const ys = s.utf16Codes(); a(ys, 2); return [xs.length]; }", fns: { a: REC } }));
  assert.ok(errs.some((e) => e.startsWith("L020")), errs.join("\n"));
});

test("a loop of hand-offs that no mutable list enters stays read-only", () => {
  const errs = errorsOf(lowerText({ scan: "(s) => { const ys = s.utf16Codes(); a(ys, 3); return [ys.length]; }", fns: HAND_ON }));
  assert.ok(errs.some((e) => e.startsWith("L020")), errs.join("\n"));
});

test("a helper's push through an alias of the caller's list is L020 whose tip says to pass the list by its own name", () => {
  const low = lowerText({ scan: "(s) => { const nodes = [1]; const b = nodes; add(b, 1); return [nodes.length]; }", fns: { add: "(xs, v) => { xs.push(v); return 0; }" } });
  const d = low.diagnostics.find((/** @type {any} */ x) => x.code === "L020");
  assert.ok(d, "L020");
  assert.match(d.tip, /by that list's own name, not through an alias/);
});
