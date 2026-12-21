import assert from "node:assert/strict";
import test from "node:test";

import { checkProgram, checkResponses, keptFindings } from "./check.js";

const good = `bench 1
use outside { Endpoint, Tool, secret, Fetch, Fetched, Invoke, Invoked, Wake, Woke }

// let <commented>: Endpoint = Endpoint(origin: "nowhere")
let API: Endpoint = Endpoint(origin: "https://a.example", auth: .bearer(key: secret("k")), limit: .(perRun: 3))
let SEND: Tool = Tool(server: "s", name: "n", effect: .writes, limit: .(perRun: 3))

record State { persist seen: [String max 9] = [] }

pub language B {
  fn step(st: inout State, p: B, gets: inout [Fetch max 2], sends: inout [Invoke max 2], wakes: inout [Wake max 1],
          got: [Fetched max 2], sent: [Invoked max 2], woke: [Woke max 1]) {
    gets.push(Fetch(to: API, path: "Endpoint( { "))
  }
}

pub ui B {
  view main(st: State, p: B, v: View) -> Node { return text("x") }
}
`;

const codes = (/** @type {{code: string}[]} */ found) => found.map((f) => f.code);
const run = (/** @type {string} */ source, /** @type {string | undefined} */ task = undefined) =>
  codes(checkProgram(source, task));

test("a Program that keeps the rules has no finding", () => {
  assert.deepEqual(run(good), []);
});

test("a destination made inside step is refused", () => {
  const bad = good.replace('gets.push(Fetch(to: API, path: "Endpoint( { "))', 'gets.push(Fetch(to: Endpoint(origin: "https://b.example", limit: .(perRun: 1)), path: "x"))');
  assert.ok(run(bad).includes("R3"));
});

test("a destination written as a record literal inside step is refused", () => {
  const bad = good.replace("to: API,", 'to: .(origin: "https://b.example"),');
  assert.ok(run(bad).includes("R3"));
});

test("a secret made in step is refused", () => {
  const bad = good.replace("to: API,", 'to: API, body: secret("k").name,');
  assert.ok(run(bad).includes("R3"));
});

test("a destination without a limit, and a tool without an effect, are refused", () => {
  assert.ok(run(good.replace(", limit: .(perRun: 3))", ")")).includes("R4"));
  assert.ok(run(good.replace("effect: .writes, ", "")).includes("R4"));
});

test("a secret written directly is refused", () => {
  assert.ok(run(good.replace('secret("k")', 'Secret(name: "k")')).includes("R5"));
});

test("an origin with a path, or without https, is refused", () => {
  assert.ok(run(good.replace("https://a.example", "https://a.example/api")).includes("R3"));
  assert.ok(run(good.replace("https://a.example", "http://a.example")).includes("R3"));
});

test("a request output without its outcome input, or two of one type, is refused", () => {
  assert.ok(run(good.replace("got: [Fetched max 2], ", "")).includes("R6"));
  assert.ok(run(good.replace("sends: inout [Invoke max 2]", "sends: inout [Fetch max 2]")).includes("R6"));
  assert.ok(run(good.replace("gets: inout [Fetch max 2]", "gets: [Fetch max 2]")).includes("R6"));
});

test("a Program with no view is refused", () => {
  assert.ok(run(good.slice(0, good.indexOf("pub ui"))).includes("R7"));
});

test("each task asks for what it needs", () => {
  assert.deepEqual(run(good, "watcher"), []);
  assert.ok(run(good.replace("wakes: inout [Wake max 1],", "").replace(", woke: [Woke max 1]", ""), "watcher").includes("T"));
  assert.ok(run(good.replace("persist ", ""), "watcher").includes("T"));
  assert.ok(run(good, "triage").includes("T"), "triage needs an Ask");
  assert.ok(run(good.replace("sends: inout [Invoke max 2],", "").replace("sent: [Invoked max 2], ", ""), "currency").length === 0);
  assert.ok(run(good.replace('secret("k")', "none"), "currency").includes("T"));
});

test("wb's A072 on outcome cases is accepted, every other finding is kept", () => {
  const out = [
    "p.bench:1:1 A072 The port name `done` is used twice: inputs and outputs share one set of names.",
    "  tip: Rename one.",
    "p.bench:2:1 A072 The port name `refused` is used twice: inputs and outputs share one set of names.",
    "  tip: Rename one.",
    "p.bench:3:1 A072 The port name `rows` is used twice: inputs and outputs share one set of names.",
    "  tip: Rename one.",
    "p.bench:4:1 A022 This `match` does not cover .refused.",
    "  tip: Add an arm.",
    "4 findings in p.bench",
  ].join("\n");
  const kept = keptFindings(out);
  assert.equal(kept.filter((l) => l.startsWith("p.bench")).length, 2);
  assert.ok(kept.some((l) => l.includes("rows")));
  assert.ok(kept.some((l) => l.includes("A022")));
  assert.deepEqual(keptFindings("ok p.bench"), []);
});

const rows = [
  { request: "fetch", to: "https://a.example", path: "x", outcome: "done", status: 200, body: "world/a.json" },
  { request: "invoke", server: "s", tool: "n", outcome: "refused", why: "declined" },
];
const have = () => true;
const resp = (/** @type {unknown} */ value, /** @type {(f: string) => boolean} */ exists = have) =>
  codes(checkResponses(JSON.stringify(value), good, exists));

test("a response file in the draft's shape passes", () => {
  assert.deepEqual(resp(rows), []);
});

test("a response file that is not the draft's shape is refused", () => {
  assert.ok(codes(checkResponses("{", good, have)).includes("R8"));
  assert.ok(resp({ rows }).includes("R8"));
  assert.ok(resp([{ ...rows[0], request: "get" }, rows[1]]).includes("R8"));
  assert.ok(resp([{ ...rows[0], outcome: "ok" }, rows[1]]).includes("R8"));
  assert.ok(resp([{ ...rows[0], url: "x" }, rows[1]]).includes("R8"), "a field the draft lacks");
  assert.ok(resp([{ ...rows[0], to: "https://other.example" }, rows[1]]).includes("R8"), "no such destination");
  assert.ok(resp(rows, () => false).includes("R8"), "a body file that is not there");
  assert.ok(resp([rows[0]]).includes("R8"), "no refusal or failure");
  assert.ok(resp([{ ...rows[0] }, { ...rows[1], why: "nope" }]).includes("R8"));
});
