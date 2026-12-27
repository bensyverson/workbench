// A bundled page performs a Program's fetches in a real browser (bench/HOST.md `[host.page-fetch]`,
// project/2026-12-22-page-fetch-slice-design.md), against two loopback servers: one serves the page, one is the API, by
// two names. A key is typed, and then searched for in everything the page said, by a search first shown to find a word
// planted there.
//
// Needs the wasm-dev build `npm test` needs (or WB_WASM) and a Chromium-family browser.

import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { gzipSync } from "node:zlib";
import { forEachEngine } from "../../testing.js";
import { driver } from "../driver.js";
import { program } from "../program.js";

const ROOT = fileURLToPath(new URL("../../../../", import.meta.url));
const PLANTED = "planted-4f1c9a7e2b";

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

/** The bundled page of `source`, by this tree's `wb`. @param {string} source */
async function bundle(source) {
  const wasm = process.env.WB_WASM ?? join(ROOT, "target/wasm32-unknown-unknown/wasm-dev/wb_wasm.wasm");
  assert.ok(existsSync(wasm), `${wasm} is missing: cargo build -p wb-wasm --target wasm32-unknown-unknown --profile wasm-dev`);
  const dir = mkdtempSync(join(tmpdir(), "page-fetch-"));
  try {
    writeFileSync(join(dir, "board.bench"), source);
    await promisify(execFile)("cargo", ["run", "-q", "-p", "wb-cli", "--", "bundle", join(dir, "board.bench"), "--out", join(dir, "page.html"), "--wasm", wasm], { cwd: ROOT });
    return readFileSync(join(dir, "page.html"), "utf8");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

await forEachEngine("a plain page performs a Program's fetches and keeps the key to itself", async (t, engine) => {
  /** What reached the API, in order. @type {{ method: string, host: string, path: string, headers: import("node:http").IncomingHttpHeaders, body: string }[]} */
  const reached = [];
  let page = "";
  let pageOrigin = "";
  const api = await serve((req, res) => {
    let body = "";
    req.on("data", (d) => (body += d));
    req.on("end", () => {
      const path = req.url ?? "";
      reached.push({ method: req.method ?? "", host: req.headers.host ?? "", path, headers: req.headers, body });
      // `/closed` lets no page read it
      const cors = path === "/closed" ? {} : { "access-control-allow-origin": pageOrigin };
      if (req.method === "OPTIONS") return void res.writeHead(204, { ...cors, "access-control-allow-headers": "authorization", "access-control-allow-methods": "GET, POST" }).end();
      if (path === "/redirect") return void res.writeHead(302, { ...cors, location: "/elsewhere" }).end();
      if (path === "/denied") return void res.writeHead(401, cors).end("no");
      // compressed: the browser decodes it before the page's search
      if (path === "/echo") return void res.writeHead(200, { ...cors, "content-type": "text/plain", "content-encoding": "gzip" }).end(gzipSync(`you sent ${req.headers.authorization}`));
      if (path === "/headers") return void res.writeHead(200, { ...cors, "content-type": "text/plain", "content-encoding": "gzip", "x-hidden": "1" }).end(gzipSync("zipped"));
      res.writeHead(200, { ...cors, "content-type": "text/plain" }).end("ok");
    });
  });
  const pages = await serve((_req, res) => res.writeHead(200, { "content-type": "text/html; charset=utf-8" }).end(page));
  pageOrigin = `http://127.0.0.1:${pages.port}`;
  try {
    const play = `<script>(${driver.toString()})(${JSON.stringify(PLANTED)}).then(
      (r) => { window.__r = r; const p = document.createElement("pre"); p.id = "result"; p.textContent = JSON.stringify(r); p.setAttribute("data-done", "done"); document.body.appendChild(p); },
      (e) => { const p = document.createElement("pre"); p.id = "result"; p.textContent = String(e && e.stack || e); p.setAttribute("data-done", "error"); document.body.appendChild(p); });</script>`;
    page = (await bundle(program(api.port, PLANTED))).replace(/<head>/i, () => `<head>${play}`);
    const got = await engine.run({ url: `${pageOrigin}/?events&trace` }, { timeoutMs: 90000 });
    assert.equal(got.failed, false, got.text);
    const r = /** @type {import("../driver.js").Report} */ (JSON.parse(got.text));
    const outcome = (/** @type {string} */ tag) => r.said.replace(/^RES\[|\]END$/g, "").split("|").find((s) => s.startsWith(`${tag} `))?.slice(tag.length + 1) ?? "";
    const at = (/** @type {string} */ path, method = "") => reached.filter((q) => q.path === path && (!method || q.method === method));
    const unread = "failed the server could not be reached, or does not let a page call it";

    await t.test("a read is performed, with nothing of the person's beside it", () => {
      assert.match(outcome("read"), /^done 200 /, r.said);
      assert.equal(at("/open").length, 1);
      const sent = at("/open")[0].headers;
      assert.deepEqual([sent.cookie, sent.referer, sent.authorization, sent.origin], [undefined, undefined, undefined, pageOrigin]);
    });
    await t.test("a redirect is not followed, and the page is not told where it leads", () => {
      assert.match(outcome("redirect"), /^failed the server answered with a redirect/);
      assert.equal(at("/elsewhere").length, 0);
    });
    await t.test("a server that lets no page call it still gets a POST with no header of its own", () => {
      assert.equal(outcome("plain"), `${unread}; it may have been done`);
      assert.equal(outcome("own"), `${unread}; it may have been done`);
      assert.deepEqual(at("/closed").map((q) => [q.method, q.body]).sort(), [["OPTIONS", ""], ["POST", "plain-body"]]);
    });
    await t.test("what the browser would drop or change is not sent", () => {
      for (const [i, name] of ["Date", "DNT", "Via", "Set-Cookie", "Accept-Charset", "Access-Control-Request-Method"].entries()) {
        assert.equal(outcome(`d${i}`), `failed the browser would not send the header \`${name}\` as it is written; nothing was sent`);
      }
      assert.match(outcome("snow"), /`X-Snow`/);
      assert.equal(at("/dropped").length, 0);
      assert.match(outcome("agent"), /^done 200 /);
      assert.notEqual(at("/agent")[0].headers["user-agent"], "mine/1");
    });
    await t.test("a body arrives decoded, with the few headers CORS lets through", () => {
      assert.match(outcome("headers"), /^done 200 /);
      assert.doesNotMatch(outcome("headers"), /x-hidden|content-encoding/);
    });
    await t.test("a write waits for the person's yes and is sent once", () => {
      assert.equal(r.writes, 3, "each write was held");
      assert.match(outcome("write"), /^done 200 /);
      assert.deepEqual(at("/post").map((q) => [q.method, q.body]), [["POST", "entry"]]);
    });
    await t.test("a key typed goes to its own origin alone, is asked again after a 401, and no echo of it is kept", () => {
      assert.equal(r.dialogs.length, 2, r.said);
      assert.deepEqual(r.dialogs.map((d) => [d.focused, d.kept, d.onTop]), [[true, true, true], [true, true, true]], "the dialog has the focus, not its field, keeps it, and is over everything");
      assert.match(r.dialogs[1].text, /refused the last one/);
      assert.match(outcome("me"), /^done 200 /);
      assert.match(outcome("denied"), /^done 401 /);
      assert.match(outcome("again"), /^done 200 /);
      assert.equal(outcome("echo"), "failed the response held the secret");
      const carried = reached.filter((q) => q.headers.authorization);
      assert.ok(carried.length >= 4);
      for (const q of carried) assert.deepEqual([q.host, q.headers.authorization], [`127.0.0.1:${api.port}`, `Bearer ${r.key}`], q.path);
    });
    await t.test("no key pressed in the dialog reaches the core, the run or the page's own keys", () => {
      for (const d of r.dialogs) {
        assert.deepEqual(d.sentByTyping.filter((op) => /event|key$/.test(op) && op !== "livekeyed"), [], d.sentByTyping.join(" "));
        assert.equal(d.eventsOpen, true, "the event log's key did nothing");
      }
    });
    await t.test("the key is nowhere the page keeps or says anything", () => {
      const places = ["messages", "console", "document", "storage", "events", "saved"];
      assert.deepEqual(r.planted, Object.fromEntries(places.map((p) => [p, true])), "the search finds what is there");
      assert.deepEqual(r.found, Object.fromEntries(places.map((p) => [p, false])));
      assert.ok(!got.console.some((l) => l.text.includes(r.key)));
    });
  } finally {
    api.close();
    pages.close();
  }
}, { engines: ["chromium"] });
