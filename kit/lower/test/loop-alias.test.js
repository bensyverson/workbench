// What keeps `xs[i]` present in `for (let i = 0; i < xs.length; i++)` (kit/docs/lambdas.md): a const alias of the read
// is as narrowed as the read, and what ends the narrowing is a pop, a rewrite of the list or the counter, or a call
// handed a mutable list (any: the call may shorten it under another name), not a push or a store into some other list.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerLayout } from "../../define/test/page-layout.js";

const codes = (/** @type {any} */ low) => low.diagnostics.filter((/** @type {any} */ d) => d.severity === "error").map((/** @type {any} */ d) => d.code);
const loop = (/** @type {string} */ body) => `(items, width, tol) => { const nodes = [{ a: 1 }]; nodes.push({ a: 2 }); const ev = [0]; ev.push(1); let t = 0; for (let i = 0; i < nodes.length; i++) { const nd = nodes[i]; ${body} } return [t]; }`;
const FNS = { peek: "(xs, i) => xs[i] ?? 0", grow: "(xs) => { xs.push({ a: 3 }); return 0; }" };

test("a const alias of the loop's read is narrowed, with pushes and stores into other lists in the body", () => {
  assert.deepEqual(codes(lowerLayout({ breaks: loop("t += nd.a; ev.push(nd.a); ev[0] = nd.a;"), fns: {} })), []);
});

test("a const alias of the loop's read is empty again when the body hands any mutable list to a call", () => {
  const other = lowerLayout({ breaks: loop("t += nd.a + peek(ev, i);"), fns: { peek: FNS.peek } });
  assert.deepEqual(codes(other), ["L008"]);
  const same = lowerLayout({ breaks: loop("t += nd.a + grow(nodes);"), fns: { grow: FNS.grow } });
  assert.deepEqual(codes(same), ["L008"]);
  const pop = lowerLayout({ breaks: loop("t += nd.a; ev.pop();"), fns: {} });
  assert.deepEqual(codes(pop), ["L008"]);
});
