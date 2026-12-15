import { test } from "node:test";
import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { consoleLineOf, findChromium, runChromium } from "../chromium.js";

/**
 * Fakes for the browser process and the DevTools socket. `answers` is what Runtime.evaluate says, one per poll, the last one repeated;
 * `events` are protocol events the socket sends when the page navigates. `portMisses` are the first
 * port polls that answer nothing (a slow launch, ~100 ms each); `eventDelayMs` delays the events after the
 * navigation (a page that logs a moment after it commits).
 * @param {{ answers: (string | null)[], events?: object[], exitAtLaunch?: number, noTarget?: boolean, portMisses?: number, eventDelayMs?: number }} script
 */
function fakes(script) {
  /** @type {{ spawned: { args: string[], killed: string[] }[], sent: { method: string, params: any }[], closed: number }} */
  const log = { spawned: [], sent: [], closed: 0 };
  let polls = 0;
  let launches = 0;
  let portPolls = 0;
  const deps = {
    exists: () => true,
    portOf: () => {
      if (++portPolls <= (script.portMisses ?? 0)) return null; // a slow launch: the port file is not there yet
      return launches > (script.exitAtLaunch ?? 0) ? 9222 : null; // a launch that dies never writes its port
    },
    spawn: (/** @type {string} */ _bin, /** @type {string[]} */ args) => {
      const child = Object.assign(new EventEmitter(), { kill: (/** @type {string} */ sig) => { rec.killed.push(sig); setImmediate(() => child.emit("exit", null, sig)); return true; } });
      const rec = { args, killed: /** @type {string[]} */ ([]) };
      log.spawned.push(rec);
      if (launches++ < (script.exitAtLaunch ?? 0)) setImmediate(() => child.emit("exit", 1, null));
      return child;
    },
    fetch: async () => ({ json: async () => (script.noTarget ? [] : [{ type: "page", webSocketDebuggerUrl: "ws://fake/page" }]) }),
    WebSocket: class {
      onopen = /** @type {any} */ (null);
      onerror = /** @type {any} */ (null);
      onmessage = /** @type {any} */ (null);
      constructor() { setImmediate(() => this.onopen()); }
      /** @param {string} raw */
      send(raw) {
        const msg = JSON.parse(raw);
        log.sent.push({ method: msg.method, params: msg.params });
        const reply = (/** @type {object} */ result) => setImmediate(() => this.onmessage({ data: JSON.stringify({ id: msg.id, result }) }));
        if (msg.method === "Page.navigate") {
          const deliver = script.eventDelayMs ? (/** @type {() => void} */ f) => setTimeout(f, script.eventDelayMs) : setImmediate;
          for (const e of script.events ?? []) deliver(() => this.onmessage({ data: JSON.stringify(e) }));
          reply({});
        } else if (msg.method === "Runtime.evaluate") {
          const a = script.answers[Math.min(polls++, script.answers.length - 1)];
          reply({ result: { value: a } });
        } else reply({});
      }
      close() { log.closed++; }
    },
  };
  return { deps: /** @type {any} */ (deps), log };
}

const done = (/** @type {string} */ text, state = "ok") => JSON.stringify({ text, state });
const html = { html: "<p>x</p>" };

test("reads the text once the page is marked done, after polling past a half-written page", async () => {
  const { deps, log } = fakes({ answers: [null, null, done("42")] });
  const got = await runChromium(html, { binary: "/fake/chrome", timeoutMs: 5000 }, deps);
  assert.equal(got.text, "42");
  assert.equal(got.failed, false);
  assert.equal(got.engine, "chromium");
  assert.equal(log.sent.filter((m) => m.method === "Runtime.evaluate").length, 3);
  assert.deepEqual(log.sent.slice(0, 4).map((m) => m.method), ["Page.enable", "Runtime.enable", "Log.enable", "Page.navigate"]);
  assert.match(log.sent[3].params.url, /^file:\/\/.*page\.html$/);
});

test("a page marked data-done=error comes back failed", async () => {
  const { deps } = fakes({ answers: [done("Error: x", "error")] });
  const got = await runChromium(html, { binary: "/fake/chrome" }, deps);
  assert.equal(got.failed, true);
  assert.equal(got.text, "Error: x");
});

test("console errors and warnings arrive in order; logs and info are dropped", async () => {
  const call = (/** @type {string} */ type, /** @type {string} */ text) => ({ method: "Runtime.consoleAPICalled", params: { type, args: [{ value: text }] } });
  const { deps } = fakes({
    answers: [done("ok")],
    events: [call("log", "noise"), call("error", "boom"), call("warning", "careful"), { method: "Runtime.exceptionThrown", params: { exceptionDetails: { text: "Uncaught", exception: { description: "TypeError: y" } } } }, { method: "Log.entryAdded", params: { entry: { level: "info", text: "i" } } }],
  });
  const got = await runChromium(html, { binary: "/fake/chrome" }, deps);
  assert.deepEqual(got.console, [
    { level: "error", text: "boom" },
    { level: "warning", text: "careful" },
    { level: "error", text: "TypeError: y" },
  ]);
});

test("flags replace the defaults, the port and a fresh profile are added, and the size becomes --window-size", async () => {
  const { deps, log } = fakes({ answers: [done("ok")] });
  await runChromium(html, { binary: "/fake/chrome", flags: ["--headless=new", "--use-angle=metal"], size: "800x600" }, deps);
  const args = log.spawned[0].args;
  assert.ok(args.includes("--headless=new") && args.includes("--use-angle=metal") && args.includes("--window-size=800,600"));
  assert.ok(!args.includes("--disable-gpu"), "the default flags are replaced, not extended");
  assert.ok(args.includes("--remote-debugging-port=0"), "the browser picks its own port");
  assert.ok(args.some((a) => /^--user-data-dir=.*host-conformance-/.test(a)));
});

test("the browser is killed and the socket closed after a run, and after a timeout", async () => {
  const ok = fakes({ answers: [done("ok")] });
  await runChromium(html, { binary: "/fake/chrome" }, ok.deps);
  assert.deepEqual(ok.log.spawned[0].killed, ["SIGTERM"]);
  assert.equal(ok.log.closed, 1);
  const slow = fakes({ answers: [null] });
  await assert.rejects(runChromium(html, { binary: "/fake/chrome", timeoutMs: 300 }, slow.deps), /not marked data-done within 300 ms/);
  assert.deepEqual(slow.log.spawned[0].killed, ["SIGTERM"]);
  assert.equal(slow.log.closed, 1);
});

test("a timeout names the console errors seen, which is usually why a page never finished", async () => {
  const { deps } = fakes({ answers: [null], events: [{ method: "Runtime.consoleAPICalled", params: { type: "error", args: [{ value: "no such module" }] } }] });
  await assert.rejects(runChromium(html, { binary: "/fake/chrome", timeoutMs: 300 }, deps), /error: no such module/);
});

test("a slow launch does not eat the page's window: the timeout still names the page's console", async () => {
  // The historic flake under load: the launch consumed the timeout's whole window, so the page had not
  // logged yet when the run gave up and the error named no console. The page's window starts at the navigation.
  const { deps } = fakes({
    answers: [null],
    events: [{ method: "Runtime.consoleAPICalled", params: { type: "error", args: [{ value: "stuck here" }] } }],
    portMisses: 4,
    eventDelayMs: 800,
  });
  await assert.rejects(runChromium(html, { binary: "/fake/chrome", timeoutMs: 1000 }, deps), /error: stuck here/);
});

test("a launch that dies at once is retried on another port; three deaths throw", async () => {
  const once = fakes({ answers: [done("ok")], exitAtLaunch: 1 });
  const got = await runChromium(html, { binary: "/fake/chrome" }, once.deps);
  assert.equal(got.text, "ok");
  assert.equal(once.log.spawned.length, 2);
  const never = fakes({ answers: [done("ok")], exitAtLaunch: 9 });
  await assert.rejects(runChromium(html, { binary: "/fake/chrome" }, never.deps), /stopped at launch/);
  assert.equal(never.log.spawned.length, 3);
});

test("no binary is an error naming WB_CHROME; WB_CHROME and the option pick the binary", async () => {
  const { deps } = fakes({ answers: [done("ok")] });
  await assert.rejects(runChromium(html, { binary: "/nope" }, { ...deps, exists: () => false }), /WB_CHROME/);
  assert.equal(findChromium("/x", () => true), "/x");
  assert.equal(findChromium("/x", () => false), null);
  assert.match(findChromium(undefined, (p) => p.includes("Brave")) ?? "", /Brave/);
  assert.equal(findChromium(undefined, () => false), null);
});

test("consoleLineOf ignores events that are not errors or warnings", () => {
  assert.equal(consoleLineOf({ method: "Page.loadEventFired", params: {} }), null);
});
