// The whole page's boot over the real wasm and a fake DOM, with the core inline (node has no
// Worker, which is the same fallback a browser without blob workers takes): the chrome appears,
// the document opens, the settle timer fires, the result is drawn, the download button asks the
// core for the file, and a panic restarts the core with the text kept.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { readWasm } from "./wasm.mjs";
import { fileURLToPath } from "node:url";
import { El, installDocument } from "./fake-dom.mjs";

const demoPath = fileURLToPath(new URL("../../crates/wb-core/tests/fixtures/demo.bench", import.meta.url));

const until = async (what, f, ms = 20000) => {
  const t = Date.now();
  while (Date.now() - t < ms) { const v = f(); if (v) return v; await new Promise((r) => setTimeout(r, 20)); }
  assert.fail("timed out waiting for " + what);
};

test("the page boots, plots, offers a download and survives a panic", async () => {
  const root = new El("div");
  const wasm = new El("script");
  wasm.textContent = readWasm().toString("base64");
  const docs = new El("script");
  docs.textContent = JSON.stringify([{ name: "demo.bench", text: readFileSync(demoPath, "utf8") }]);
  const doc = installDocument({ "wb-root": root, "wb-wasm": wasm, "wb-docs": docs });
  const downloads = [];
  globalThis.URL.createObjectURL = (b) => { downloads.push(b); return "blob:fake"; };
  globalThis.location = { search: "?trace", hash: "#events" }; // a viewer that drops the query keeps the hash
  globalThis.window = globalThis;
  // `?trace` starts a readout on a repeating timer: unref'd, it cannot hold the process open after a failed wait
  // (node would wait for it forever), however late boot.js starts it.
  const every = globalThis.setInterval;
  globalThis.setInterval = /** @type {any} */ ((/** @type {() => void} */ f, /** @type {number} */ ms) => every(f, ms).unref());
  await import("../boot.js");

  await until("the chrome", () => root.find("select").length === 2);
  assert.equal(doc.listeners.drop.length, 1, "files are listened for once, so a drop is given once");
  await until("the picker's options", () => root.find("option").length >= 3);
  await until("the plot", () => root.find("path").length === 1 && /216 points/.test(root.textContent));
  assert.match(root.textContent, /ok/);

  // `#events`: the editor's events are listed in a panel, and the console can read them.
  const ta0 = root.find("textarea")[0];
  const press = (key, code, keyCode) => { for (const f of ta0.listeners.keydown) f({ key, code, keyCode, isComposing: false, preventDefault() {} }); };
  const panel = () => doc.body.children.find((c) => c.id === "wb-events");
  assert.ok(panel(), "the event log is shown");
  press("q", "KeyQ", 81);
  assert.match(globalThis.wbEvents().at(-1), /keydown key=q code=KeyQ keyCode=81 isComposing=false$/);
  assert.match(panel().find("pre")[0].textContent, /keydown key=q/);
  // Ctrl+Alt+E (Ctrl+Option+E: the layout's key is a dead key there, so the physical key decides) hides it and stops logging, and shows it again.
  const toggle = { key: "Dead", code: "KeyE", keyCode: 69, ctrlKey: true, altKey: true };
  assert.ok(doc.key(toggle).prevented);
  assert.equal(panel(), undefined, "hidden");
  const n = globalThis.wbEvents().length;
  press("r", "KeyR", 82);
  assert.equal(globalThis.wbEvents().length, n, "no line while off");
  assert.ok(!doc.key({ key: "e", code: "KeyE", keyCode: 69, metaKey: true }).prevented, "Cmd+E is not the toggle");
  doc.key(toggle);
  assert.ok(panel(), "shown again");
  press("s", "KeyS", 83);
  assert.match(globalThis.wbEvents().at(-1), /keydown key=s/);
  assert.match(globalThis.wbEvents().at(-2), /keydown key=q/, "the lines from before the hide are kept");
  // The Events button: a way in no keyboard or viewer can take (Option+E is a dead key with some
  // input sources, and the viewer may drop the hash). It is always there and toggles the same log.
  const button = doc.body.children.find((c) => c.id === "wb-events-toggle");
  assert.ok(button && button.tag === "button", "the Events button is on the page");
  button.click();
  assert.equal(panel(), undefined, "the button hides the log");
  press("t", "KeyT", 84);
  assert.doesNotMatch(globalThis.wbEvents().at(-1), /key=t/, "no line while off");
  button.click();
  assert.ok(panel(), "the button shows it again");
  press("u", "KeyU", 85);
  assert.match(globalThis.wbEvents().at(-1), /keydown key=u/);

  // The download button asks the core, which asks for the wasm, and the file reaches the browser.
  root.find("button").find((b) => b.textContent === "Download page").click();
  const file = await until("a download", () => downloads.find((b) => b.type === "text/html"));
  const html = Buffer.from(await file.arrayBuffer()).toString("utf8");
  assert.ok(html.startsWith("<!doctype html>") && html.includes("fn imageZ("), "the page, with the document as it is now");
  assert.ok(doc.body.children.every((c) => c.tag !== "a"), "the temporary link is removed");

  // A panic: the core traps, the page keeps the text (here with a typo in it), starts a fresh
  // core and says why.
  const ta = root.find("textarea")[0];
  const typed = "bench 1\nfn one() -> int { return 1 }\n// kept";
  ta.value = typed;
  const old = root.find("select")[0];
  await globalThis.wbCrash();
  await until("the notice", () => /The core stopped \([\s\S]*crash_for_test[\s\S]*\) and was restarted/.test(root.textContent));
  assert.notEqual(root.find("select")[0], old, "the page was rebuilt by the new core");
  await until("the text back in the new core", () => root.find("textarea")[0].value === typed);
  await until("its result", () => root.find("pre").some((p) => p.textContent === "1"));
  // Stop the trace readout's timer: the next tick sees the readout is gone.
  doc.body.children.find((c) => c.tag === "pre")?.remove();
});
