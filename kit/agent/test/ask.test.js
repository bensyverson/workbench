// A request from the person to the end of it, over a stand-in `sample`: what is sent, what is shown, how each error code
// ends it, undo, and what another workbench does to it. On examples/survey and examples/views.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequests, failureOf, SAMPLE_FAILURES } from "../ask.js";
import { ENV, opened, sources } from "./fixture.js";

const README = await readFile(new URL("../../workbench/README.md", import.meta.url), "utf8");
const settle = (ms = 20) => new Promise((r) => setTimeout(r, ms));
/** Code that changes the survey's declared reach, a text that builds. */
const EDIT = `return await wb.edit('"reach", { value: 6', '"reach", { value: 7');`;

/**
 * A stand-in `sample` that follows the contract's cancel: the promise rejects `cancelled`, with what had streamed.
 * @param {(call: { input: string, options: any, say: (text: string) => void, evaluate: (code: string) => Promise<string> }) => Promise<any>} script
 */
function scripted(script) {
  /** @type {Array<{ input: string, options: any }>} */
  const calls = [];
  const sample = (/** @type {string} */ input, /** @type {any} */ options = {}) => {
    calls.push({ input, options });
    let streamed = "";
    const say = (/** @type {string} */ text) => { if (!options.signal?.aborted) { const delta = text.slice(streamed.length); streamed = text; options.onText?.({ text, delta }); } };
    const evaluate = (/** @type {string} */ code) => Promise.resolve(options.tools[0].execute({ code }, { signal: options.signal }));
    const cancelled = new Promise((_, reject) => options.signal?.addEventListener("abort", () => reject({ code: "cancelled", message: "stopped", ...(streamed ? { text: streamed } : {}) })));
    return Promise.race([script({ input, options, say, evaluate }), cancelled]);
  };
  return { sample, calls };
}

/** @param {string} [text] */
const answered = (text = "Done.") => scripted(async ({ say }) => { say(text); return { text, truncated: false }; });
/** A script that never settles by itself. */
const forever = () => new Promise(() => {});

/** @param {ReturnType<typeof scripted>} s @param {Awaited<ReturnType<typeof opened>>} [bench] */
async function on(s, bench) {
  const b = bench ?? await opened();
  /** @type {string[]} */
  const logged = [];
  let changes = 0;
  const requests = createRequests({ core: b.core, env: ENV, sample: s.sample, readme: async () => README, onChange: () => { changes += 1; }, log: (/** @type {string} */ m) => logged.push(m) });
  /** The request in front, which the test knows there is. */
  const req = () => /** @type {NonNullable<typeof requests.state.request>} */ (requests.state.request);
  return { b, requests, logged, changes: () => changes, req };
}

test("a workbench file open: the box is shown and can ask", async () => {
  const { requests } = await on(answered());
  assert.equal(requests.state.shown, true);
  assert.equal(requests.state.canAsk, true);
  assert.equal(requests.state.request, null);
});

test("nothing open, and a preset, show no box", async () => {
  const b = await opened();
  const { requests, changes } = await on(answered(), b);
  await b.core.openPreset("rover", "examples/scout.js");
  assert.equal(requests.state.shown, false);
  assert.equal(requests.state.canAsk, false);
  assert.ok(changes() > 0);
  const given = await sources("survey");
  b.core.add(given);
  await b.core.open();
  assert.equal(requests.state.shown, true);
});

test("the call is the prompt of the workbench and the one tool, with a signal, at the default tier and never cached", async () => {
  const s = answered();
  const { requests, req } = await on(s);
  await requests.ask("  make the rover faster  ");
  assert.equal(s.calls.length, 1);
  const { input, options } = s.calls[0];
  assert.match(input, /## The person's request\n\nmake the rover faster\n$/);
  assert.match(input, /rover\("scout"\)/);
  assert.deepEqual(options.tools.map((/** @type {any} */ t) => t.name), ["eval"]);
  assert.ok(options.signal instanceof AbortSignal);
  assert.equal(typeof options.onText, "function");
  assert.deepEqual(Object.keys(options).sort(), ["onText", "signal", "tools"]);
  assert.equal(req().words, "make the rover faster");
  assert.deepEqual([req().phase, req().answer, req().notice, req().steps.length, req().canUndo], ["done", "Done.", null, 0, false]);
});

test("each request has its own number, so a page can tell one from the next", async () => {
  const { requests, req } = await on(answered());
  await requests.ask("one");
  const first = req().id;
  await requests.ask("one");
  assert.notEqual(req().id, first);
});

test("an empty request sends nothing", async () => {
  const s = answered();
  const { requests } = await on(s);
  await requests.ask("   \n ");
  assert.equal(s.calls.length, 0);
  assert.equal(requests.state.request, null);
});

test("each eval call is a step, the text changes, and the answer streams", async () => {
  /** @type {string[]} */
  const seen = [];
  /** @type {() => string} */
  let shownAnswer = () => "";
  const s = scripted(async ({ say, evaluate }) => {
    await evaluate("return wb.source().length;");
    await evaluate(EDIT);
    say("I made");
    seen.push(shownAnswer());
    say("I made the reach 7.");
    return { text: "I made the reach 7.", truncated: false };
  });
  const { b, requests, req, changes } = await on(s);
  shownAnswer = () => req().answer;
  await requests.ask("reach 7");
  assert.deepEqual(seen, ["I made"]);
  assert.deepEqual(req().steps.map((/** @type {any} */ x) => [x.changed, x.error]), [[false, false], [true, false]]);
  assert.equal(req().steps[1].code, EDIT);
  assert.match(req().steps[1].result, /"ok":true/);
  assert.match(String(b.core.text), /"reach", \{ value: 7/);
  assert.deepEqual([req().phase, req().answer, req().applied, req().canUndo], ["done", "I made the reach 7.", 1, true]);
  assert.ok(changes() >= 4);
});

test("an answer cut short says so", async () => {
  const { requests, req } = await on(scripted(async () => ({ text: "Half", truncated: true })));
  await requests.ask("x");
  assert.equal(req().truncated, true);
  assert.equal(req().answer, "Half");
});

test("one request at a time", async () => {
  const s = scripted(forever);
  const { requests, req } = await on(s);
  const first = requests.ask("one");
  assert.equal(requests.state.canAsk, false);
  await requests.ask("two");
  await settle();
  assert.equal(s.calls.length, 1);
  assert.equal(req().words, "one");
  assert.equal(req().phase, "running");
  requests.stop();
  await first;
  assert.equal(requests.state.canAsk, true);
});

test("Stop aborts the signal, keeps the partial answer, says nothing, and offers undo of what was done", async () => {
  /** @type {(code: string) => Promise<string>} */
  let later = async () => "";
  const s = scripted(async ({ say, evaluate }) => {
    later = evaluate;
    await evaluate(EDIT);
    say("Working on");
    return forever();
  });
  const { b, requests, req } = await on(s);
  const done = requests.ask("reach 7");
  await settle(300);
  requests.stop();
  await done;
  assert.equal(s.calls[0].options.signal.aborted, true);
  assert.deepEqual([req().phase, req().answer, req().notice, req().canUndo], ["stopped", "Working on", null, true]);
  const text = b.core.text;
  await later(`return await wb.edit('"reach", { value: 7', '"reach", { value: 9');`);
  assert.equal(b.core.text, text);
});

test("a write still running when Stop is pressed is counted before the request ends", async () => {
  const s = scripted(async ({ evaluate }) => {
    evaluate(`const r = await wb.edit('"reach", { value: 6', '"reach", { value: 7'); await new Promise(() => {}); return r;`);
    return forever();
  });
  const { b, requests, req } = await on(s);
  const done = requests.ask("reach 7");
  await settle(500);
  requests.stop();
  await done;
  assert.match(String(b.core.text), /"reach", \{ value: 7/);
  assert.deepEqual([req().steps.length, req().applied, req().canUndo], [1, 1, true]);
});

test("Stop before the guide has come sends nothing", async () => {
  const s = answered();
  const b = await opened();
  /** @type {(text: string) => void} */
  let give = () => {};
  const requests = createRequests({ core: b.core, env: ENV, sample: s.sample, readme: () => new Promise((r) => { give = r; }), onChange: () => {} });
  const done = requests.ask("x");
  requests.stop();
  give(README);
  await done;
  assert.equal(s.calls.length, 0);
  assert.equal(requests.state.request?.phase, "stopped");
  assert.equal(requests.state.request?.notice, null);
});

test("Stop ends a request whose guide never comes, and the next one can be asked", async () => {
  const s = answered();
  const b = await opened();
  let hang = true;
  const requests = createRequests({ core: b.core, env: ENV, sample: s.sample, readme: () => (hang ? new Promise(() => {}) : Promise.resolve(README)), onChange: () => {} });
  requests.ask("x");
  requests.stop();
  await settle();
  assert.equal(requests.state.request?.phase, "stopped");
  assert.equal(requests.state.canAsk, true);
  assert.equal(s.calls.length, 0);
  hang = false;
  await requests.ask("again");
  assert.equal(requests.state.request?.phase, "done");
  assert.equal(s.calls.length, 1);
});

test("a guide that cannot be fetched, and a prompt over the cap, are said and nothing is sent", async () => {
  const s = answered();
  const b = await opened();
  let fail = true;
  const requests = createRequests({ core: b.core, env: ENV, sample: s.sample, readme: async () => { if (fail) throw new Error("the guide is 404"); return README; }, onChange: () => {} });
  await requests.ask("x");
  assert.equal(requests.state.request?.phase, "failed");
  assert.match(String(requests.state.request?.notice), /the guide is 404/);
  assert.equal(requests.state.canAsk, true);
  fail = false;
  await requests.ask("y".repeat(300_000));
  assert.match(String(requests.state.request?.notice), /over the 262144/);
  assert.equal(s.calls.length, 0);
  await requests.ask("a new try");
  assert.equal(requests.state.request?.phase, "done");
  assert.equal(s.calls.length, 1);
});

const CODES = {
  hide: ["not_granted", "sampling_disabled", "not_declared", "capability_disabled", "capability_removed", "tools_unavailable"],
  tell: ["rate_limited", "session_expired", "image_rejected", "refused", "empty_completion", "invalid_json", "upstream_error"],
  silent: ["cancelled"],
  bug: ["invalid_request", "prompt_too_large", "transform_error", "queue_overflow", "images_unavailable"],
};

test("every SampleErrorCode is mapped, and an unknown one is an upstream_error", () => {
  const listed = Object.values(CODES).flat();
  assert.equal(listed.length, 19);
  assert.deepEqual(Object.keys(SAMPLE_FAILURES).sort(), [...listed].sort());
  for (const [act, codes] of Object.entries(CODES)) for (const code of codes) assert.equal(failureOf({ code, message: "m" }).act, act, code);
  for (const odd of [{ code: "new_code" }, new Error("thrown"), null, "text"]) {
    assert.deepEqual(failureOf(odd), failureOf({ code: "upstream_error" }));
  }
});

// the change must not be left with no word of it and no Undo in reach
test("a code that hides the feature after a change keeps that request, its undo and a notice, and asks no more", async () => {
  for (const code of CODES.hide) {
    const s = scripted(async ({ evaluate }) => { await evaluate(EDIT); throw { code, message: "no" }; });
    const { b, requests, req } = await on(s);
    await requests.ask("reach 7");
    assert.deepEqual([requests.state.shown, requests.state.gone, requests.state.canAsk], [true, true, false], code);
    assert.deepEqual([req().phase, req().canUndo], ["failed", true], code);
    assert.match(String(req().notice), /Claude is no longer available here\..*changed the text/, code);
    await requests.ask("again");
    assert.equal(s.calls.length, 1, code);
    await requests.undo();
    assert.equal(b.core.text, b.text, code);
    assert.deepEqual([requests.state.shown, requests.state.canAsk, req().undone], [true, false, true], code);
    b.core.add(await sources("views"));
    await b.core.open();
    assert.deepEqual([requests.state.shown, requests.state.request], [false, null], code);
  }
});

test("a code that hides the feature takes the box away for the view", async () => {
  for (const code of CODES.hide) {
    const b = await opened();
    const { requests } = await on(scripted(async () => { throw { code, message: "no" }; }), b);
    await requests.ask("x");
    assert.equal(requests.state.shown, false, code);
    assert.equal(requests.state.canAsk, false, code);
    assert.equal(requests.state.request, null, code);
  }
  const b = await opened();
  const { requests } = await on(scripted(async () => { throw { code: "not_granted", message: "no" }; }), b);
  await requests.ask("x");
  b.core.add(await sources("views"));
  await b.core.open();
  assert.equal(requests.state.shown, false);
});

test("a code the person is told of keeps the box and the partial answer", async () => {
  /** @type {string[]} */
  const said = [];
  for (const code of CODES.tell) {
    const partial = code === "refused" ? {} : { text: "Partly" };
    const { requests, req, logged } = await on(scripted(async ({ say }) => { say("Partly"); throw { code, message: "developer words", ...partial }; }));
    await requests.ask("x");
    assert.equal(requests.state.shown, true, code);
    assert.equal(requests.state.canAsk, true, code);
    assert.equal(req().phase, "failed", code);
    assert.equal(req().answer, code === "refused" ? "" : "Partly", code);
    const notice = String(req().notice);
    assert.ok(notice && !notice.includes("developer words"), code);
    assert.deepEqual(logged, [], code);
    said.push(notice);
  }
  assert.equal(new Set(said).size, said.length, "each code has its own words");
});

test("a usage limit is said as one", () => {
  assert.notEqual(failureOf({ code: "rate_limited", reason: "usage_limit" }).notice, failureOf({ code: "rate_limited" }).notice);
  assert.match(String(failureOf({ code: "rate_limited", reason: "usage_limit" }).notice), /usage limit/);
});

test("cancelled from the platform says nothing", async () => {
  const { requests, req } = await on(scripted(async () => { throw { code: "cancelled", message: "m", text: "So far" }; }));
  await requests.ask("x");
  assert.deepEqual([req().phase, req().answer, req().notice], ["stopped", "So far", null]);
});

test("a page bug is said with its code, and its message goes to the log", async () => {
  for (const code of CODES.bug) {
    const { requests, req, logged } = await on(scripted(async () => { throw { code, message: "developer words" }; }));
    await requests.ask("x");
    assert.equal(requests.state.shown, true, code);
    assert.equal(req().phase, "failed", code);
    assert.ok(String(req().notice).includes(code), code);
    assert.ok(logged.some((m) => m.includes("developer words")), code);
  }
});

test("a failure after a change still offers undo", async () => {
  const { b, requests, req } = await on(scripted(async ({ evaluate }) => { await evaluate(EDIT); throw { code: "rate_limited", message: "m" }; }));
  await requests.ask("reach 7");
  assert.equal(req().canUndo, true);
  await requests.undo();
  assert.equal(b.core.text, b.text);
});

test("Undo this request takes back all its steps, once", async () => {
  const s = scripted(async ({ evaluate }) => {
    await evaluate(EDIT);
    await evaluate(`return await wb.edit('"speed", { value: 30', '"speed", { value: 60');`);
    return { text: "Done.", truncated: false };
  });
  const { b, requests, req } = await on(s);
  await requests.ask("two changes");
  assert.equal(req().applied, 2);
  const undoing = requests.undo();
  assert.equal(req().undoing, true);
  assert.equal(requests.state.canAsk, false);
  await undoing;
  assert.equal(b.core.text, b.text);
  assert.deepEqual([req().undone, req().undoing, req().canUndo, req().undoWhy], [true, false, false, null]);
  assert.equal(requests.state.canAsk, true);
});

test("an undo that is refused says why and changes nothing", async () => {
  const { b, requests, req } = await on(scripted(async ({ evaluate }) => { await evaluate(EDIT); return { text: "Done.", truncated: false }; }));
  await requests.ask("reach 7");
  await b.core.apply(String(b.core.text).replace('"speed", { value: 30', '"speed", { value: 44'));
  const mine = b.core.text;
  await requests.undo();
  assert.equal(b.core.text, mine);
  assert.match(String(req().undoWhy), /changed since/);
  assert.deepEqual([req().undone, req().canUndo], [false, true]);
});

test("there is nothing to undo while a request runs, or when it changed nothing", async () => {
  const running = await on(scripted(async ({ evaluate }) => { await evaluate(EDIT); return forever(); }));
  const done = running.requests.ask("reach 7");
  await settle(400);
  assert.equal(running.req().canUndo, false);
  await running.requests.undo();
  assert.match(String(running.b.core.text), /value: 7/);
  running.requests.stop();
  await done;
  const nothing = await on(answered());
  await nothing.requests.ask("why?");
  await nothing.requests.undo();
  assert.deepEqual([nothing.req().canUndo, nothing.req().undone], [false, false]);
});

test("another workbench opened: the request is aborted and dropped, and writes nothing to it", async () => {
  /** @type {(code: string) => Promise<string>} */
  let later = async () => "";
  const s = scripted(async ({ evaluate, say }) => { later = evaluate; say("Looking"); return forever(); });
  const { b, requests } = await on(s);
  const done = requests.ask("x");
  await settle(50);
  b.core.add(await sources("views"));
  await b.core.open();
  assert.equal(s.calls[0].options.signal.aborted, true);
  assert.equal(requests.state.request, null);
  assert.equal(requests.state.shown, true);
  assert.equal(requests.state.canAsk, true);
  const text = b.core.text;
  await later(`return await wb.edit(".dot({ r: 10", ".dot({ r: 14");`);
  await done;
  assert.equal(b.core.text, text);
  assert.equal(requests.state.request, null, "the old request's end does not bring it back");
});

test("a finished request is dropped when another workbench is opened", async () => {
  const { b, requests } = await on(answered());
  await requests.ask("x");
  b.core.add(await sources("views"));
  await b.core.open();
  assert.equal(requests.state.request, null);
});

test("nothing is asked while a workbench is loading", async () => {
  const s = answered();
  const { b, requests } = await on(s);
  const loading = b.core.open();
  assert.equal(requests.state.canAsk, false);
  await requests.ask("x");
  await loading;
  assert.equal(s.calls.length, 0);
  assert.equal(requests.state.canAsk, true);
});

test("dispose aborts what runs and stops listening", async () => {
  const s = scripted(forever);
  const { requests, changes } = await on(s);
  const done = requests.ask("x");
  await settle(50);
  requests.dispose();
  await done;
  assert.equal(s.calls[0].options.signal.aborted, true);
  const before = changes();
  requests.stop();
  assert.equal(changes(), before);
});

test("it serves a workbench that is not the survey: examples/views", async () => {
  const s = scripted(async ({ input, evaluate }) => {
    assert.match(input, /views-fixture/);
    await evaluate(`return await wb.edit(".dot({ r: 10", ".dot({ r: 14");`);
    return { text: "The second dot is larger.", truncated: false };
  });
  const bench = await opened("views");
  const { b, requests, req } = await on(s, bench);
  await requests.ask("make the second dot larger");
  assert.equal(req().phase, "done");
  assert.match(String(b.core.text), /r: 14/);
  await requests.undo();
  assert.equal(b.core.text, b.text);
});
