// The boot capability's pieces without a browser: the token comparison, the damage, the probe's page, the fixtures. The real
// thing is prerelease/boot.prerelease.js. The one test that needs a `wb` build skips without one.
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { gunzipSync, gzipSync } from "node:zlib";
import vm from "node:vm";
import { ROOT } from "../../page.js";
import { findWb } from "../../text/bound.js";
import { DAMAGES, corrupt } from "../corrupt.js";
import { FIXTURES } from "../fixtures.js";
import { headlessPanes } from "../headless.js";
import { BLANK } from "../known.js";
import { COULD_NOT_START, instrument } from "../probe.js";
import { compare, matches, show, tokensOfMarkup, tokensOfRows } from "../tokens.js";

/** A page as `wb bundle` writes the core: gzip, base64, in `#wb-wasm`. */
const WASM = Buffer.concat([Buffer.from([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]), Buffer.alloc(200, 7)]);
const page = `<!doctype html><html><head><title>t</title></head><body><div id="wb-root"></div><script id="wb-wasm" type="text/plain" data-encoding="gzip">${gzipSync(WASM).toString("base64")}</script><script>1</script></body></html>`;

test("tokensOfMarkup reads tags, attributes, entities and the text between, and drops close tags", () => {
  const t = tokensOfMarkup('<div class="a" data-x="1&amp;2">\n  Fern &amp; Kettle\n  <span>b</span>\n  <line x1="0" y2="1.5"></line><br/>\n</div>');
  assert.deepEqual(t, [
    { kind: "tag", tag: "div", attrs: { class: "a", "data-x": "1&2" } },
    { kind: "text", text: "Fern & Kettle" },
    { kind: "tag", tag: "span", attrs: {} },
    { kind: "text", text: "b" },
    { kind: "tag", tag: "line", attrs: { x1: "0", y2: "1.5" } },
    { kind: "tag", tag: "br", attrs: {} },
  ]);
});

test("tokensOfMarkup refuses a tag it cannot read", () => {
  assert.throws(() => tokensOfMarkup("a <1 b"), /no tag at/);
});

test("tokensOfRows: markup when the first row opens a tag, else one text a row; blank rows are dropped", () => {
  assert.equal(tokensOfRows(["<svg>", "  <g></g>", "</svg>"]).markup, true);
  const panel = tokensOfRows(["n = 1", "  ", "m  =   2"]);
  assert.equal(panel.markup, false);
  assert.deepEqual(panel.tokens, [{ kind: "text", text: "n = 1" }, { kind: "text", text: "m = 2" }]);
});

test("matches: text is equal, an element needs every printed attribute and may carry more", () => {
  /** @type {import("../tokens.js").Token} */
  const want = { kind: "tag", tag: "rect", attrs: { x: "1" } };
  assert.equal(matches(want, { kind: "tag", tag: "rect", attrs: { x: "1", "data-wb": "z" } }), true);
  assert.equal(matches(want, { kind: "tag", tag: "rect", attrs: { x: "2" } }), false);
  assert.equal(matches(want, { kind: "tag", tag: "g", attrs: { x: "1" } }), false);
  assert.equal(matches(want, { kind: "text", text: "x" }), false);
  assert.equal(matches({ kind: "text", text: "a" }, { kind: "text", text: "a" }), true);
  assert.equal(matches({ kind: "text", text: "a" }, { kind: "tag", tag: "a", attrs: {} }), false);
});

test("compare finds the first difference, names both counts, and passes equal sequences", () => {
  /** @type {import("../tokens.js").Token[]} */
  const a = [{ kind: "text", text: "1" }, { kind: "tag", tag: "b", attrs: {} }, { kind: "text", text: "2" }];
  assert.deepEqual(compare(a, a), { ok: true });
  const c = compare(a, [{ kind: "text", text: "1" }, { kind: "tag", tag: "b", attrs: {} }, { kind: "text", text: "3" }]);
  assert.ok(!c.ok && c.at === 2 && c.wantCount === 3 && c.gotCount === 3);
  const tags = compare([{ kind: "tag", tag: "g", attrs: {} }, { kind: "text", text: "1" }], [{ kind: "tag", tag: "g", attrs: {} }, { kind: "text", text: "2" }]);
  assert.ok(!tags.ok && tags.at === 1 && show(tags.want) === '"1"' && show(tags.got) === '"2"');
  const short = compare([{ kind: "tag", tag: "g", attrs: {} }, { kind: "tag", tag: "g", attrs: {} }], [{ kind: "tag", tag: "g", attrs: {} }]);
  assert.ok(!short.ok && short.at === 1 && short.got === null && short.wantCount === 2 && short.gotCount === 1);
});

test("compare textsOnly drops the page's elements and holds each text to its row; markup joins a split text run", () => {
  /** @type {import("../tokens.js").Token[]} */
  const rows = [{ kind: "text", text: "a b" }, { kind: "text", text: "c" }];
  /** @type {import("../tokens.js").Token[]} */
  const dom = [{ kind: "tag", tag: "div", attrs: {} }, { kind: "text", text: "a b" }, { kind: "tag", tag: "div", attrs: {} }, { kind: "text", text: "c" }];
  assert.deepEqual(compare(rows, dom, { textsOnly: true }), { ok: true });
  assert.equal(compare(rows, dom).ok, false);
  const split = compare([{ kind: "tag", tag: "p", attrs: {} }, { kind: "text", text: "ab cd" }], [{ kind: "tag", tag: "p", attrs: {} }, { kind: "text", text: "ab" }, { kind: "text", text: "cd" }]);
  assert.deepEqual(split, { ok: true });
});

test("corrupt damages the core three ways and keeps the rest of the page", () => {
  for (const damage of DAMAGES) {
    const bad = corrupt(page, damage);
    assert.ok(bad.includes('<div id="wb-root"></div>') && bad.endsWith("</html>"), damage);
    const body = /id="wb-wasm"[^>]*>([^<]*)</.exec(bad)?.[1] ?? "";
    assert.notEqual(body, gzipSync(WASM).toString("base64"), damage);
    if (damage === "not-gzip") assert.throws(() => gunzipSync(Buffer.from(body, "base64")), damage);
    if (damage === "bad-magic") assert.deepEqual([...gunzipSync(Buffer.from(body, "base64")).subarray(0, 4)], [..."notw"].map((c) => c.charCodeAt(0)));
    if (damage === "truncated") assert.equal(gunzipSync(Buffer.from(body, "base64")).length, WASM.length >> 1);
  }
});

test("corrupt refuses a page with no core or an ungzipped one", () => {
  assert.throws(() => corrupt("<html></html>", "not-gzip"), /no <script id="wb-wasm">/);
  assert.throws(() => corrupt(page.replace(' data-encoding="gzip"', ""), "not-gzip"), /not gzipped/);
});

test("every known record names a damage the test makes", () => {
  for (const damage of BLANK.keys()) assert.ok(DAMAGES.includes(damage), damage);
  for (const why of BLANK.values()) assert.match(why, /leaf [A-Za-z0-9]{6}\b/);
});

test("instrument puts a Worker watch at the head and the probe and its result element before </body>, both valid script", () => {
  const out = instrument(page, { panes: ["p"], deadlineMs: 1000, quietMs: 10, expect: "boot" });
  const head = out.indexOf("<script>(function head");
  assert.ok(head > out.indexOf("<head>") && head < out.indexOf("<title>"), "the watch runs first");
  const result = out.indexOf('<pre id="result">');
  assert.ok(result > out.indexOf("<script>1</script>") && result < out.lastIndexOf("</body>"), "the probe runs after the page's script");
  assert.ok(out.includes(`"couldNotStart":${JSON.stringify(COULD_NOT_START)}`) && out.includes('"panes":["p"]'));
  for (const m of out.matchAll(/<script>([^]*?)<\/script>/g)) new vm.Script(m[1]);
});

test("instrument works on a page with no head or no body tag", () => {
  const out = instrument("<div></div>", { panes: [], deadlineMs: 1, quietMs: 1, expect: "error" });
  assert.ok(out.startsWith("<script>") && out.includes('<pre id="result">'));
});

test("the fixtures exist, are named once, and the numeric one holds the wide-integer and float corners it says it does", () => {
  assert.equal(new Set(FIXTURES.map((f) => f.name)).size, FIXTURES.length);
  for (const f of FIXTURES) {
    assert.ok(existsSync(join(ROOT, f.bench)), f.bench);
    for (const p of f.packages) assert.ok(existsSync(join(ROOT, p, "wb-package.json")), p);
    assert.ok(f.panes.length > 0 && f.why.length > 20, f.name);
  }
  assert.ok(FIXTURES.some((f) => f.name === "numeric"));
  assert.ok(FIXTURES.length >= 3, "a 64-bit-heavy fixture and two non-game workbenches");
});

const wb = findWb();
test("wb run prints the numeric fixture with its 64-bit and float corners exact", { skip: wb ? false : "no wb binary: build one (cargo build --release -p wb-cli) or set WB_BIN" }, async () => {
  const numeric = /** @type {import("../fixtures.js").Fixture} */ (FIXTURES.find((f) => f.name === "numeric"));
  const panes = await headlessPanes(/** @type {string} */ (wb), numeric);
  const board = panes.get("board");
  assert.ok(board && !board.markup);
  const text = board.tokens.map((t) => (t.kind === "text" ? t.text : "")).join("\n");
  for (const want of ["9223372036854775807", "-9223372036854775808", "18446744073709551615", "0.30000000000000004", "9223372036854776000", "0.33333334", "-inf", "nan"]) assert.ok(text.includes(want), want);
  assert.equal(board.tokens.length, 13);
});
