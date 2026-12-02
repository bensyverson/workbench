// Adversarial review of the verifier's `let` rule (reviewer absorb-reviewer, leaf YkqcEG, 2026-12-02): a `let` may be
// typed as any `assignable` widening of its value's, meant for a string literal's enum (str, or a wider enum). Assignable
// also lets a mutable growable list be read as a plain bounded one, which drops the growable mark the loop-narrowing rule
// (`countsTo` / `mayShorten`) reads: a loop counting to `ys.length` that pops through the alias `xs` could then index `ys`
// without the end check. The kernel is hand-edited from a lowered one (the lowering never writes it).
import { test } from "node:test";
import assert from "node:assert/strict";
import { verify, GROWABLE_MAX } from "../index.js";
import { lowerText, errorsOf, kernelsOf } from "../../define/test/text-layout.js";

const SRC = "(s) => { const xs = [1, 2, 3]; xs.push(4); let ys = xs; let t = 0; for (let i = 0; i < ys.length; i++) { xs.pop(); t = t + (ys[i] ?? 0); } return [t]; }";
const messages = (/** @type {any} */ k) => verify(k, { tier: "cpu" }).map((d) => `${d.code} ${d.message}`);

/** The lowered kernel with `ys` retyped everywhere as `t`, and its end-checked read made an unchecked one. @param {any} t */
function retyped(t) {
  const low = lowerText({ scan: SRC });
  assert.deepEqual(errorsOf(low), []);
  const k = /** @type {any} */ (structuredClone(kernelsOf(low).kernel));
  (function walk(/** @type {any} */ o) {
    if (Array.isArray(o)) return o.forEach(walk);
    if (!o || typeof o !== "object") return;
    if (o.name === "ys" && (o.k === "let" || o.k === "local" || o.kind === "let")) o.t = t;
    for (const v of Object.values(o)) walk(v);
  })(k);
  const body = k.body[4].body;
  body[2].t = "f64"; body[2].value.t = "f64";
  k.locals.find((/** @type {any} */ l) => l.name === "t0").t = "f64";
  body[3].value.args[1] = { k: "local", name: "t0", t: "f64", span: [124, 129] };
  return k;
}

test("the lowered kernel with an unchecked read of a list the loop shortens is refused", () => {
  assert.notDeepEqual(messages(retyped({ list: "f64", max: GROWABLE_MAX, grow: true, mut: true })), []);
});

test("a let may not widen a mutable growable list to a plain bounded one, which would hide that a loop shortens it", () => {
  const msgs = messages(retyped({ list: "f64", max: GROWABLE_MAX }));
  assert.ok(msgs.some((m) => m.startsWith("V002") && m.includes("'ys'")), msgs.join("\n"));
});
