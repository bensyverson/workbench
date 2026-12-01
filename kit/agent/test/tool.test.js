// The one eval tool: what it returns, what it changes and what it refuses.
import { test } from "node:test";
import assert from "node:assert/strict";
import { opened, toolOn } from "./fixture.js";
import { MAX_RESULT_BYTES } from "../format.js";

const settle = (ms = 20) => new Promise((r) => setTimeout(r, ms));
/** Code that changes the survey's declared reach, a text that builds. */
const EDIT = `return await wb.edit('"reach", { value: 6', '"reach", { value: 7');`;
const BREAK = `return await wb.edit(".part(log)", ".part(nope)");`;
/** `v` as a literal in eval code. @param {unknown} v */
const lit = (v) => JSON.stringify(v);

test("the tool is one eval tool that takes code", async () => {
  const { tool } = toolOn(await opened());
  assert.equal(tool.name, "eval");
  assert.deepEqual(tool.inputSchema, { type: "object", properties: { code: { type: "string", description: tool.inputSchema.properties.code.description } }, required: ["code"] });
  assert.match(tool.description, /\bwb\b/);
  assert.ok(new TextEncoder().encode(JSON.stringify(tool.inputSchema)).length < 4096);
});

test("it returns what the code returns, after what it logged", async () => {
  const t = toolOn(await opened());
  assert.equal(await t.run("return 1 + 2;"), "3");
  assert.equal(await t.run("return 'as it is';"), "as it is");
  assert.equal(await t.run("return { a: [1, 2] };"), '{"a":[1,2]}');
  assert.equal(await t.run("console.log('one', { b: 2 }); console.warn('two'); return 3;"), 'logs:\none {"b":2}\nwarn: two\n---\n3');
  assert.equal(await t.run("await 0;"), "(nothing was returned or logged; the text in force did not change)");
  assert.equal(await t.run("console.log('only')"), "logs:\nonly");
});

test("it prints what JSON cannot hold", async () => {
  const t = toolOn(await opened());
  assert.equal(await t.run("return [NaN, -Infinity, 10n, new Map([[1, 2]]), new Set([3]), new Float64Array([4])];"), '["NaN","-Infinity","10",[[1,2]],[3],[4]]');
  assert.equal(await t.run("return { p: wb.show(), f: () => 1 };"), '{"p":"[a Promise: await it]","f":"[a function]"}');
  assert.equal(await t.run("const a = {}; a.a = a; return a;"), "[a value that holds itself cannot be printed]");
});

test("a thrown error is returned with its line in the code", async () => {
  const t = toolOn(await opened());
  assert.equal(await t.run("const a = 1;\nconst b = 2;\nthrow new Error('no');"), "Error: no\n  at line 3 of your code");
  assert.match(await t.run("\nreturn wb.nope();"), /^TypeError: .*nope.*\n {2}at line 2 of your code$/);
  assert.match(await t.run("console.log('before');\nthrow 'bare';"), /^logs:\nbefore\n---\nError: bare/);
});

test("an error a wb call throws is placed at the call's line, before or after an await", async () => {
  const t = toolOn(await opened());
  assert.match(await t.run("\n\nawait wb.edit('absent text', 'x');"), /^Error: wb\.edit: .* occurs 0 times.*\n {2}at line 3 of your code$/s);
  assert.match(await t.run("await 0;\nawait wb.run({ frames: 2 });"), /\n {2}at line 2 of your code$/);
});

test("code that does not parse did not run", async () => {
  const t = toolOn(await opened());
  const out = await t.run("const = 1;");
  assert.match(out, /^SyntaxError: /);
  assert.match(out, /the code did not run/);
  assert.match(await t.tool.execute({}), /takes \{ code \}/);
});

test("a text that builds replaces the one in force, as one undo step, and the step says so", async () => {
  const b = await opened();
  const t = toolOn(b);
  const out = await t.run(EDIT);
  assert.equal(JSON.parse(out).ok, true, out);
  assert.match(String(b.core.text), /"reach", \{ value: 7/);
  assert.equal(b.core.canUndo, true);
  assert.deepEqual(t.steps, [{ code: EDIT, result: out, error: false, changed: true, applied: 1 }]);
  await b.core.undo();
  assert.equal(b.core.text, b.text);
});

test("a text that does not build changes nothing, and returns its diagnostics with their lines", async () => {
  const b = await opened();
  const t = toolOn(b);
  const run = b.core.run;
  const listed = b.core.diagnostics();
  const out = JSON.parse(await t.run(BREAK));
  assert.equal(out.ok, false);
  const line = b.text.slice(0, b.text.indexOf(".part(log)")).split("\n").length;
  assert.ok(out.diagnostics.some((/** @type {any} */ d) => d.code && d.line === line && d.text), JSON.stringify(out));
  assert.equal(b.core.text, b.text);
  assert.equal(b.core.canUndo, false);
  assert.equal(b.core.run, run);
  assert.deepEqual(b.core.diagnostics(), listed, "the person's list does not gain the agent's refused tries");
  assert.deepEqual([t.steps[0].changed, t.steps[0].applied, t.steps[0].error], [false, 0, false]);
});

test("apply takes the whole text; the same text again changes nothing", async () => {
  const b = await opened();
  const t = toolOn(b);
  const next = b.text.replace('"speed", { value: 30', '"speed", { value: 40');
  assert.equal(JSON.parse(await t.run(`return await wb.apply(${lit(next)});`)).ok, true);
  assert.equal(b.core.text, next);
  assert.equal(JSON.parse(await t.run(`return await wb.apply(wb.source());`)).ok, true);
  assert.deepEqual(t.steps.map((s) => s.applied), [1, 0]);
  assert.match(await t.run("await wb.apply({ text: 'x' });"), /^Error: wb\.apply takes the whole new text/);
});

test("edit wants its text exactly once, and puts the replacement in as written", async () => {
  const b = await opened();
  const t = toolOn(b);
  assert.match(await t.run("await wb.edit('.part(', '.part(');"), /occurs 3 times/);
  assert.match(await t.run("await wb.edit('', 'x');"), /^Error: wb\.edit/);
  assert.match(await t.run("await wb.edit('a');"), /^Error: wb\.edit/);
  await t.run(`await wb.edit('"Survey"', '"$& $1"');`);
  assert.match(String(b.core.text), /\.title\("\$& \$1"\)/);
});

test("writes started together are done in turn, so neither is lost", async () => {
  const b = await opened();
  const t = toolOn(b);
  await t.run(`await Promise.all([wb.edit('"reach", { value: 6', '"reach", { value: 7'), wb.edit('"speed", { value: 30', '"speed", { value: 31')]);`);
  assert.match(String(b.core.text), /value: 7/);
  assert.match(String(b.core.text), /value: 31/);
  assert.equal(t.steps[0].applied, 2);
});

test("a write nobody awaited is still done before the call returns", async () => {
  const b = await opened();
  const t = toolOn(b);
  const out = await t.run(`wb.edit('"reach", { value: 6', '"reach", { value: 7');`);
  assert.equal(out, "(nothing was returned or logged; the text in force changed)");
  assert.match(String(b.core.text), /value: 7/);
  assert.deepEqual([t.steps[0].changed, t.steps[0].applied], [true, 1]);
});

test("an error after a change says the text had changed", async () => {
  const b = await opened();
  const t = toolOn(b);
  const out = await t.run(`await wb.edit('"reach", { value: 6', '"reach", { value: 7');\nthrow new Error("after");`);
  assert.match(out, /Error: after/);
  assert.match(out, /the text in force was changed by this call before the error/);
  assert.equal(t.steps[0].changed, true);
});

test("a workbench whose text does not build is fixed by an apply", async () => {
  const b = await opened("survey", (text) => text.replace(".part(log)", ".part(nope)"));
  const t = toolOn(b);
  assert.equal(b.core.status, "unbuilt");
  const out = JSON.parse(await t.run(`return await wb.edit(".part(nope)", ".part(log)");`));
  assert.equal(out.ok, true, JSON.stringify(out));
  assert.equal(b.core.status, "running");
});

test("a result over the size is cut, with advice to return less", async () => {
  const t = toolOn(await opened());
  const out = await t.run("return '\\n'.repeat(100000);");
  assert.ok(new TextEncoder().encode(JSON.stringify(out)).length <= MAX_RESULT_BYTES);
  assert.match(out, /cut: \d+ of 100000 characters\. Return less/);
  const wide = await t.run("return 'é𝄞'.repeat(40000);");
  assert.ok(new TextEncoder().encode(JSON.stringify(wide)).length <= MAX_RESULT_BYTES);
  assert.ok(wide.isWellFormed(), "no character is cut in two");
});

test("code that takes too long is given up on, and can change nothing afterward", async () => {
  const b = await opened();
  const t = toolOn(b, { timeoutMs: 30 });
  const out = await t.run(`await new Promise((r) => setTimeout(r, 60));\nawait wb.edit('"reach", { value: 6', '"reach", { value: 7');`);
  assert.match(out, /^Error: the code ran past 0\.03 s/);
  assert.match(out, /a loop that never awaits cannot be stopped/);
  await settle(80);
  assert.equal(b.core.text, b.text);
  assert.equal(t.steps[0].error, true);
});

test("after an abort, apply and edit refuse", async () => {
  const b = await opened();
  const abort = new AbortController();
  const t = toolOn(b, { signal: abort.signal });
  abort.abort();
  assert.match(await t.run(EDIT), /^Error: the request was stopped/);
  assert.equal(b.core.text, b.text);
});

test("an abort while a call runs returns it, and its later write is refused", async () => {
  const b = await opened();
  const t = toolOn(b);
  const abort = new AbortController();
  const out = t.run(`await new Promise((r) => setTimeout(r, 40));\nawait wb.edit('"reach", { value: 6', '"reach", { value: 7');`, { signal: abort.signal });
  setTimeout(() => abort.abort(), 5);
  assert.match(await out, /^Error: the request was stopped/);
  await settle(80);
  assert.equal(b.core.text, b.text);
});

test("another workbench opened since the request began is not written", async () => {
  const b = await opened();
  const t = toolOn(b);
  await b.core.open();
  assert.match(await t.run(EDIT), /another workbench was opened/);
  assert.equal(b.core.text, b.text);
});

test("a text the person changed while the agent's was building is not written over", async () => {
  const b = await opened();
  const t = toolOn(b);
  const theirs = b.text.replace('"Survey"', '"Mine"');
  const mine = t.run(EDIT);
  await b.core.apply(theirs);
  assert.match(await mine, /the text changed while this one was building/);
  assert.equal(b.core.text, theirs);
});

test("the whole request is undone in one call, and not once the person has changed the text", async () => {
  const b = await opened();
  const t = toolOn(b);
  await t.run(EDIT);
  await t.run(`await wb.edit('"speed", { value: 30', '"speed", { value: 31');`);
  assert.deepEqual(await t.undoRequest(), { ok: true });
  assert.equal(b.core.text, b.text);
  assert.deepEqual(await t.undoRequest(), { ok: true }, "nothing left to undo");
  assert.equal(b.core.text, b.text);

  await t.run(EDIT);
  await b.core.apply(String(b.core.text).replace('"Survey"', '"Mine"'));
  const after = await t.undoRequest();
  assert.equal(after.ok, false);
  assert.match(String(!after.ok && after.why), /changed since/);
  assert.match(String(b.core.text), /Mine/);
});

test("a request whose steps have the person's between them is not undone as one", async () => {
  const b = await opened();
  const t = toolOn(b);
  await t.run(EDIT);
  await b.core.apply(String(b.core.text).replace('"Survey"', '"Mine"'));
  await t.run(`await wb.edit('"speed", { value: 30', '"speed", { value: 31');`);
  assert.equal((await t.undoRequest()).ok, false);
  assert.match(String(b.core.text), /value: 31/);
});

const PAIRS = [['"reach", { value: 6', '"reach", { value: 7'], ['"speed", { value: 30', '"speed", { value: 31']];

test("edit takes a list of pairs, applied in order as one write", async () => {
  const b = await opened();
  const t = toolOn(b);
  const out = JSON.parse(await t.run(`return await wb.edit(${lit(PAIRS)});`));
  assert.equal(out.ok, true, JSON.stringify(out));
  assert.equal(b.core.text, b.text.replace(PAIRS[0][0], PAIRS[0][1]).replace(PAIRS[1][0], PAIRS[1][1]));
  assert.equal(t.steps[0].applied, 1);
  await b.core.undo();
  assert.equal(b.core.text, b.text, "one undo step");

  const chained = [['"Survey"', '"First"'], ['"First"', '"$& $1"']];
  await t.run(`await wb.edit(${lit(chained)});`);
  assert.match(String(b.core.text), /\.title\("\$& \$1"\)/, "a pair reads the text the pairs before it left");
});

test("pairs that only build together are one edit", async () => {
  const b = await opened();
  const t = toolOn(b);
  const rename = [["const log = tally", "const book = tally"], [".part(log)", ".part(book)"], ["log.frame.c", "book.frame.c"], ["log.in.mark", "book.in.mark"], ["log.in.left", "book.in.left"], ["log.view.plate", "book.view.plate"]];
  const out = JSON.parse(await t.run(`return await wb.edit(${lit(rename)});`));
  assert.equal(out.ok, true, JSON.stringify(out));
  assert.equal(t.steps[0].applied, 1);
});

test("a pair that does not occur exactly once at its turn changes nothing, and is named", async () => {
  const b = await opened();
  const t = toolOn(b);
  for (const [pairs, wanted] of /** @type {Array<[string[][], RegExp]>} */ ([
    [[PAIRS[0], ["absent text", "x"]], /^Error: wb\.edit: pair 2 of 2: "absent text" occurs 0 times.*after the pairs before it/s],
    [[[".part(", "x"], PAIRS[0]], /^Error: wb\.edit: pair 1 of 2: .*occurs 3 times/],
    [[PAIRS[0], PAIRS[0]], /^Error: wb\.edit: pair 2 of 2: .*occurs 0 times/],
    [[['"Survey"', '"reach", { value: 7'], PAIRS[0], ['"reach", { value: 7', "x"]], /^Error: wb\.edit: pair 3 of 3: .*occurs 2 times/],
  ])) {
    assert.match(await t.run(`await wb.edit(${lit(pairs)});`), wanted);
    assert.equal(b.core.text, b.text);
  }
  assert.equal(b.core.canUndo, false);
});

test("a list that is not pairs is refused, naming the pair", async () => {
  const b = await opened();
  const t = toolOn(b);
  for (const [args, wanted] of /** @type {Array<[string, RegExp]>} */ ([
    ["[]", /^Error: wb\.edit takes .*\[find, replace\]/],
    [`[${lit(PAIRS[0])}, ["a"]]`, /^Error: wb\.edit: pair 2 of 2 is not \[find, replace\]/],
    [`[${lit(PAIRS[0])}, ["", "x"]]`, /^Error: wb\.edit: pair 2 of 2 is not \[find, replace\]/],
    ["[['a', 1]]", /^Error: wb\.edit: pair 1 of 1 is not \[find, replace\]/],
    ["['a', 'b']", /^Error: wb\.edit: pair 1 of 2 is not \[find, replace\]/],
    [`[${lit(PAIRS[0])}], "x"`, /^Error: wb\.edit takes/],
  ])) {
    assert.match(await t.run(`await wb.edit(${args});`), wanted, args);
    assert.equal(b.core.text, b.text);
  }
});

test("the pairs are those given at the call, whatever the code does with the list after", async () => {
  const b = await opened();
  const t = toolOn(b);
  await t.run(`const pairs = ${lit(PAIRS)}; const done = wb.edit(pairs); pairs[0][1] = "broken("; pairs.length = 1; await done;`);
  assert.match(String(b.core.text), /"reach", \{ value: 7/);
  assert.match(String(b.core.text), /"speed", \{ value: 31/);
});

test("there is no tool without a workbench file to change", async () => {
  const b = await opened();
  const { createCore } = await import("../../core/core.js");
  const { ENV } = await import("./fixture.js");
  const { createEvalTool } = await import("../tool.js");
  const empty = createCore({ env: ENV, requestFrame: () => 0, createSession: () => { throw new Error("no run"); } });
  assert.throws(() => createEvalTool({ core: empty, env: ENV }), /no workbench file/);
  await b.core.openPreset("rover", "examples/scout.js");
  assert.throws(() => createEvalTool({ core: b.core, env: ENV }), /no workbench file/);
});
