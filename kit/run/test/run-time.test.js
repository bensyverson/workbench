// What a run accepts as a time and as a checkpoint interval: a run time is at least 0 (an input's stamp already was),
// and a checkpoint interval is above 0, since one of 0 would checkpoint at every instant forever.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun } from "../index.js";
import { bursts, rightAt, ticker, composedFrom } from "./helpers.js";
import { workbench } from "../../workbench/index.js";
import { qText } from "../../define/rational.js";

const fresh = (/** @type {any} */ options = {}) => { const { composed, runtimes } = bursts(); return createRun(composed, { runtimes, ...options }); };
const NEGATIVE = [-1, "-1/2", { n: -1, d: 2 }];

test("a negative time is refused by runUntil, advance, rewind and why(since); 0 and positive times still run", () => {
  for (const t of NEGATIVE) {
    for (const method of ["runUntil", "advance", "rewind"]) assert.throws(() => /** @type {any} */ (fresh())[method](t), /at least 0/, `${method}(${JSON.stringify(t)})`);
    assert.throws(() => fresh().why(undefined, /** @type {any} */ (t)), /at least 0/, `why(${JSON.stringify(t)})`);
  }
  for (const t of [0, "0", { n: 0, d: 1 }, 0.5, "1/2"]) assert.doesNotThrow(() => fresh().runUntil(/** @type {any} */ (t)), `runUntil(${JSON.stringify(t)})`);
  assert.throws(() => fresh().input({ ...rightAt(0), T: -1 }), /at least 0/);
});

test("checkpointEvery must be above 0; a positive interval still runs", () => {
  for (const every of [0, -1, "0", "-1/2", { n: 0, d: 1 }]) {
    assert.throws(() => fresh({ checkpointEvery: every }), /checkpointEvery/, `checkpointEvery ${JSON.stringify(every)}`);
  }
  assert.doesNotThrow(() => fresh({ checkpointEvery: 0.25 }).runUntil(1));
  assert.doesNotThrow(() => fresh({ checkpointEvery: "1/4" }).runUntil(1));
});

test("a float no small-denominator rational approximates is snapped to the nearest microsecond, so a host's slider can seek (D7Pxuk)", () => {
  const tk = ticker("tk", { tick: 1 / 4 });
  const composed = composedFrom(workbench("c").part(tk.part).show("state"));
  const run = createRun(composed, { runtimes: [tk.runtime] });
  assert.doesNotThrow(() => run.runUntil(0.932803702893797));
  assert.equal(qText(run.T), "233201/250000");
  assert.ok(Math.abs(run.seconds - 0.932804) < 1e-9);
  // an exact time keeps its exact form: the snap only catches what the continued fraction could not
  const exact = createRun(composed, { runtimes: [tk.runtime] });
  exact.runUntil(1 / 60);
  assert.equal(qText(exact.T), "1/60");
  // and a refused value still says why
  assert.throws(() => createRun(composed, { runtimes: [tk.runtime] }).runUntil(/** @type {any} */ ("soon")), /is not a time/);
  assert.throws(() => createRun(composed, { runtimes: [tk.runtime] }).runUntil(Infinity), /is not a time/);
});
