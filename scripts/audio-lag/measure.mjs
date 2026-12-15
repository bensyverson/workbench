// Key-to-sound lag and underruns of a bundled workbench page, in a headless Chromium-family browser (Brave, Chrome),
// with the page's audio ring at its default and at the depths named. See README.md. Plain Node, no dependencies: it speaks the
// DevTools protocol over the WebSocket Node ships.

import { spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const BRAVE = "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser";

/** @param {string[]} argv */
function parse(argv) {
  const o = { html: "", browser: BRAVE, rings: [0, 40], trials: 4, stalls: 5, key: "A", unlock: "B", port: 9333 };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--html") o.html = resolve(argv[++i]);
    else if (a === "--browser") o.browser = argv[++i];
    else if (a === "--rings") o.rings = argv[++i].split(",").map(Number);
    else if (a === "--trials") o.trials = Number(argv[++i]);
    else if (a === "--stalls") o.stalls = Number(argv[++i]);
    else if (a === "--key") o.key = argv[++i];
    else if (a === "--unlock") o.unlock = argv[++i];
    else if (a === "--port") o.port = Number(argv[++i]);
    else throw new Error(`unknown flag ${a}`);
  }
  if (!o.html) throw new Error("usage: node measure.mjs --html <bundle.html> [--browser <path>] [--rings 0,40] [--trials 4] [--stalls 5] [--key A] [--unlock B]");
  return o;
}

/** Runs before the page's own scripts: records each AudioContext and taps the page's worklet node to log when sound starts. */
const TAP = `
(() => {
  const w = /** @type {any} */ (window);
  w.__ctxs = [];
  w.__keys = [];
  w.__onsets = [];
  const Ctx = w.AudioContext;
  w.AudioContext = class extends Ctx { constructor(...a) { super(...a); w.__ctxs.push(this); } };
  const connect = AudioNode.prototype.connect;
  AudioNode.prototype.connect = function (dest, ...rest) {
    const r = connect.call(this, dest, ...rest);
    if (this instanceof AudioWorkletNode && !this.__tapped && dest === this.context.destination) {
      this.__tapped = true;
      const ctx = this.context;
      const src = "class T extends AudioWorkletProcessor { constructor(){super(); this.on=false;} process(i){ const c=i[0]&&i[0][0]; let loud=false; if(c){for(let k=0;k<c.length;k++){ if(Math.abs(c[k])>1e-4){loud=true;break;} }} if(loud&&!this.on){this.port.postMessage(currentTime);} this.on=loud; return true;} } registerProcessor('wb-tap', T);";
      const url = "data:text/javascript," + encodeURIComponent(src);
      ctx.audioWorklet.addModule(url).catch((e) => { w.__tapError = String(e); }).then(() => {
        const tap = new AudioWorkletNode(ctx, "wb-tap", { numberOfInputs: 1, numberOfOutputs: 0 });
        tap.port.onmessage = (e) => w.__onsets.push(e.data);
        connect.call(this, tap);
      });
    }
    return r;
  };
  addEventListener("pointerdown", () => { const c = w.__ctxs[w.__ctxs.length - 1]; if (c) w.__keys.push(c.currentTime); }, true);
  addEventListener("keydown", () => { const c = w.__ctxs[w.__ctxs.length - 1]; if (c) w.__keys.push(c.currentTime); }, true);
})();
`;

/** @param {string} url */
async function json(url) {
  for (let i = 0; i < 100; i++) {
    try { return await (await fetch(url)).json(); } catch { await sleep(100); }
  }
  throw new Error(`no answer from ${url}`);
}

/** @param {number} ms */
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** A DevTools session on one page target. @param {string} wsUrl */
async function session(wsUrl) {
  const ws = new WebSocket(wsUrl);
  await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  let id = 0;
  /** @type {Map<number, (m: any) => void>} */
  const waiting = new Map();
  ws.onmessage = (e) => {
    const m = JSON.parse(String(e.data));
    const w = waiting.get(m.id);
    if (w) { waiting.delete(m.id); w(m); }
  };
  /** @param {string} method @param {object} [params] */
  const call = async (method, params = {}) => {
    const n = ++id;
    ws.send(JSON.stringify({ id: n, method, params }));
    const m = await new Promise((r) => waiting.set(n, r));
    if (m.error) throw new Error(`${method}: ${m.error.message}`);
    return m.result;
  };
  /** @param {string} expression */
  const evaluate = async (expression) => {
    const r = await call("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(`evaluate: ${JSON.stringify(r.exceptionDetails)}`);
    return r.result.value;
  };
  return { call, evaluate, close: () => ws.close() };
}

/** @param {{ call: Function, evaluate: Function }} s @param {string} key */
async function press(s, key) {
  const text = key.length === 1 ? key : undefined;
  const code = key.length === 1 ? `Key${key.toUpperCase()}` : key;
  const vk = { ArrowLeft: 37, ArrowRight: 39, ArrowUp: 38, ArrowDown: 40, Enter: 13 }[/** @type {"Enter"} */ (key)] ?? key.toUpperCase().charCodeAt(0);
  await s.call("Input.dispatchKeyEvent", { type: "keyDown", key, code, text, windowsVirtualKeyCode: vk });
  await s.call("Input.dispatchKeyEvent", { type: "keyUp", key, code, windowsVirtualKeyCode: vk });
}

/** Presses the on-screen button labeled `label` with the pointer (a key and a pointer reach the run the same way). @param {{ call: Function, evaluate: Function }} s @param {string} label */
async function tap(s, label) {
  const at = await s.evaluate(`(() => {
    const el = [...document.querySelectorAll("div")].find((d) => d.children.length === 0 && d.textContent.trim() === ${JSON.stringify(label)});
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
  })()`);
  if (!at && label) throw new Error(`no on-screen button labeled ${label}`);
  const { x, y } = at ?? { x: 700, y: 400 };
  await s.call("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button: "left", clickCount: 1 });
  await sleep(120);
  await s.call("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button: "left", clickCount: 1 });
}

/** One configuration: a fresh browser, the page with `?audio-ring=<ms>` (0: the default), the trials and the stalls. */
async function measure(o, ringMs) {
  const dir = mkdtempSync(join(tmpdir(), "audio-lag-"));
  const chrome = spawn(o.browser, [
    "--headless=new", `--remote-debugging-port=${o.port}`, `--user-data-dir=${dir}`, "--no-first-run", "--window-size=1400,1100",
    "--no-default-browser-check", "--disable-background-timer-throttling", "--disable-renderer-backgrounding", "about:blank",
  ], { stdio: "ignore" });
  try {
    const targets = await json(`http://127.0.0.1:${o.port}/json`);
    const page = targets.find((/** @type {any} */ t) => t.type === "page");
    const s = await session(page.webSocketDebuggerUrl);
    await s.call("Page.enable");
    await s.call("Runtime.enable");
    await s.call("Page.addScriptToEvaluateOnNewDocument", { source: TAP });
    const url = pathToFileURL(o.html).href + (ringMs > 0 ? `?audio-ring=${ringMs}` : "");
    await s.call("Page.navigate", { url });
    for (let i = 0; i < 40; i++) {
      // a page with no key Controls has no cover to wait for
      if (await s.evaluate(`document.body && document.body.innerText.includes("Click to start")`)) break;
      await sleep(100);
    }
    await s.evaluate(`document.activeElement && document.activeElement.blur()`);
    await tap(s, o.unlock);
    await sleep(2500);
    const state = await s.evaluate(`(window.__ctxs[window.__ctxs.length-1]||{}).state + " " + Math.round((window.__ctxs[window.__ctxs.length-1]||{}).sampleRate)`);
    const underruns = async () => Number(((await s.evaluate(`document.body.innerText`)).match(/(\d+) underruns?/) ?? [, "NaN"])[1]);
    // quiet: 5 s of the game playing with nobody touching it
    const q0 = await underruns();
    await sleep(5000);
    const quiet = (await underruns()) - q0;
    // key to sound: each trial one whack, the lag from the key's audio-clock time to the first sound after it
    /** @type {number[]} */
    const lags = [];
    for (let i = 0; i < o.trials; i++) {
      // a game that ended on its misses ignores a whack: Start plays it again (and does nothing in a game still going)
      await sleep(1200);
      await tap(s, "START");
      await sleep(700);
      const before = await s.evaluate(`window.__onsets.length`);
      await tap(s, o.key);
      await sleep(900);
      const got = await s.evaluate(`({ k: window.__keys[window.__keys.length-1], on: window.__onsets.slice(${before}) })`);
      const first = got.on.find((/** @type {number} */ t) => t >= got.k);
      if (first !== undefined) lags.push(Math.round((first - got.k) * 1000));
    }
    // stalls: the page's main thread busy for 100 ms, spaced out; the underruns after
    const u0 = await underruns();
    for (let i = 0; i < o.stalls; i++) {
      await sleep(600);
      await s.evaluate(`(() => { const t = performance.now(); while (performance.now() - t < 100); })()`);
    }
    await sleep(800);
    const stalled = (await underruns()) - u0;
    const out = await s.evaluate(`({ latency: (window.__ctxs[0]||{}).outputLatency, base: (window.__ctxs[0]||{}).baseLatency })`);
    s.close();
    return { ringMs: ringMs || "default", context: state, quietUnderruns5s: quiet, keyToSoundMs: lags, stallUnderruns: `${stalled} over ${o.stalls} stalls of 100 ms`, ...out };
  } finally {
    chrome.kill();
    rmSync(dir, { recursive: true, force: true });
  }
}

const o = parse(process.argv.slice(2));
for (const ring of o.rings) console.log(JSON.stringify(await measure(o, ring)));
process.exit(0);
