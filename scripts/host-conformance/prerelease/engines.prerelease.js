// The driver itself, in each real browser: a trivial page's value and console errors read back, a page that throws comes back
// failed (not hung), a web module joined by the page builder runs, and a page that never finishes is a timeout naming its
// console. Skips per engine with the reason where its browser is absent. Needs the sandbox off.
import assert from "node:assert/strict";
import { pageHtml, webModule } from "../page.js";
import { forEachEngine } from "../testing.js";

await forEachEngine("reads a computed value and the console's errors and warnings back", async (t, engine) => {
  const got = await engine.run({
    html: pageHtml({ script: 'console.log("noise"); console.warn("careful"); console.error("boom"); await new Promise((r) => setTimeout(r, 200)); done(String(6 * 7));' }),
  });
  assert.equal(got.text, "42");
  assert.equal(got.failed, false);
  assert.deepEqual(got.console, [{ level: "warning", text: "careful" }, { level: "error", text: "boom" }]);
  t.diagnostic(engine.label);
});

await forEachEngine("a page that throws ends the run with failed set and the error in the console", async (_t, engine) => {
  const got = await engine.run({ html: pageHtml({ script: 'throw new Error("page broke");' }) });
  assert.equal(got.failed, true);
  assert.match(got.text, /page broke/);
  assert.ok(got.console.some((l) => l.level === "error" && /page broke/.test(l.text)), JSON.stringify(got.console));
});

await forEachEngine("a web module joined by the page builder runs from file://", async (_t, engine) => {
  const version = /const VERSION = (\d+);/.exec(webModule("abi.js"))?.[1];
  assert.ok(version, "web/abi.js declares VERSION");
  const got = await engine.run({ html: pageHtml({ modules: ["abi.js"], script: "done(String(VERSION));" }) });
  assert.equal(got.failed, false, got.text);
  assert.equal(got.text, version);
});

await forEachEngine("a page that never finishes is a timeout error (chromium names the console it saw)", async (_t, engine) => {
  const never = engine.run({ html: '<pre id="result">running</pre><script>console.error("stuck here");</script>' }, { timeoutMs: 3000 });
  await assert.rejects(never, engine.name === "chromium" ? /not marked data-done within 3000 ms; console: error: stuck here/ : /sleepy/);
});
