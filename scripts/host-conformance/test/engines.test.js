import { test } from "node:test";
import assert from "node:assert/strict";
import { probeEngine } from "../engines.js";
import { lineOf, runSleepy } from "../sleepy.js";
import { forEachEngine, skipFor } from "../testing.js";

const html = { html: "<p>x</p>" };

/**
 * A fake `sleepy`: answers `query` and `console` the way the real one prints them.
 * @param {{ text?: string, state?: string, messages?: object[], hits?: object[], fail?: string }} s
 */
function fakeSleepy(s) {
  /** @type {string[][]} */
  const calls = [];
  const exec = async (/** @type {string} */ _file, /** @type {string[]} */ args) => {
    calls.push(args);
    if (s.fail) throw new Error(s.fail);
    if (args[0] === "query") return JSON.stringify(s.hits ?? [{ attributes: { id: "result", "data-done": s.state ?? "ok" }, text: s.text ?? "42", visible: true }]);
    return JSON.stringify({ droppedMessages: 0, messages: s.messages ?? [] });
  };
  return { exec, calls };
}

test("sleepy: reads the text with query and the console with console, both waiting for data-done", async () => {
  const f = fakeSleepy({ text: "42", messages: [{ level: "log", text: "hi" }, { level: "error", text: "boom" }, { level: "warn", text: "careful" }] });
  const got = await runSleepy(html, { binary: "/bin/sh", selector: "#out" }, f.exec);
  assert.deepEqual(got, { engine: "sleepy", text: "42", failed: false, console: [{ level: "error", text: "boom" }, { level: "warning", text: "careful" }] });
  assert.deepEqual(f.calls.map((c) => c[0]).sort(), ["console", "query"]);
  for (const c of f.calls) assert.ok(c.includes("#out[data-done]"), `${c[0]} waits for the done flag`);
  assert.ok(!f.calls.some((c) => c[0] === "eval"), "eval is refused in a worktree agent");
});

test("sleepy: data-done=error is a failed page; no match and a sleepy failure throw", async () => {
  const bad = await runSleepy(html, { binary: "/bin/sh" }, fakeSleepy({ state: "error", text: "Error: x" }).exec);
  assert.equal(bad.failed, true);
  await assert.rejects(runSleepy(html, { binary: "/bin/sh" }, fakeSleepy({ hits: [] }).exec), /matched nothing/);
  await assert.rejects(runSleepy(html, { binary: "/bin/sh" }, fakeSleepy({ fail: "budget ran out" }).exec), /budget ran out/);
});

test("sleepy: a missing binary names what to install", async () => {
  await assert.rejects(runSleepy(html, { binary: "/no/such/sleepy" }), /not installed/);
});

test("lineOf keeps errors and warnings only", () => {
  assert.equal(lineOf({ level: "info", text: "x" }), null);
  assert.deepEqual(lineOf({ level: "warn", text: "w" }), { level: "warning", text: "w" });
});

test("probeEngine: ok when the probe page reads back ok, with the engine in the label", async () => {
  const p = await probeEngine("chromium", { binary: "/bin/sh" }, async (engine) => ({ engine, text: "ok", failed: false, console: [] }));
  assert.equal(p.ok, true);
  assert.match(p.ok ? p.label : "", /^chromium/);
});

test("probeEngine: says what is missing when the binary is, and why when the browser will not start or answers wrong", async () => {
  const never = async () => { throw new Error("must not run without a binary"); };
  const missing = await probeEngine("chromium", { binary: "/no/such/chrome" }, never);
  assert.deepEqual(missing.ok, false);
  assert.match(missing.ok ? "" : missing.why, /no Chromium-family browser.*WB_CHROME/);
  const sleepyMissing = await probeEngine("sleepy", { binary: "/no/such/sleepy" }, never);
  assert.match(sleepyMissing.ok ? "" : sleepyMissing.why, /sleepy` is not installed/);
  const broke = await probeEngine("chromium", { binary: "/bin/sh" }, async () => { throw new Error("DevTools port never answered"); });
  assert.match(broke.ok ? "" : broke.why, /could not run the probe page: DevTools port never answered/);
  const wrong = await probeEngine("sleepy", { binary: "/bin/sh" }, async (engine) => ({ engine, text: "running", failed: false, console: [] }));
  assert.match(wrong.ok ? "" : wrong.why, /read back "running"/);
});

test("skipFor: false to run, else a message naming the engine and what is missing", () => {
  assert.equal(skipFor("sleepy", { ok: true, label: "sleepy" }), false);
  assert.match(String(skipFor("chromium", { ok: false, why: "no browser" })), /chromium skipped: no browser/);
});

// forEachEngine registers real tests; the fake probe makes one run and one skip, and the registered runner is checked from outside.
/** @type {string[]} */
const ran = [];
await forEachEngine(
  "registered by the fake probe",
  async (_t, engine) => {
    ran.push(engine.name);
    assert.equal(engine.label, "fake sleepy");
  },
  { probe: async (engine) => (engine === "sleepy" ? { ok: true, label: "fake sleepy" } : { ok: false, why: "fake: no chrome" }) },
);

test("forEachEngine ran the present engine and skipped the absent one (the skipped test never ran its body)", () => {
  assert.deepEqual(ran, ["sleepy"]);
});
