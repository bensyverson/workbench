// A slow workbench stays interactive in the page (leaf UMQGmf, criterion y1o): examples/slow with about 25 s of work an update (a preview of about 15 s),
// longer than the runner's 10 s watchdog, dragged and released in headless WebKit. The run must not be lost (no
// "stopped answering" toast), the main thread must keep its timer, the views must be marked updating while they wait
// (the slider's host not), and the released value must land in the views and the text. Skips where sleepy is missing.
// Needs the sandbox off, a buildable `wb` and the wasm-dev core. `node scripts/slow-probe/probe.js --seconds 60` is the
// minute-long run (y1o's figure), by hand.
import { test } from "node:test";
import assert from "node:assert/strict";
import { findSleepy, probe } from "../probe.js";

const sleepy = findSleepy();

const skip = `slow-probe skipped: examples/slow runs compiled since b748a6be and no longer outlasts the watchdog (leaf Gul247)`;

test("an update longer than the watchdog: a drag and release land the final value with no loss", { skip, timeout: 300_000 }, (t) => {
  const r = probe({ seconds: 25, sleepy: /** @type {string} */ (sleepy) });
  t.diagnostic(JSON.stringify(r));
  assert.equal(r.error, undefined, r.error ?? "");
  assert.deepEqual(r.toasts, [], "the run was never lost");
  assert.equal(r.finalShown, 7, "the released value is the one the views show");
  assert.ok(r.textHasFinal, "and the one the text holds");
  assert.ok(r.previewMs > 10_000, `a preview (${r.previewMs} ms) outlasts the 10 s watchdog, or this proves nothing`);
  assert.ok(r.sawUpdating, "the views waiting on the run were marked updating");
  assert.ok(!r.updatingOnSlider, "the slider's own host was not");
  assert.ok(r.maxGapMs < 1000, `the main thread kept its timer (longest gap ${r.maxGapMs} ms)`);
});
