// A helper that fails the subset check (a `while` under Bench's rules, before a CPU slot is known to reach it) still
// has an arity: a caller that fails too must not be left comparing its call against a made-up 0 forever.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerLayout } from "../../define/test/page-layout.js";

const errors = (/** @type {any} */ low) => low.diagnostics.filter((/** @type {any} */ d) => d.severity === "error").map((/** @type {any} */ d) => `${d.code} ${d.message}`);
const PROG = "(w) => { let last = 0; let c = w; while (c > 0) { last = look(c, 0); c = c - 1; } return last; }";

test("a looping helper that calls a looping helper builds in a CPU slot", () => {
  const low = lowerLayout({
    breaks: "(items, width, tol) => [prog(width)]",
    fns: { prog: PROG, look: "(n, d) => { let l = n; while (l > d) { l = l - 1; } return l; }" },
  });
  assert.deepEqual(errors(low), []);
});

test("the same through a recursive helper with its own loop", () => {
  const low = lowerLayout({
    breaks: "(items, width, tol) => [prog(width)]",
    fns: {
      prog: PROG,
      look: "(n, d) => { if (d > 5) return 0; let left = deeper(n, d); let m = n; while (m > 0) { m = m - 1; left = left + 1; } return left; }",
      deeper: "(n, d) => look(n, d + 1) + 1",
    },
  });
  assert.deepEqual(errors(low), []);
});

test("a wrong count of arguments to a helper that failed the subset is still L015", () => {
  const low = lowerLayout({
    breaks: "(items, width, tol) => [look(width)]",
    fns: { look: "(n, d) => { let l = n; while (l > d) { l = l - 1; } return l; }" },
  });
  assert.ok(errors(low).some((/** @type {string} */ m) => m.startsWith("L015 look got 1 argument")), errors(low).join("\n"));
});
