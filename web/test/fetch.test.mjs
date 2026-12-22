// web/fetch.js sends the core's call of a `Fetch` once and says what happened, never what it means (bench/HOST.md
// `[host.page-fetch]`). The `fetch`, `Request` and `Headers` here are fakes that drop and change headers as a
// browser does; the real browser is scripts/host-conformance/fetch.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createFetcher } from "../fetch.js";

const KEY = "k3y-V4LUE-0123456789";
const OTHER = "0ther-V4LUE-9876543210";
const URL_ = "https://a.example/p?q=1";
const AUTH = { header: "Authorization", before: "Bearer ", file: "app.bench", origin: "https://a.example", secret: "a_key" };

const call = (more = {}) => JSON.stringify({ method: "GET", url: URL_, headers: [], body: "", most: 100, ms: 5000, ...more });
const text = (b) => new TextDecoder().decode(b);
const b64 = (s) => Buffer.from(s).toString("base64");

/** The names a browser drops from a request without a word. */
const DROPPED = new Set(["date", "cookie", "host", "via", "dnt", "user-agent"]);

class FakeHeaders {
  constructor() { this.map = new Map(); }
  append(name, value) {
    if (!/^[!#$%&'*+.^_`|~0-9A-Za-z-]+$/.test(name)) throw new TypeError(`bad name ${name}`);
    if ([...value].some((c) => c.codePointAt(0) > 255)) throw new TypeError(`bad value ${value}`);
    const k = name.toLowerCase();
    const trimmed = value.replace(/^[\t\n\r ]+|[\t\n\r ]+$/g, "");
    this.map.set(k, this.map.has(k) ? `${this.map.get(k)}, ${trimmed}` : trimmed);
  }
  get(name) { return this.map.get(name.toLowerCase()) ?? null; }
}

class FakeRequest {
  constructor(url, init) {
    Object.assign(this, init);
    // as the URL parser reads it
    this.url = new URL(url).href;
    const kept = new FakeHeaders();
    for (const [k, v] of init.headers.map) if (!DROPPED.has(k)) kept.map.set(k, v);
    this.headers = kept;
    this.init = init;
  }
}

function response(body = "", { status = 200, headers = [], type = "cors", chunks } = {}) {
  const parts = chunks ?? (body ? [new TextEncoder().encode(body)] : []);
  const state = { cancelled: false };
  let at = 0;
  const reader = {
    read: async () => (at < parts.length ? { done: false, value: parts[at++] } : { done: true }),
    cancel: async () => { state.cancelled = true; },
  };
  return { status, type, headers: new Map(headers), body: { getReader: () => reader }, state, reader };
}

/** A fetcher, the requests it sent, and the page's keys (`held`: by secret's name). */
function make(answer = () => response("hi"), held = { a_key: KEY }) {
  const sent = [];
  const timers = [];
  const refused = [];
  const asked = [];
  const values = { ...held };
  const secrets = {
    value: (file, origin, secret) => { asked.push([file, origin, secret]); return file === "app.bench" && origin === AUTH.origin ? values[secret] ?? null : null; },
    found: (bytes, also) => [...Object.values(values), ...(also ? [also] : [])].some((v) => text(bytes).includes(v)),
    refused: (file, origin, secret, value) => { refused.push([file, origin, secret, value]); delete values[secret]; },
  };
  const fetcher = createFetcher({
    secrets,
    Request: /** @type {any} */ (FakeRequest),
    Headers: /** @type {any} */ (FakeHeaders),
    fetch: /** @type {any} */ (async (/** @type {any} */ request) => { sent.push(request); return answer(request); }),
    setTimer: (fn, ms) => { timers.push({ fn, ms, cleared: false }); return timers.length - 1; },
    clearTimer: (h) => { timers[h].cleared = true; },
  });
  return { fetcher, sent, timers, refused, asked, values };
}

const perform = async (m, more) => m.fetcher.perform(call(more));

test("a call is sent once, as a request that carries nothing of the person's and follows no redirect", async () => {
  const m = make(() => response("hi", { headers: [["content-type", "text/plain"]] }));
  const got = await perform(m, { method: "POST", headers: [["X-Note", " a "], ["x-note", "b"]], body: b64("é!") });
  assert.equal(m.sent.length, 1);
  const r = m.sent[0];
  assert.deepEqual(
    [r.method, r.url, r.mode, r.credentials, r.redirect, r.cache, r.referrerPolicy, r.keepalive, r.integrity],
    ["POST", URL_, "cors", "omit", "manual", "no-store", "no-referrer", undefined, undefined],
  );
  assert.equal(r.headers.get("x-note"), "a, b");
  assert.equal(text(r.init.body), "é!");
  assert.deepEqual(got.reply, { status: 200, headers: [["content-type", "text/plain"]] });
  assert.equal(text(got.body), "hi");
  assert.equal(m.timers[0].ms, 5000);
  assert.equal(m.timers[0].cleared, true);
});

test("a GET and a HEAD are sent with no body", async () => {
  for (const method of ["GET", "HEAD"]) {
    const m = make();
    await perform(m, { method });
    assert.equal(m.sent[0].init.body, undefined);
  }
});

test("the key is put in its header for its file, origin and secret", async () => {
  for (const [auth, name, sentAs] of [[AUTH, "authorization", `Bearer ${KEY}`], [{ ...AUTH, header: "X-Key", before: "" }, "x-key", KEY]]) {
    const m = make();
    await perform(m, { auth });
    assert.equal(m.sent[0].headers.get(name), sentAs);
    assert.deepEqual(m.asked, [["app.bench", "https://a.example", "a_key"]]);
  }
});

test("with no key held nothing is sent, and a key is not put on another origin's request", async () => {
  const none = make(undefined, {});
  assert.deepEqual((await perform(none, { auth: AUTH })).reply, { why: "noKey" });
  assert.equal(none.sent.length, 0);
  const elsewhere = make();
  const got = await perform(elsewhere, { auth: AUTH, url: "https://evil.example/p" });
  assert.deepEqual(got.reply, { why: "unsent", url: true });
  assert.equal(elsewhere.sent.length, 0);
});

test("what the browser would drop or change stops the request, unsent, and is named", async () => {
  for (const [more, reply] of [
    [{ headers: [["Date", "now"]] }, { why: "unsent", header: "Date" }],
    [{ headers: [["X-Ok", "1"], ["X-Note", "snow ☃"]] }, { why: "unsent", header: "X-Note" }],
    [{ headers: [["bad name", "1"]] }, { why: "unsent", header: "bad name" }],
    [{ auth: { ...AUTH, header: "Cookie" } }, { why: "unsent", header: "Cookie" }],
    [{ url: "https://a.example/a/%2e%2e/admin" }, { why: "unsent", url: true }],
  ]) {
    const m = make();
    const got = await perform(m, more);
    assert.deepEqual(got.reply, reply);
    assert.equal(m.sent.length, 0, JSON.stringify(more));
  }
});

test("a User-Agent is let go: the browser's own is sent", async () => {
  const m = make();
  const got = await perform(m, { headers: [["User-Agent", "mine/1"]] });
  assert.equal(got.reply.status, 200);
  assert.equal(m.sent.length, 1);
});

test("no readable reply is unread", async () => {
  const m = make(() => { throw new TypeError(`Failed to fetch with ${KEY}`); });
  const got = await perform(m, { auth: AUTH });
  assert.deepEqual(got.reply, { why: "unread" });
  assert.equal(m.sent.length, 1);
});

test("a redirect is said to be one, and nothing follows it", async () => {
  const m = make(() => response("", { status: 0, type: "opaqueredirect" }));
  assert.deepEqual((await perform(m)).reply, { why: "redirect" });
  assert.equal(m.sent.length, 1);
});

test("a body past the most is cancelled", async () => {
  const chunk = new Uint8Array(40);
  const r = response("", { chunks: [chunk, chunk, chunk, chunk] });
  const m = make(() => r);
  const got = await perform(m);
  assert.deepEqual(got.reply, { why: "tooLarge" });
  assert.equal(got.body.length, 0);
  assert.equal(r.state.cancelled, true);
  const fits = make(() => response("", { chunks: [chunk, chunk, new Uint8Array(20)] }));
  assert.equal((await perform(fits)).body.length, 100);
});

test("one time limit covers the reply and its body, and a body that stops is broken", async () => {
  const never = make(() => new Promise(() => {}));
  const first = never.fetcher.perform(call());
  await new Promise((r) => setImmediate(r));
  never.timers[0].fn();
  assert.deepEqual((await first).reply, { why: "time" });
  assert.equal(never.sent[0].init.signal.aborted, true);

  const stuck = response("");
  stuck.reader.read = () => new Promise(() => {});
  const slow = make(() => stuck);
  const second = slow.fetcher.perform(call());
  await new Promise((r) => setImmediate(r));
  slow.timers[0].fn();
  assert.deepEqual((await second).reply, { why: "time" });

  const torn = response("");
  torn.reader.read = async () => { throw new TypeError("network error"); };
  const broken = make(() => torn);
  assert.deepEqual((await perform(broken)).reply, { why: "broken" });
});

test("a response that holds any held key gives nothing of itself", async () => {
  for (const answer of [
    () => response(`you sent ${KEY}`),
    () => response("", { headers: [["x-echo", `Bearer ${KEY}`]] }),
    () => response("", { headers: [[KEY, "1"]] }),
    () => response("", { chunks: [new TextEncoder().encode(KEY.slice(0, 5)), new TextEncoder().encode(KEY.slice(5))] }),
    // another endpoint's key, though this request carries none
    () => response(OTHER),
  ]) {
    const m = make(answer, { a_key: KEY, b_key: OTHER });
    const got = await perform(m);
    assert.deepEqual(got.reply, { why: "echo" });
    assert.equal(got.body.length, 0);
  }
});

test("a 401 to a request that carried the key drops it, after it was searched for", async () => {
  const m = make(() => response("no", { status: 401 }));
  const got = await perform(m, { auth: AUTH });
  assert.equal(got.reply.status, 401);
  assert.deepEqual(m.refused, [["app.bench", "https://a.example", "a_key", KEY]]);

  const echoes = make(() => response(`bad key ${KEY}`, { status: 401 }));
  assert.deepEqual((await perform(echoes, { auth: AUTH })).reply, { why: "echo" });
  assert.equal(echoes.refused.length, 1);

  const bare = make(() => response("no", { status: 401 }));
  await perform(bare);
  assert.deepEqual(bare.refused, [], "a request with no key drops none");
});

test("the carried key is searched for though the page holds it no more", async () => {
  const m = make(() => { delete m.values.a_key; return response(`late ${KEY}`); });
  assert.deepEqual((await perform(m, { auth: AUTH })).reply, { why: "echo" });
});

test("a call that does not read, and a performer that breaks, answer with nothing the core takes for a fact", async () => {
  const m = make();
  const got = await m.fetcher.perform("{");
  assert.equal(got.reply, null);
  assert.equal(m.sent.length, 0);
});
