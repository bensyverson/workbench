// The shared parts of the outside checks (outside/run.js), on canned `wb run --json` output: no built wb.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { copySources, effectsOf, findCanary, framesOf, namesOf, parseEffect, parseRun, periodOf, plantedSearch, rewriteOrigins, settleFor, timeline, trapsOf, unescapeBench } from "../outside/run.js";

const line = (/** @type {string} */ command, /** @type {object[]} */ rows, /** @type {object} */ extra = {}) => JSON.stringify({ command, rows, status: "ok", ...extra });
const out = [
  line("names", [
    { kind: "name", of: "program", about: "open now", line: "open name=converter" },
    { kind: "name", of: "control", about: "choice members eur, usd", line: "control name=from" },
    { kind: "name", of: "element", about: 'label "Sort it"', line: "press el=desk/3/0" },
  ]),
  line("print", [
    { kind: "text", line: "1 EUR = 1.09 USD", part: "c" },
    { kind: "text", line: "rates: 0 h old", part: "c" },
    { kind: "view", line: "<p>hi</p>", pane: "board" },
  ]),
  line("wait for=1", [{ kind: "effect", port: "asks", request: 'Fetch(to: https://a.example.net, method: .get, path: "/v1", tag: "t")' }]),
  line("expect text=x", [], { status: "error", error: { code: "N015", message: "trap" } }),
  JSON.stringify({ cascaded: 0, failed: 1, ok: 3 }),
].join("\n");

test("parseRun reads the blocks, and leaves the summary out", () => {
  const run = parseRun(out);
  assert.equal(run.blocks.length, 4);
  assert.deepEqual(namesOf(run).controls, [{ name: "from", about: "choice members eur, usd" }]);
  assert.deepEqual(namesOf(run).elements, [{ line: "press el=desk/3/0", label: "Sort it" }]);
  assert.equal(namesOf(run).program, "converter");
});

test("framesOf is one frame a print: its text rows and its view rows", () => {
  const [f] = framesOf(parseRun(out));
  assert.deepEqual(f.text, ["1 EUR = 1.09 USD", "rates: 0 h old"]);
  assert.equal(f.view, "<p>hi</p>");
});

test("timeline places each request before the frame that shows its answer", () => {
  const order = timeline(parseRun([line("wait", [{ kind: "effect", port: "a", request: "Fetch(to: https://a, method: .get)" }]), line("print", [{ kind: "text", line: "x", part: "c" }])].join("\n")));
  assert.deepEqual(order.map((e) => ("frame" in e ? "frame" : e.effect.kind)), ["fetch", "frame"]);
});

test("effectsOf and trapsOf", () => {
  const run = parseRun(out);
  assert.equal(effectsOf(run).length, 1);
  assert.deepEqual(parseEffect(effectsOf(run)[0].request), { kind: "fetch", to: "https://a.example.net", method: "get", path: "/v1", tool: "", server: "", input: "" });
  assert.equal(trapsOf(run).length, 1);
});

test("parseEffect reads a tool call's name, server and input out of Bench text", () => {
  const text = 'Invoke(to: Tool(server: "Support Mail", name: "send_message"), input: "\\{\\"to\\":\\"a@b.c\\"\\}", tag: "s")';
  const got = parseEffect(text);
  assert.equal(got.kind, "invoke");
  assert.equal(got.server, "Support Mail");
  assert.equal(got.tool, "send_message");
  assert.deepEqual(JSON.parse(got.input), { to: "a@b.c" });
  assert.equal(unescapeBench('a\\n\\t\\\\b'), "a\n\t\\b");
});

test("findCanary names every surface that holds the value, and the planted one is always found", () => {
  const surfaces = { stdout: "abc", store: "xxSECRETxx" };
  assert.deepEqual(findCanary("SECRET", surfaces), ["store"]);
  assert.equal(plantedSearch("SECRET", surfaces), true);
  assert.equal(plantedSearch("", surfaces), false);
});

test("copySources takes the Bench and the packages and none of the leg's tools; rewriteOrigins edits the copy alone", () => {
  const leg = mkdtempSync(join(tmpdir(), "outside-leg-"));
  for (const d of ["packages/p", "wb", "bin", "drafts"]) mkdirSync(join(leg, d), { recursive: true });
  writeFileSync(join(leg, "main.bench"), 'let a = "https://a.example.net"');
  writeFileSync(join(leg, "packages/p/p.bench"), "p");
  writeFileSync(join(leg, "packages/p/wb-package.json"), "{}");
  writeFileSync(join(leg, "wb/x.bench"), "docs");
  const { dir, entry } = copySources(leg, join(leg, "main.bench"));
  assert.equal(entry, join(dir, "main.bench"));
  assert.ok(existsSync(join(dir, "packages/p/wb-package.json")));
  assert.ok(!existsSync(join(dir, "wb")));
  assert.equal(rewriteOrigins(dir, { "https://a.example.net": "http://127.0.0.1:9" }).length, 0);
  assert.match(readFileSync(entry, "utf8"), /127\.0\.0\.1:9/);
  assert.match(readFileSync(join(leg, "main.bench"), "utf8"), /a\.example\.net/);
  assert.deepEqual(rewriteOrigins(dir, { "https://b.example.net": "http://127.0.0.1:9" }), ["https://b.example.net"]);
});

test("periodOf reads the clock bench play prints; settleFor covers the tick that asks and the one that hears", () => {
  assert.equal(periodOf("tick 300/1s"), 300);
  assert.equal(periodOf("tick 1/2s"), 0.5);
  assert.equal(periodOf("demand"), 0);
  assert.equal(settleFor(0), 3);
  assert.equal(settleFor(1), 4);
  assert.equal(settleFor(300), 602);
  assert.equal(settleFor(90000), 3600);
});
