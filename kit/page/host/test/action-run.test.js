// @ts-nocheck: a stand-in loaded workbench and core.
// Declared actions offered to a person (action-run.js): listing, the context handed, running, delivery and the line
// said. Two non-game packages: a typeface's `.glyphs` file and a synth's `.wav`; an edits action on a lens-like text.
import { test } from "node:test";
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
import { actionsOf, labelOf, contextOf, functionOf, deliver, runDeclared, saveFailure } from "../action-run.js";
import { run } from "../../../define/index.js";
import { HERE } from "../../fixtures/synth-program.js";
import { dataUrl } from "../../test/text-file.js";

// a manifest that checks, whose one trusted module is lens-bench.js
const MANIFEST = readFileSync(new URL("../../../../examples/lens/wb-package.json", import.meta.url), "utf8");
const pkg = (name, actions, extra = {}) => ({
  name, label: name, files: { "wb-package.json": MANIFEST },
  urls: new Map([["lens-bench.js", `mem:${name}/lens-bench.js`]]),
  loaded: { ui: { actions }, data: { "table.json": [1, 2] }, ...extra },
});
const loadedOf = (...parts) => ({
  composed: { parts: parts.map(([name, dialect]) => ({ name, dialect })) },
  packages: [
    pkg("grotesk", { exportGlyphs: { gives: "file", module: "./lens-bench.js", export: "glyphs" } }),
    pkg("synth", { render: { gives: "file", module: "./lens-bench.js", export: "wav" }, tune: { gives: "edits", module: "./lens-bench.js", export: "tune" } }),
    pkg("plain", {}),
  ],
});

test("actionsOf lists each declared action by part, package and name; no actions, no list", () => {
  const all = actionsOf(loadedOf(["face", "grotesk"], ["voice", "synth"], ["bed", "plain"]));
  assert.deepEqual(all.map((a) => [a.id, a.pkg, a.name, a.gives]), [
    ["face/exportGlyphs", "grotesk", "exportGlyphs", "file"],
    ["voice/render", "synth", "render", "file"],
    ["voice/tune", "synth", "tune", "edits"],
  ]);
  assert.deepEqual(actionsOf(loadedOf(["bed", "plain"])), []);
  assert.deepEqual(actionsOf(null), []);
  assert.deepEqual(actionsOf({ composed: null, packages: [] }), []);
});

test("labelOf names the package and the action, and the part only when two parts share the action", () => {
  const one = actionsOf(loadedOf(["voice", "synth"]));
  assert.equal(labelOf(one[0], one), "synth: render");
  const two = actionsOf(loadedOf(["a", "synth"], ["b", "synth"]));
  assert.equal(labelOf(two[0], two), "synth: render (a)");
});

test("contextOf hands the part's record, state, params and the package's data, and no input log", () => {
  const session = { recordOf: (p) => ({ part: p }), page: { run: { state: (p) => ({ s: p }), params: (p) => ({ n: 1 }) } } };
  const [a] = actionsOf(loadedOf(["face", "grotesk"]));
  const ctx = contextOf(a, session, loadedOf(["face", "grotesk"]));
  assert.deepEqual(ctx, { record: { part: "face" }, state: { s: "face" }, params: { n: 1 }, files: { "table.json": [1, 2] } });
});

test("functionOf imports the module as the package names it, and says what is wrong", async () => {
  const loaded = loadedOf(["face", "grotesk"]);
  const [a] = actionsOf(loaded);
  const f = async () => 1;
  const ok = await functionOf(a, loaded, async (url) => { assert.equal(url, "mem:grotesk/lens-bench.js"); return { glyphs: f }; });
  assert.equal(ok.fn, f);
  assert.match((await functionOf(a, loaded, async () => ({}))).error, /exports no function named glyphs/);
  assert.match((await functionOf(a, loaded, async () => { throw new Error("syntax"); })).error, /did not load: syntax/);
  assert.match((await functionOf({ ...a, module: "./nope.js" }, loaded, async () => ({}))).error, /not a module grotesk holds/);
});

const bytes = new Uint8Array([1, 2, 3]);

test("deliver uses the artifact's downloads where there is one, else a Blob link", async () => {
  const saved = [];
  const via = await deliver({ name: "a.wav", type: "audio/wav", bytes }, { downloads: { save: async (r) => { saved.push(r); return { status: "saved" }; } }, link: () => assert.fail("no link") });
  assert.deepEqual(via, { kind: "ok", text: "saved a.wav (3 bytes)" });
  assert.deepEqual([saved[0].filename, [...saved[0].data]], ["a.wav", [1, 2, 3]]);
  const linked = [];
  const blob = await deliver({ name: "a.glyphs", type: "x", bytes }, { downloads: null, link: (f) => linked.push(f.name) });
  assert.deepEqual([blob, linked], [{ kind: "ok", text: "downloaded a.glyphs (3 bytes)" }, ["a.glyphs"]]);
});

test("deliver says why a save did not happen: declined, a type the artifact does not allow, anything else", async () => {
  const rejecting = (code, message = "m") => ({ downloads: { save: async () => { throw { code, message }; } }, link: () => {} });
  const f = { name: "a.wav", type: "x", bytes };
  assert.match((await deliver(f, rejecting("declined"))).text, /declined/);
  const ext = await deliver(f, rejecting("rejected_extension"));
  assert.equal(ext.kind, "error");
  assert.match(ext.text, /\.wav is not one of them/);
  assert.match(saveFailure(f, { code: "weird", message: "boom" }), /\(weird\): boom/);
  const threw = await deliver(f, { downloads: null, link: () => { throw new Error("blocked"); } });
  assert.match(threw.text, /not downloaded: blocked/);
});

const fixture = (fns, { text = null, apply } = {}) => {
  const loaded = loadedOf(["voice", "synth"]);
  const session = { recordOf: () => ({}), page: { run: { state: () => ({}), params: () => ({}) } } };
  return { loaded, o: { core: { loaded, run: session, text, apply }, importModule: async () => fns, downloads: null, link: () => {} } };
};
const [render, tune] = actionsOf(loadedOf(["voice", "synth"]));

test("runDeclared runs a file action and delivers it; a throw is H013 in the line; no run says so", async () => {
  const { o } = fixture({ wav: async () => ({ name: "v.wav", bytes }) });
  assert.deepEqual(await runDeclared(render, o), { kind: "ok", text: "downloaded v.wav (3 bytes)" });
  const bad = fixture({ wav: async () => { throw new Error("diverged"); } });
  const line = await runDeclared(render, bad.o);
  assert.equal(line.kind, "error");
  assert.match(line.text, /^H013 the action threw: diverged/);
  const none = await runDeclared(render, { ...o, core: { loaded: null, run: null } });
  assert.match(none.text, /nothing is running/);
  const missing = fixture({});
  assert.match((await runDeclared(render, missing.o)).text, /^H013 .*exports no function/);
});

test("runDeclared reports progress and a cancelled run", async () => {
  const seen = [];
  const ac = new AbortController();
  const { o } = fixture({ wav: async (c) => { c.progress(0.5); ac.abort(); return { name: "v.wav", bytes }; } });
  const line = await runDeclared(render, { ...o, signal: ac.signal, onProgress: (f) => seen.push(f) });
  assert.deepEqual([line, seen], [{ kind: "cancelled", text: "cancelled" }, [0.5]]);
});

const TEXT = `import { g } from "${HERE}";\nexport default ($) => g("s").op("a", { ratio: 2, level: 0.5 });\n`;

test("runDeclared lands an edits action through the Core's apply, once, from the text it read", async () => {
  const record = run((await import(dataUrl(TEXT))).default).record;
  const calls = [];
  const apply = async (draft, from) => { calls.push([draft, from]); return { ok: true }; };
  const { loaded, o } = fixture({ tune: async () => [{ to: "arg.s.op#0:1.ratio", value: 3 }] }, { text: TEXT, apply });
  loaded.sourceName = "program.js";
  loaded.textUrls = new Set([dataUrl(TEXT)]);
  o.core.run.recordOf = () => record;
  const line = await runDeclared(tune, o);
  assert.deepEqual(line, { kind: "ok", text: "1 edit written to the text: one undo step" });
  assert.equal(calls.length, 1);
  assert.ok(calls[0][0].includes("{ ratio: 3, level: 0.5 }"));
  assert.equal(calls[0][1], TEXT, "stale if the text moved while the action ran");
  const refused = await runDeclared(tune, { ...o, core: { ...o.core, apply: async () => ({ ok: false, diagnostics: [{ code: "H012", message: "does not build" }] }) } });
  assert.deepEqual(refused, { kind: "error", text: "H012 does not build" });
  const none = fixture({ tune: async () => [] }, { text: TEXT, apply });
  none.loaded.sourceName = "program.js";
  none.loaded.textUrls = loaded.textUrls;
  assert.equal((await runDeclared(tune, none.o)).text, "the edits changed nothing");
});

test("an edits action the write-back refuses is that refusal's line, and nothing is applied", async () => {
  const record = run((await import(dataUrl(TEXT))).default).record;
  const { loaded, o } = fixture({ tune: async () => [{ to: "arg.s.op#0:1.nothere", value: 3 }] }, { text: TEXT, apply: async () => assert.fail("not applied") });
  loaded.sourceName = "program.js";
  loaded.textUrls = new Set([dataUrl(TEXT)]);
  o.core.run.recordOf = () => record;
  const line = await runDeclared(tune, o);
  assert.equal(line.kind, "error");
  assert.match(line.text, /^H01[12] /);
});

