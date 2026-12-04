// A tip on a possibly-empty value names a fix that can be written where the mistake is and keeps its meaning: a unary
// operator's operand, a condition that is an optional bool, the target of `++` or `+=`. Each test writes the tip's fix
// into the source and runs it. The Environment is a surveyed optics element's, no founding workbench's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerLambda } from "../index.js";
import { run } from "../../interp/index.js";
import { verify } from "../../ir/verify.js";

/** @import { Type, Kernel } from "../../ir/ir.js" */
/** @import { Environment, SlotDecl } from "../environment.js" */

/** @type {Type} */
const V2 = { vec: 2, of: "f64" };
/** @type {Type} */
const F2 = { vec: 2, of: "f32" };
/** @type {Type} */
const SURF = { struct: { t: "f64", lit: "bool", at: V2, thin: "f32", spot: F2 }, optional: ["t", "lit", "at", "thin", "spot"] };

/** @param {Type} returns @returns {SlotDecl} */
const slot = (returns) => ({ params: [SURF], returns, space: "calc", forbid: [] });

/** @type {Record<string, SlotDecl>} */
const SLOTS = { one: slot("f64"), flag: slot("bool"), at: slot(V2), thin: slot("f32"), spot: slot(F2) };

/** @type {Environment} */
const optics = { name: "optics", objects: {}, queries: [], globals: {}, vectors: { vec2: V2 }, slot: ({ kind }) => SLOTS[kind] };

/** @param {string} kind @param {string} src */
const lower = (kind, src) => lowerLambda(optics, src, { id: `s.${kind}`, kind, on: "s" });

/** Asserts `src` is one L003 with `message` and `tip`. @param {string} kind @param {string} src @param {RegExp} message @param {string} tip */
function refused(kind, src, message, tip) {
  const r = lower(kind, src);
  const said = r.diagnostics.map((d) => `${d.code} ${d.message} | ${d.tip}`).join(" // ");
  assert.deepEqual(r.diagnostics.map((d) => d.code), ["L003"], said);
  assert.match(r.diagnostics[0].message, message, said);
  assert.ok(r.diagnostics[0].tip?.includes(tip), `${said} should offer ${tip}`);
}

/** Lowers `src` clean and runs it. @param {string} kind @param {string} src @param {unknown} input @param {unknown} want */
function gives(kind, src, input, want) {
  const r = lower(kind, src);
  assert.deepEqual(r.diagnostics.map((d) => `${d.code} ${d.message}`), [], src);
  const k = /** @type {Kernel} */ (r.kernel);
  assert.deepEqual(verify(k), [], src);
  assert.deepEqual(run(k, [input]), want, src);
}

test("unary minus and plus on a possibly-empty number or vector offer a default", () => {
  refused("one", "(s) => -s.t", /needs f64/, "(s.t ?? <default>)");
  refused("one", "(s) => +s.t", /needs f64/, "(s.t ?? <default>)");
  refused("one", "(s) => ~s.t", /needs f64/, "(s.t ?? <default>)");
  refused("thin", "(s) => -s.thin", /needs f32/, "(s.thin ?? <default>)");
  refused("at", "(s) => -s.at", /needs f64x2/, "(s.at ?? <default>)");
  refused("spot", "(s) => -s.spot", /needs f32x2/, "(s.spot ?? <default>)");
  gives("one", "(s) => -(s.t ?? 2)", {}, -2);
  gives("at", "(s) => -(s.at ?? vec2(1, 2))", {}, [-1, -2]);
});

test("a possibly-empty bool as a condition offers `?? false`, which keeps a present false false", () => {
  refused("flag", "(s) => { if (s.lit) return true; return false; }", /is not a condition/, "(s.lit ?? false)");
  refused("flag", "(s) => !s.lit", /is not a condition/, "(s.lit ?? false)");
  refused("flag", "(s) => { const lit = s.lit; return lit ? true : false; }", /is not a condition/, "(lit ?? false)");
  refused("flag", "(s) => s.lit && true", /in a value needs bools/, "(s.lit ?? false)");
  assert.doesNotMatch(lower("flag", "(s) => !s.lit").diagnostics[0].tip ?? "", /== null/);
  for (const [input, want] of /** @type {const} */ ([[{}, true], [{ lit: false }, true], [{ lit: true }, false]])) gives("flag", "(s) => !(s.lit ?? false)", input, want);
});

test("`++`, `--` and a compound assignment on a possibly-empty target offer an assignment that can be written", () => {
  refused("one", "(s) => { let a = s.t; a++; return 0; }", /'\+\+' needs f64/, "a = (a ?? <default>) + 1");
  refused("one", "(s) => { let a = s.t; --a; return 0; }", /'--' needs f64/, "a = (a ?? <default>) - 1");
  refused("thin", "(s) => { let a = s.thin; a++; return 0; }", /'\+\+' needs f32/, "a = (a ?? <default>) + 1");
  refused("one", "(s) => { let a = s.t; a += 1; return 0; }", /'\+='/, "a = (a ?? <default>) + 1");
  refused("one", "(s) => { let a = s.t; a -= 2 - 1; return 0; }", /'-='/, "a = (a ?? <default>) - (2 - 1)");
  refused("one", "(s) => { let a = s.at; a *= 2; return 0; }", /'\*='/, "a = (a ?? <default>) * 2");
  gives("one", "(s) => { let a = s.t; a = (a ?? 4) + 1; return a ?? 0; }", {}, 5);
});

test("a compound assignment whose right side is the possibly-empty one keeps the operand's tip", () => {
  refused("one", "(s) => { let a = 1; a += s.t; return a; }", /'\+'/, "(s.t ?? <default>)");
});
