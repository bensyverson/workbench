// The key's dialog among a real browser's own focus rules and top layer (bench/HOST.md `[host.page-fetch]`), with
// web/dom.js opening a held write's dialog over it. What it types goes wherever the focus is, as a person's keys do.
//
// Needs a Chromium-family browser.

import assert from "node:assert/strict";
import { createServer } from "node:http";
import { forEachEngine } from "../../testing.js";
import { pageHtml } from "../../page.js";

/** @param {import("node:http").RequestListener} on @returns {Promise<{ port: number, close: () => void }>} */
function serve(on) {
  const server = createServer(on);
  return new Promise((resolve) => {
    server.listen(0, "127.0.0.1", () => {
      const port = /** @type {import("node:net").AddressInfo} */ (server.address()).port;
      resolve({ port, close: () => { server.closeAllConnections(); server.close(); } });
    });
  });
}

await forEachEngine("the key's dialog keeps the person's typing and gives the focus back", async (t, engine) => {
  let page = "";
  const site = await serve((_req, res) => res.writeHead(200, { "content-type": "text/html; charset=utf-8" }).end(page));
  page = pageHtml({
    modules: ["abi.js", "dom.js", "secrets.js"],
    script: `
      const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
      const who = () => { const a = document.activeElement; return !a ? "none" : a.id || a.className || a.tagName; };
      const type = (text) => document.execCommand("insertText", false, text);
      const out = {};
      const secrets = createSecrets({ document, now: () => performance.now() });
      const host = document.createElement("div");
      document.body.appendChild(host);
      const dom = createDom(host, { event() {}, mountEditor() {}, raised: (el, show) => secrets.raise(el, show), sealed: (ev) => secrets.holds(ev) });
      const elsewhere = document.createElement("textarea");
      elsewhere.id = "editor";
      document.body.appendChild(elsewhere);
      const dialog = () => document.querySelector("dialog.wb-secret");
      const field = () => dialog().querySelector("input");
      const press = (label) => [...dialog().querySelectorAll("button")].find((b) => b.textContent === label).click();
      const patches = (ops) => {
        let blob = "";
        const words = [];
        for (const [op, ...args] of ops) {
          words.push(op);
          for (const a of args) {
            if (typeof a === "string") { words.push(blob.length, a.length); blob += a; } else words.push(a);
          }
        }
        dom.apply({ patches: Uint32Array.from(words), str: (o, n) => blob.slice(o, o + n) });
      };

      // the held write's dialog opens while the person types the key
      elsewhere.focus();
      let answered = "no";
      secrets.ask({ file: "a.bench", origin: "https://a.example", secret: "k" }).then((h) => { answered = String(h); });
      out.opened = who();
      field().focus();
      type("half-");
      patches([[OP.CREATE, 5, 0, 0, "div"], [OP.ATTR, 5, "class", "wb-held"], [OP.CREATE, 6, 5, 0, "dialog"], [OP.ATTR, 6, "data-wb-shown", "1"]]);
      out.heldOpen = host.querySelector("dialog").open;
      type("a-key");
      out.typedInto = document.activeElement === field() ? "field" : who();
      out.typed = field().value;
      out.answered = answered;

      // a browser that closes it by itself, at once
      const box = dialog();
      box.close();
      await sleep(50);
      out.reopened = dialog() === box && box.open;
      if (box.requestClose) { box.requestClose(); await sleep(50); }
      out.afterRequest = [!!dialog()?.open, answered];

      // once answered, the focus goes to the held write's dialog, the one modal still open
      await sleep(600);
      press("Not now");
      await sleep(50);
      out.toHeld = document.activeElement === host.querySelector("dialog");

      // and with none open, back where it was
      host.querySelector("dialog").close();
      patches([[OP.REMOVE, 5]]);
      elsewhere.focus();
      secrets.ask({ file: "a.bench", origin: "https://a.example", secret: "other" });
      await sleep(600);
      press("Not now");
      out.after = who();
      done(JSON.stringify(out));
    `,
  });
  try {
    const got = await engine.run({ url: `http://127.0.0.1:${site.port}/` }, { timeoutMs: 30000 });
    assert.equal(got.failed, false, got.text);
    const out = JSON.parse(got.text);
    await t.test("every character typed stays in the field while a write's dialog opens beneath", () => {
      assert.equal(out.heldOpen, true);
      assert.deepEqual([out.typedInto, out.typed, out.answered], ["field", "half-a-key", "no"]);
    });
    await t.test("closed by the browser in its first half second, it is shown again, unanswered", () => {
      assert.equal(out.reopened, true);
      assert.deepEqual(out.afterRequest, [true, "no"]);
    });
    await t.test("the focus goes to the write's dialog that is open, else back where it was", () => {
      assert.equal(out.toHeld, true);
      assert.equal(out.after, "editor");
    });
  } finally {
    site.close();
  }
}, { engines: ["chromium"] });
