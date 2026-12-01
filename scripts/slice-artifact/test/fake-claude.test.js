// The local stand-in for `window.claude`, run through the real request lifecycle on examples/survey: what each word
// of a request makes it do.
import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequests } from "../../../kit/agent/index.js";
import { findSample } from "../../../kit/page/host/ask-panel.js";
import { ENV, opened } from "../../../kit/agent/test/fixture.js";

const SOURCE = await readFile(new URL("../fake-claude.js", import.meta.url), "utf8");
const README = await readFile(new URL("../../../kit/workbench/README.md", import.meta.url), "utf8");

/** The script run on a stand-in window, as the page runs it. @param {string} [search] */
function claudeOf(search = "") {
  const window = /** @type {{ claude?: any }} */ ({});
  new Function("window", "location", SOURCE)(window, { search: `?delay=0${search}` });
  return window.claude;
}

/** @param {string} words */
async function asking(words) {
  const b = await opened();
  const sample = /** @type {NonNullable<Awaited<ReturnType<typeof findSample>>>} */ (await findSample(claudeOf()));
  const requests = createRequests({ core: b.core, env: ENV, sample, readme: async () => README, log: () => {} });
  const done = requests.ask(words);
  return { b, requests, done, req: () => /** @type {NonNullable<typeof requests.state.request>} */ (requests.state.request) };
}

test("it carries only use, as the platform does", async () => {
  assert.deepEqual(Object.keys(claudeOf()), ["use"]);
  assert.equal(await claudeOf().use("db"), null);
});

test("the query takes sample or its tools away", async () => {
  assert.equal(await findSample(claudeOf("&use=null")), null);
  assert.equal(await findSample(claudeOf("&tools=no")), null);
  assert.ok(await findSample(claudeOf()));
});

test("an ordinary request really changes the survey, in steps, and can be undone", async () => {
  const { b, requests, done, req } = await asking("add a sample and speed up the rover");
  await done;
  assert.equal(req().phase, "done", String(req().notice));
  assert.deepEqual(req().steps.map((s) => [s.changed, s.error]), [[false, false], [true, false], [true, false]]);
  assert.match(String(b.core.text), /worth: 21/);
  assert.match(String(b.core.text), /"speed", \{ value: 60/);
  assert.ok(req().answer);
  await requests.undo();
  assert.equal(b.core.text, b.text);
});

test("break: a text that does not build changes nothing", async () => {
  const { b, done, req } = await asking("break it");
  await done;
  assert.equal(b.core.text, b.text);
  assert.equal(req().phase, "done");
  assert.match(req().steps[0].result, /"ok": ?false/);
});

test("the words for the error codes", async () => {
  const limit = await asking("limit");
  await limit.done;
  assert.match(String(limit.req().notice), /usage limit/);
  const refuse = await asking("refuse");
  await refuse.done;
  assert.deepEqual([refuse.req().phase, refuse.req().answer], ["failed", ""]);
  const bug = await asking("bug");
  await bug.done;
  assert.match(String(bug.req().notice), /invalid_request/);
  const down = await asking("offline");
  await down.done;
  assert.ok(down.req().answer);
  assert.match(String(down.req().notice), /connection/);
  const gone = await asking("gone");
  await gone.done;
  assert.equal(gone.requests.state.shown, false);
});

test("wait: it goes on until Stop", async () => {
  const { requests, done, req } = await asking("wait");
  await new Promise((r) => setTimeout(r, 100));
  assert.equal(req().phase, "running");
  requests.stop();
  await done;
  assert.equal(req().phase, "stopped");
});
