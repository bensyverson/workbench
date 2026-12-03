// A write against what happens while it builds: the request stopped, another workbench opened, the person's own write
// waiting, a build that never ends.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createCore } from "../../core/core.js";
import { createSession } from "../../page/host/session.js";
import { opened, toolOn, ENV } from "./fixture.js";

const settle = (ms = 50) => new Promise((r) => setTimeout(r, ms));
const EDIT = `return await wb.edit('"reach", { value: 6', '"reach", { value: 7');`;
const EDIT2 = `return await wb.edit('"speed", { value: 30', '"speed", { value: 31');`;
/** @param {string} text */
const mine = (text) => text.replace('"Survey"', '"Mine"');

/** A bench whose Core's builds wait while held; the tool's own builds do not. */
async function held() {
  const b = await opened();
  /** @type {Promise<void> | null} */
  let gate = null;
  /** @type {Array<() => void>} */
  const releases = [];
  const env = { ...ENV, importUrl: async (/** @type {string} */ url) => { await gate; return ENV.importUrl(url); } };
  const core = createCore({ env, requestFrame: b.h.requestFrame, createSession });
  core.add({ packages: b.packages, glue: { path: "workbench.js", text: b.text } });
  await core.open();
  return {
    ...b, core,
    hold() { gate = new Promise((r) => { releases.push(r); }); },
    /** What builds from now on does not wait; what waits already still does. */
    pass() { gate = null; },
    async free() { gate = null; for (const r of releases.splice(0)) r(); await settle(); },
  };
}

test("a request is not undone over the person's write that is waiting to apply", async () => {
  const b = await held();
  const t = toolOn(b);
  await t.run(EDIT);
  const theirs = mine(String(b.core.text));
  b.hold();
  const applying = b.core.apply(theirs);
  const undoing = t.undoRequest();
  await settle();
  await b.free();
  await applying;
  const undone = await undoing;
  assert.equal(undone.ok, false);
  assert.match(String(!undone.ok && undone.why), /changed since/);
  assert.equal(b.core.text, theirs);
});

test("a write of the person's between two undone steps stops the undo there", async () => {
  const b = await held();
  const t = toolOn(b);
  await t.run(EDIT);
  await t.run(EDIT2);
  /** @type {Promise<unknown> | null} */
  let applying = null;
  const off = b.core.subscribe((change) => {
    if (change !== "text" || applying || /value: 31/.test(String(b.core.text))) return;
    applying = b.core.apply(mine(String(b.core.text)));
  });
  const undone = await t.undoRequest();
  off();
  await applying;
  assert.equal(undone.ok, false);
  assert.match(String(b.core.text), /"Mine"/);
});

test("a request stopped while the Core builds its write leaves the text, and lists nothing", async () => {
  const b = await held();
  const abort = new AbortController();
  const t = toolOn(b, { signal: abort.signal });
  const listed = b.core.diagnostics();
  const run = b.core.run;
  b.hold();
  const out = t.run(EDIT);
  await settle();
  abort.abort();
  assert.match(await out, /^Error: the request was stopped/);
  assert.doesNotMatch(await out, /changed by this call/);
  await b.free();
  assert.equal(b.core.text, b.text);
  assert.equal(b.core.canUndo, false);
  assert.equal(b.core.run, run);
  assert.deepEqual(b.core.diagnostics(), listed);
  assert.equal(t.steps[0].applied, 0);
});

test("a write waiting behind the person's is dropped when the call runs out of time", async () => {
  const b = await held();
  const t = toolOn(b, { timeoutMs: 100 });
  b.hold();
  const applying = b.core.apply(b.text.replace(".part(log)", ".part(nope)"));
  assert.match(await t.run(EDIT), /^Error: the code ran past/);
  await b.free();
  await applying;
  assert.equal(b.core.text, b.text);
});

test("a write whose workbench is replaced while the Core builds it is refused, not reported as in force", async () => {
  const b = await held();
  const t = toolOn(b);
  b.hold();
  const out = t.run(EDIT);
  await settle();
  // the other load passes the one held, so it is done first
  b.pass();
  await b.core.open();
  await b.free();
  assert.match(await out, /another workbench was opened/);
  assert.equal(b.core.text, b.text);
});

test("a write is refused while another workbench is still loading", async () => {
  const b = await held();
  const t = toolOn(b);
  b.hold();
  const out = t.run(EDIT);
  await settle();
  const opening = b.core.open();
  await b.free();
  await opening;
  assert.match(await out, /another workbench is being opened/);
  assert.equal(b.core.text, b.text);
});

test("a text whose build never ends holds neither the call past a stop nor the writes after it", async () => {
  const b = await opened();
  const t = toolOn(b, { timeoutMs: 200 });
  const never = JSON.stringify(`await new Promise(() => {});\n${b.text}`);
  const within = (/** @type {Promise<unknown>} */ p) => Promise.race([p, settle(2000).then(() => "still pending")]);
  assert.match(String(await within(t.run(`await wb.apply(${never});`))), /^Error: the code ran past/);
  const abort = new AbortController();
  const stopped = t.run(`await wb.apply(${never});`, { signal: abort.signal });
  setTimeout(() => abort.abort(), 20);
  assert.match(String(await within(stopped)), /^Error: the request was stopped/);
  assert.match(String(await within(t.run(`wb.apply(${never}); throw new Error("mine");`))), /^Error: mine/);
  assert.match(String(await within(t.run(EDIT))), /"ok":true/);
  assert.deepEqual(await within(t.undoRequest()), { ok: true });
  assert.equal(b.core.text, b.text);
});

/** The person moves along the timeline with no text edit to cross. @param {Awaited<ReturnType<typeof held>>} b */
const scrubbed = (b) => { const run = /** @type {any} */ (b.core.run); run.scrub(run.snapshot().head); };

test("a write the person's scrub drops while the Core builds it says the timeline moved, not that the text did", async () => {
  const b = await held();
  const t = toolOn(b);
  b.hold();
  const out = t.run(EDIT);
  await settle();
  scrubbed(b);
  await b.free();
  assert.match(await out, /^Error: the timeline was moved while this one was building, so it was dropped/);
  assert.doesNotMatch(await out, /text changed/);
  assert.equal(b.core.text, b.text);
  assert.equal(t.steps[0].applied, 0);
  assert.match(await t.run(EDIT), /"ok": ?true/, "one made after the move is taken");
  assert.notEqual(b.core.text, b.text);
});

test("an undo step the person's scrub drops says the timeline moved, not that the text did, and can be asked again", async () => {
  const b = await held();
  const t = toolOn(b);
  await t.run(EDIT);
  const left = b.core.text;
  b.hold();
  const undoing = t.undoRequest();
  await settle();
  scrubbed(b);
  await b.free();
  const undone = await undoing;
  assert.match(String(!undone.ok && undone.why), /the timeline was moved while a step was being undone/);
  assert.doesNotMatch(String(!undone.ok && undone.why), /changed/);
  assert.equal(b.core.text, left);
  assert.deepEqual(await t.undoRequest(), { ok: true });
  assert.equal(b.core.text, b.text);
});

/** A bench run to `t` seconds, whose tool's own builds wait while held. @param {number} t */
async function slowTool(t) {
  const b = await opened();
  /** @type {Promise<void> | null} */
  let gate = null;
  /** @type {Array<() => void>} */
  const releases = [];
  const env = { ...ENV, importUrl: async (/** @type {string} */ url) => { await gate; return ENV.importUrl(url); } };
  const run = /** @type {any} */ (b.core.run);
  run.page.run.runUntil(t);
  return {
    ...b, run, tool: toolOn(b, { env }),
    hold() { gate = new Promise((r) => { releases.push(r); }); },
    async free() { gate = null; for (const r of releases.splice(0)) r(); await settle(); },
    dropped: () => b.core.diagnostics().filter((d) => d.source === "editor" && /the timeline moved before/.test(d.message)),
  };
}

test("a write still in the agent's own build, or queued behind it, is dropped by a scrub and discards no later history", async () => {
  const b = await slowTool(2);
  b.hold();
  const out = b.tool.run(`return await Promise.all([wb.edit('"reach", { value: 6', '"reach", { value: 7'), wb.edit('"speed", { value: 30', '"speed", { value: 31')]);`);
  await settle();
  b.run.scrub(1);
  await b.free();
  assert.match(await out, /^Error: the timeline was moved while this one was building, so it was dropped/);
  assert.deepEqual([b.core.text, b.run.snapshot().head, b.run.page.run.seconds], [b.text, 2, 1]);
  assert.ok(b.dropped().length >= 1, "the person is told");
  assert.match(await b.tool.run(EDIT), /"ok": ?true/, "one made after the move is taken");
});

test("an undo asked for before a scrub, waiting behind the agent's own write, is dropped", async () => {
  const b = await slowTool(1);
  await b.tool.run(EDIT);
  const left = b.core.text;
  b.run.page.run.runUntil(3);
  b.hold();
  const out = b.tool.run(EDIT2);
  await settle();
  const undoing = b.tool.undoRequest();
  await settle();
  b.run.scrub(2);
  await b.free();
  await out;
  const undone = await undoing;
  assert.match(String(!undone.ok && undone.why), /the timeline was moved while a step was being undone/);
  assert.deepEqual([b.core.text, b.run.snapshot().head], [left, 3]);
  assert.ok(b.dropped().some((d) => /Undo/.test(d.message)), "the person is told");
  assert.deepEqual(await b.tool.undoRequest(), { ok: true }, "asked again, it undoes");
});

test("a throw that cannot be read is still answered", async () => {
  const t = toolOn(await opened());
  for (const code of ["throw Object.create(null);", "throw { get message() { throw 1; } };", "const e = new Error(); e.message = Symbol(); throw e;"]) {
    assert.match(await t.run(code), /^Error: what was thrown cannot be read/, code);
  }
});

test("a request is not undone while another workbench is being opened", async () => {
  const b = await held();
  const t = toolOn(b);
  await t.run(EDIT);
  const left = b.core.text;
  b.hold();
  const opening = b.core.open();
  const undoing = t.undoRequest();
  await settle();
  assert.equal(b.core.text, left);
  await b.free();
  await opening;
  const undone = await undoing;
  assert.equal(undone.ok, false);
  assert.match(String(!undone.ok && undone.why), /being opened/);
});

test("an undo step whose workbench is replaced while it builds says so, not that it undid", async () => {
  const b = await held();
  const t = toolOn(b);
  await t.run(EDIT);
  b.hold();
  const undoing = t.undoRequest();
  await settle();
  b.pass();
  await b.core.open();
  await b.free();
  const undone = await undoing;
  assert.equal(undone.ok, false);
  assert.match(String(!undone.ok && undone.why), /another workbench/);
});

test("a stopped write queued behind another does not let a third run alongside the first", async () => {
  const b = await held();
  const t = toolOn(b);
  b.hold();
  const first = t.run(EDIT);
  await settle();
  const abort = new AbortController();
  const second = t.run(EDIT2, { signal: abort.signal });
  await settle();
  abort.abort();
  assert.match(await second, /^Error: the request was stopped/);
  const third = t.run(EDIT2);
  await settle(200);
  await b.free();
  assert.match(await first, /"ok":true/);
  assert.match(await third, /"ok":true/);
});
