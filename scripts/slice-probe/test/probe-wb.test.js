import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { pageEnv, runWb } from "../probe-wb.js";
import * as wb from "../../../kit/wb/index.js";
import * as sources from "../../../kit/core/sources.js";
import { renderDiagnostics } from "../../../kit/page/host/view-check.js";
import { ENV } from "../../wb/env.js";

const base = new URL("../../../", import.meta.url).href;

/** The published folder's fetch, from the repository. @param {string} url */
const fetchFn = async (url) => {
  try {
    const bytes = new Uint8Array(await readFile(fileURLToPath(url)));
    return /** @type {any} */ ({ ok: true, arrayBuffer: async () => bytes.buffer });
  } catch { return /** @type {any} */ ({ ok: false, status: 404 }); }
};

/** The probe's page env, in Node: Node cannot import a blob: URL, so modules are data: URLs here. @param {Partial<Parameters<typeof runWb>[0]>} [more] */
const env = (more = {}) => {
  let clock = 0;
  return { base, loadKit: async () => ({ wb, sources, renderDiagnostics }), importModule: ENV.importUrl, makeUrl: ENV.makeUrl, fetchFn, now: () => (clock += 3), sleep: async () => {}, ...more };
};

test("pageEnv is the loader env the kit page makes", async () => {
  /** @type {string[]} */
  const imported = [];
  const made = pageEnv({ base: "https://a.example/x/probe-wb.js", importModule: async (u) => { imported.push(u); return {}; }, renderCheck: renderDiagnostics });
  assert.deepEqual(made.urls, { define: "https://a.example/x/kit/define/index.js", workbench: "https://a.example/x/kit/workbench/index.js" });
  assert.equal(made.renderCheck, renderDiagnostics);
  await made.importUrl("blob:one");
  assert.deepEqual(imported, ["blob:one"]);
  const url = made.makeUrl("export const a = 1;");
  assert.match(url, /^blob:/);
  URL.revokeObjectURL(url);
  // main.js's env is private: this holds the two together
  const main = await readFile(new URL("kit/page/host/main.js", base), "utf8");
  for (const part of ['define: new URL("../../define/index.js", import.meta.url).href', 'workbench: new URL("../../workbench/index.js", import.meta.url).href', 'makeUrl: (text) => URL.createObjectURL(new Blob([text], { type: "text/javascript" }))', "importUrl: importModule", "renderCheck: renderDiagnostics"]) assert.ok(main.includes(part), part);
});

test("runWb opens, plays, checks and shows survey, timing each and telling what came of it", async () => {
  /** @type {Record<string, any>} */
  const out = {};
  /** @type {string[][]} */
  const steps = [];
  await runWb(env(), out, async () => { steps.push(Object.keys(out)); });
  assert.deepEqual(Object.keys(out), ["files", "open", "play", "check", "show"]);
  assert.deepEqual(steps.at(-1), Object.keys(out));
  assert.equal(steps.length, 5, "told after each step, so a step that hangs leaves the earlier ones");
  for (const [name, step] of Object.entries(out)) {
    assert.equal(step.ok, true, `${name}: ${JSON.stringify(step.error)}`);
    assert.ok(step.ms > 0, name);
  }
  assert.deepEqual(out.files.packages, ["site", "rover", "tally", "diagnostics"]);
  assert.deepEqual(out.files.problems, []);
  assert.equal(out.open.built, true);
  assert.deepEqual(out.open.diagnostics, []);
  assert.equal(out.play.exit, 0);
  assert.equal(out.play.played.of, 4);
  assert.equal(out.play.played.cut, null);
  assert.deepEqual(out.play.parts.map((/** @type {any} */ p) => [p.name, p.state]), [["ground", "running"], ["scout", "running"], ["log", "running"]]);
  assert.deepEqual(out.play.state.map((/** @type {any} */ s) => s.part), ["ground", "scout", "log"]);
  assert.ok(out.play.state.every((/** @type {any} */ s) => s.chars > 0));
  assert.deepEqual(out.play.taps.map((/** @type {any} */ t) => t.address), ["ground.out.taken", "ground.out.left", "scout.out.at"]);
  assert.equal(typeof out.play.taps[0].records, "number");
  assert.notEqual(out.play.taps[2].value, undefined);
  assert.equal(out.check.exit, 0);
  assert.equal(out.check.plays, 5);
  assert.equal(out.check.cut, false);
  assert.deepEqual(out.check.packages.map((/** @type {any} */ p) => p.name), ["site", "rover", "tally", "diagnostics"]);
  assert.equal(out.show.built, true);
  assert.deepEqual(out.show.parts, ["ground", "scout", "log"]);
});

test("runWb records a call that throws, and still runs the calls that do not need it", async () => {
  /** @type {Record<string, any>} */
  const out = {};
  await runWb(env({ loadKit: async () => ({ wb: { ...wb, open: async () => { throw new TypeError("no open"); } }, sources, renderDiagnostics }) }), out);
  assert.deepEqual(out.open, { ok: false, ms: out.open.ms, error: { code: "TypeError", message: "no open" } });
  assert.equal("play" in out, false);
  assert.equal(out.check.ok, true);
  assert.equal(out.show.ok, true);
});

test("runWb says when the kit or the files cannot be had", async () => {
  /** @type {Record<string, any>} */
  const noKit = {};
  await runWb(env({ loadKit: async () => { throw new Error("Importing a module script failed"); } }), noKit);
  assert.equal(noKit.files.ok, false);
  assert.match(noKit.files.error.message, /module script/);
  assert.deepEqual(Object.keys(noKit), ["files"]);
  /** @type {Record<string, any>} */
  const noFiles = {};
  await runWb(env({ fetchFn: async () => /** @type {any} */ ({ ok: false, status: 404 }) }), noFiles);
  assert.equal(noFiles.files.ok, false);
  assert.match(noFiles.files.error.message, /404/);
});
