// @ts-nocheck: builder chains are generated, which TypeScript cannot see.
// Issue BpoRVB (review bZ1loy's B1, B1b, B3 and the lambda trace): an argument override is applied at its call,
// inside the builder, so a Program built with an override is accepted or refused exactly as the same Program with
// that value typed into its text. Before, the value was put in after the Program's code had run and only the
// overridden call's own check ran again. Each refusal here has a twin that must still build.
// Not a founding example: a lens bench's surfaces, stops and glasses, and the garden.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, name, ref, data, run, siteOf } from "../index.js";
import { callGlue, compose } from "../../compose/index.js";
import { lensDecl } from "../fixtures/controls-dialects.js";
import { gardenDef, gardenGrammar } from "../fixtures/garden-dialect.js";

const errors = (r) => r.diagnostics.filter((d) => d.severity === "error").map((d) => d.code);
const bench = (slots, more = {}) => defineGrammar(defineDialect(/** @type {any} */ (lensDecl())), {
  root: "bench", params: { slot: "param" },
  constructs: { bench: { opens: [name()], slots: { param: { kind: "decl", args: [name("param"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" }, ...slots } }, ...more },
});

// B1: the stop's check reads the surfaces before it through ctx.program
const stopped = bench({
  surface: { kind: "decl", args: [data("number")] },
  stop: {
    kind: "decl", args: [data("number")], once: true,
    check: ({ args: [semi] }, ctx) => { for (const r of ctx.program.surface) if (Math.abs(r) < semi) ctx.error("E003", `the stop's semi-diameter ${semi} is over the surface of radius ${r}`); },
  },
});
const stoppedFn = (r = 50) => () => stopped("dg").surface(r).stop(40);

test("B1: a later call's check that reads the overridden value through ctx.program refuses it, as it refuses the text", () => {
  assert.deepEqual(errors(run(stoppedFn(30))), ["E003"], "the text's refusal");
  const r = run(stoppedFn(), { args: { "dg.surface#0:0": 30 } });
  assert.deepEqual(errors(r), ["E003"]);
  assert.equal(r.record, null);
});

test("B1 twin: an override the later call's check accepts still builds", () => {
  const r = run(stoppedFn(), { args: { "dg.surface#0:0": 45 } });
  assert.deepEqual(errors(r), []);
  assert.deepEqual(r.record.surface, [45]);
});

// B1b: the surface's check reads the stop, which the text declares after it
const early = bench({
  surface: {
    kind: "decl", args: [data("number")],
    check: ({ args: [r] }, ctx) => { if (ctx.program.stop !== undefined && Math.abs(r) < ctx.program.stop) ctx.error("E004", `a surface of radius ${r} after the stop ${ctx.program.stop}`); },
  },
  stop: { kind: "decl", args: [data("number")], once: true },
});

test("B1b: the overridden call's check sees the record so far, so an override its text would accept is accepted", () => {
  assert.deepEqual(errors(run(() => early("dg").surface(30).stop(40))), [], "the text builds: no stop yet when the surface is checked");
  const r = run(() => early("dg").surface(50).stop(40), { args: { "dg.surface#0:0": 30 } });
  assert.deepEqual(errors(r), []);
  assert.deepEqual(r.record.surface, [30]);
});

test("B1b twin: a surface after the stop is still refused, by text and by override", () => {
  assert.deepEqual(errors(run(() => early("dg").stop(40).surface(30))), ["E004"], "the text's refusal");
  assert.deepEqual(errors(run(() => early("dg").stop(40).surface(50), { args: { "dg.surface#0:0": 30 } })), ["E004"]);
});

// B3: a name() argument put in by an override declares its name
const glasses = bench({ glass: { kind: "decl", args: [name("glass"), data("number")] }, fill: { kind: "decl", args: [ref("glass")] } });
const glassFn = () => glasses("dg").glass("bk7", 1.5).glass("sf2", 1.6).fill("sf2");

test("B3: an overridden name() argument that repeats a declared name is B002, as the text is", () => {
  assert.deepEqual(errors(run(() => glasses("dg").glass("bk7", 1.5).glass("bk7", 1.6))), ["B002"], "the text's refusal");
  const r = run(() => glasses("dg").glass("bk7", 1.5).glass("sf2", 1.6), { args: { "dg.glass#1:0": "bk7" } });
  assert.deepEqual(errors(r), ["B002"]);
  assert.equal(r.record, null);
});

test("B3 twin: an overridden name() argument declares the new name and not the old one", () => {
  const r = run(() => glasses("dg").glass("bk7", 1.5).glass("sf2", 1.6).fill("sf5"), { args: { "dg.glass#1:0": "sf5" } });
  assert.deepEqual(errors(r), [], "the new name is declared, so a ref to it resolves");
  assert.deepEqual(Object.keys(r.record.glass), ["bk7", "sf5"]);
  assert.deepEqual(errors(run(glassFn, { args: { "dg.glass#1:0": "sf5" } })), ["B003"], "the name the text held is no longer declared, as in the text .glass(\"sf5\", …).fill(\"sf2\")");
  assert.deepEqual(errors(run(glassFn, { args: { "dg.glass#1:0": "9x" } })), ["B004", "B003"], "a name that is no identifier is B004, as in the text");
});

// The lambda trace: a lambda put in by an override is held to the free-name rule
const garden = gardenGrammar(defineDialect(/** @type {any} */ (gardenDef())));

test("lambda: a lambda put in by an override is held to the free-name rule (B008), as the text is", () => {
  assert.deepEqual(errors(run(() => garden("g").rain((x) => x * k))), ["B008"], "the text's refusal");
  const r = run(() => garden("g").rain((x) => x * 2), { args: { "g.rain:0": "(x) => x * k" } });
  assert.deepEqual(errors(r), ["B008"]);
  assert.equal(r.record, null);
});

test("lambda twin: a lambda override that reads only its own names builds, and the text's lambda is no longer checked", () => {
  const ok = run(() => garden("g").rain((x) => x * 2), { args: { "g.rain:0": "(x) => x * 3" } });
  assert.deepEqual(errors(ok), []);
  assert.equal(ok.record.rain, "(x) => x * 3");
  const fixed = run(() => garden("g").rain((x) => x * k), { args: { "g.rain:0": "(x) => x * 3" } });
  assert.deepEqual(errors(fixed), [], "the text's free name went with the text's lambda");
  assert.equal(siteOf(fixed.record, "arg.g.rain:0").source, "(x) => x * k", "the record still says what the text holds");
});

test("a text the Grammar refuses builds once an override replaces the refused value, as the edited text would", () => {
  const r = run(stoppedFn(30), { args: { "dg.surface#0:0": 45 } });
  assert.deepEqual(errors(r), []);
  assert.deepEqual(r.record.surface, [45]);
  assert.equal(siteOf(r.record, "arg.dg.surface#0:0").source, 30);
});

test("build-time code that reads an overridden param declaration reads the override, as it reads the text", () => {
  const g = bench({ k: { kind: "decl", args: [data("number")] } });
  const fn = ($) => { const b = g("dg").param("n", { value: 2, min: 0, max: 5 }); for (let i = 0; i < $.n; i++) b.k(i); return b; };
  const r = run(fn, { args: { "dg.param#0:1.value": 3 } });
  assert.deepEqual(errors(r), []);
  assert.deepEqual(r.record.k, [0, 1, 2]);
  assert.equal(r.record.params.n.value, 3);
});

// An instance's tag can change after its calls: a later instance of a construct that comes earlier in record order
// takes the name. The override still lands on the call the built record's address names.
const twoKinds = bench({}, {
  lens: { parent: "bench", opens: [name()], slots: { k: { kind: "decl", args: [data("number", { max: 100 })] } } },
  stop: { parent: "bench", opens: [name()], slots: { k: { kind: "decl", args: [data("number", { max: 100 })] } } },
});
const renumbered = () => twoKinds("dg").stop("a").k(1).lens("a").k(2);

test("an address names the call the built record gives it, though an instance made later took the tag", () => {
  const plain = run(renumbered).record;
  assert.equal(siteOf(plain, "arg.a.k#0:0").value, 2, "the lens comes first in record order, so it is 'a'");
  assert.equal(siteOf(plain, "arg.a~2.k#0:0").value, 1, "and the stop is 'a~2'");
  const lensK = run(renumbered, { args: { "a.k#0:0": 7 } });
  assert.deepEqual(errors(lensK), []);
  assert.deepEqual([lensK.record.lens[0].k, lensK.record.stop[0].k], [[7], [1]]);
  assert.deepEqual([siteOf(lensK.record, "arg.a.k#0:0").value, siteOf(lensK.record, "arg.a.k#0:0").source], [7, 2]);
  const stopK = run(renumbered, { args: { "a~2.k#0:0": 9 } });
  assert.deepEqual([stopK.record.lens[0].k, stopK.record.stop[0].k], [[2], [9]]);
  assert.deepEqual(errors(run(renumbered, { args: { "a~2.k#0:0": 900 } })), ["B004"], "and its bounds refuse there");
  const both = run(renumbered, { args: { "a.k#0:0": 7, "a~2.k#0:0": 9 } });
  assert.deepEqual([both.record.lens[0].k, both.record.stop[0].k], [[7], [9]]);
  assert.throws(() => run(renumbered, { args: { "a~3.k#0:0": 1 } }), TypeError);
});

test("callGlue's override is applied at the call too: a later call's check, a duplicate name, and their twins", () => {
  const glue = (fn) => () => compose("w").part(fn());
  const codes = (c) => c.composition.check().filter((d) => d.severity === "error").map((d) => d.code);
  assert.ok(codes(callGlue(glue(stoppedFn()), "workbench.js", { args: { "dg.surface#0:0": 30 } })).includes("E003"));
  assert.deepEqual(codes(callGlue(glue(stoppedFn()), "workbench.js", { args: { "dg.surface#0:0": 45 } })), []);
  const two = () => glasses("dg").glass("bk7", 1.5).glass("sf2", 1.6);
  assert.ok(codes(callGlue(glue(two), "workbench.js", { args: { "dg.glass#1:0": "bk7" } })).includes("B002"));
  assert.deepEqual(codes(callGlue(glue(two), "workbench.js", { args: { "dg.glass#1:0": "sf5" } })), []);
  const renum = callGlue(glue(renumbered), "workbench.js", { args: { "a.k#0:0": 7 } });
  assert.deepEqual(renum.composition.build().parts.find((p) => p.name === "dg").record.lens[0].k, [7]);
  assert.throws(() => callGlue(glue(renumbered), "workbench.js", { args: { "a~3.k#0:0": 1 } }), TypeError);
});

test("the Program's code runs once for an override, and a second time only when an instance made later took a tag", () => {
  let calls = 0;
  const counted = (fn) => ($) => { calls++; return fn($); };
  const mounted = bench({ k: { kind: "decl", args: [data("number")] }, stop: { kind: "decl", args: [data("number")], once: true } }, {
    mount: { parent: "bench", opens: [name()], record: "calls", slots: { ring: { kind: "decl", args: [data("number")] }, lock: { kind: "decl", args: [data("boolean")], once: true } } },
  });
  const fn = () => mounted("dg").param("n", { value: 1 }).k(1).k(2).stop(3).mount("m").ring(4).lock(true).ring(5).mount("n").ring(6);
  for (const [address, value] of [["dg.k#1:0", 9], ["dg.stop:0", 9], ["dg.param#0:1.value", 9], ["m.ring#1:0", 9], ["m.lock#0:0", false], ["n.ring#0:0", 9]]) {
    calls = 0;
    const r = run(counted(fn), { args: { [address]: value } });
    assert.equal(siteOf(r.record, `arg.${address}`).value, value, address);
    assert.equal(calls, 1, `${address}: one run of the Program's code`);
  }
  calls = 0;
  run(counted(renumbered), { args: { "a~2.k#0:0": 9 } });
  assert.equal(calls, 2, "the stop was 'a' when its call was made: found after the code ran, and placed by call order in a second run");
  calls = 0;
  assert.throws(() => run(counted(fn), { args: { "dg.k#7:0": 1 } }), TypeError);
  assert.equal(calls, 1, "an address no call reaches is refused after one run");
});

test("only a Program made while the glue's function runs takes callGlue's overrides", () => {
  const made = stoppedFn()();
  assert.throws(() => callGlue(() => compose("w").part(made), "workbench.js", { args: { "dg.surface#0:0": 45 } }), TypeError, "a part built outside the function is not reached");
  assert.deepEqual(made.build().surface, [50], "and it is left as its text made it");
});
