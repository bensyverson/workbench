// @ts-nocheck: builder chains are generated, which TypeScript cannot see.
// Leaf 9m3gUi: an argument override (`run(fn, { args })`, a Grip's or a Control's preview, and kit/compose's
// `callGlue(…, { args })`) goes through the checks the same value written in the text would: the Grammar's bounds,
// the slot's own `check`, and a param declaration's fit to itself. The Lens Bench leg's Grammar refused
// `|radius| < semi` in its surface check, yet a drag previewed (and released) radius 44.4 on a 44.5 semi-diameter.
// Not a founding example: a lens bench's surfaces.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, name, ref, data, run } from "../index.js";
import { callGlue, compose } from "../../compose/index.js";
import { lensDecl } from "../fixtures/controls-dialects.js";

const bench = defineGrammar(defineDialect(/** @type {any} */ (lensDecl())), {
  root: "bench", params: { slot: "param" },
  constructs: {
    bench: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" },
        surface: {
          kind: "decl",
          args: [data("number", { min: -5000, max: 5000 }), data({ semi: data("number", { min: 0, max: 200 }) })],
          check: (call, ctx) => {
            const [radius, { semi }] = call.args;
            if (radius !== 0 && Math.abs(radius) < semi) ctx.error("E002", `|radius| ${Math.abs(radius)} is below the semi-diameter ${semi}`, { arg: 0 });
          },
        },
      },
    },
  },
});

const lensFn = () => bench("dg").param("field", { value: 10, min: 0, max: 25 }).surface(83.6, { semi: 44.5 }).surface(-120, { semi: 33 });
const codes = (r) => r.diagnostics.filter((d) => d.severity === "error").map((d) => d.code);

test("9m3gUi: the slot's check refuses in the text what the override must refuse too", () => {
  assert.deepEqual(codes(run(() => bench("dg").surface(44.4, { semi: 44.5 }))), ["E002"], "the text's refusal");
  assert.deepEqual(codes(run(lensFn)), [], "the Program as written");
});

test("9m3gUi: an override the slot's check refuses gives no record, with the check's code", () => {
  const r = run(lensFn, { args: { "dg.surface#0:0": 44.4 } });
  assert.equal(r.record, null);
  assert.deepEqual(codes(r), ["E002"]);
  assert.match(r.diagnostics[0].message, /below the semi-diameter 44\.5/);
  const semi = run(lensFn, { args: { "dg.surface#1:1.semi": 150 } });
  assert.deepEqual(codes(semi), ["E002"], "a path into another argument of the call is checked with the call's other arguments");
});

test("9m3gUi: an override the check accepts still builds, and the bounds still refuse before the check", () => {
  const r = run(lensFn, { args: { "dg.surface#0:0": 60 } });
  assert.deepEqual(codes(r), []);
  assert.equal(r.record.surface[0][0], 60);
  assert.deepEqual(codes(run(lensFn, { args: { "dg.surface#0:0": 6000 } })), ["B004"], "the bounds still refuse first, and the check does not run on a value they refused");
});

test("9m3gUi: an override of a param's declaration is held to the declaration, as the text is", () => {
  assert.deepEqual(codes(run(() => bench("dg").param("field", { value: 30, min: 0, max: 25 }))), ["B004"], "the text's refusal");
  const r = run(lensFn, { args: { "dg.param#0:1.value": 30 } });
  assert.equal(r.record, null);
  assert.deepEqual(codes(r), ["B004"]);
});

test("bZ1loy: an override of a ref is resolved as the text's is, B003 for a name nobody declared", () => {
  const filled = defineGrammar(defineDialect(/** @type {any} */ (lensDecl())), {
    root: "bench",
    constructs: { bench: { opens: [name()], slots: { glass: { kind: "decl", args: [name("glass"), data("number")] }, fill: { kind: "decl", args: [ref("glass")] } } } },
  });
  const fn = (g) => () => filled("dg").glass("bk7", 1.5).glass("sf2", 1.6).fill(g);
  assert.deepEqual(codes(run(fn("nope"))), ["B003"], "the text's refusal");
  const r = run(fn("bk7"), { args: { "dg.fill#0:0": "nope" } });
  assert.equal(r.record, null);
  assert.deepEqual(codes(r), ["B003"]);
  const ok = run(fn("bk7"), { args: { "dg.fill#0:0": "sf2" } });
  assert.deepEqual(codes(ok), [], "a declared name still builds");
  assert.deepEqual(ok.record.fill, ["sf2"]);
});

test("9m3gUi: callGlue's override goes through the slot's check", () => {
  const glue = () => compose("w").part(lensFn());
  const { composition } = callGlue(glue, "workbench.js", { args: { "dg.surface#0:0": 44.4 } });
  assert.ok(composition.check().some((d) => d.code === "E002"), JSON.stringify(composition.check()));
  assert.ok(!callGlue(glue, "workbench.js", { args: { "dg.surface#0:0": 60 } }).composition.check().some((d) => d.severity === "error"));
});
