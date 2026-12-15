// The Chromium engine: a headless Chromium-family browser (Brave here, Chrome, Chromium) driven over the DevTools protocol with
// node's own fetch and WebSocket. Generalizes scripts/canvas-limit/chrome.mjs, which this file reuses the approach of (launch with
// --remote-debugging-port and a fresh profile, find the page target at /json, poll Runtime.evaluate for the result) and adds:
// console capture (Runtime.consoleAPICalled, Runtime.exceptionThrown, Log.entryAdded), a done flag on the element instead of a
// sentinel text, launch flags as a parameter, a free port the browser picks itself (--remote-debugging-port=0, read back from its profile) with a retry when a launch dies, and cleanup of the process and the profile.
// `--dump-dom` is never used: it never exits in headless Brave.

import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { materialize } from "./files.js";

/** @typedef {import("./types.js").PageSource} PageSource */
/** @typedef {import("./types.js").PageRun} PageRun */
/** @typedef {import("./types.js").RunOptions} RunOptions */
/** @typedef {import("./types.js").ConsoleLine} ConsoleLine */

/** The launch flags besides the debugging port and profile: headless, software GL (the canvas-limit probe's). */
export const DEFAULT_FLAGS = ["--headless", "--disable-gpu"];
/** Headless with the GPU on: Apple's Metal through ANGLE, WebGL2 with float readback (README.md, "WebGL2 in headless Brave"). `--disable-gpu` gives no WebGL2 at all. */
export const GPU_FLAGS = ["--headless"];
const CANDIDATES = [
  "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/Applications/Chromium.app/Contents/MacOS/Chromium",
];
const LAUNCH_ATTEMPTS = 3;

/**
 * What the engine needs from the outside, so a test can hand it fakes.
 * @typedef {{ spawn: typeof spawn, fetch: typeof fetch, WebSocket: typeof WebSocket, exists: (p: string) => boolean, portOf: (profile: string) => number | null }} Deps
 */
/**
 * The port the browser chose, from the `DevToolsActivePort` file it writes into its own profile (null until it has).
 * @param {string} profile
 * @returns {number | null}
 */
function activePort(profile) {
  try {
    const n = Number(readFileSync(join(profile, "DevToolsActivePort"), "utf8").split("\n")[0]);
    return n > 0 ? n : null;
  } catch {
    return null;
  }
}
/** @type {Deps} */
const REAL = { spawn, fetch, WebSocket, exists: existsSync, portOf: activePort };

/**
 * The browser binary: the option, else `WB_CHROME`, else the first of Brave, Chrome and Chromium that exists. Null when none does.
 * @param {string | undefined} [binary]
 * @param {(p: string) => boolean} [exists]
 * @returns {string | null}
 */
export function findChromium(binary, exists = existsSync) {
  const named = binary ?? process.env.WB_CHROME;
  if (named) return exists(named) ? named : null;
  return CANDIDATES.find(exists) ?? null;
}

const sleep = (/** @type {number} */ ms) => new Promise((r) => setTimeout(r, ms));

/**
 * The text of a protocol console call's arguments.
 * @param {{ value?: unknown, description?: string, type?: string }[]} args
 * @returns {string}
 */
function argsText(args) {
  return args.map((a) => (a.value !== undefined ? String(a.value) : (a.description ?? a.type ?? ""))).join(" ");
}

/**
 * A protocol event as a console line, or null when it is not an error or warning.
 * @param {{ method?: string, params?: any }} msg
 * @returns {ConsoleLine | null}
 */
export function consoleLineOf(msg) {
  const p = msg.params;
  if (msg.method === "Runtime.consoleAPICalled") {
    if (p.type === "error" || p.type === "assert") return { level: "error", text: argsText(p.args ?? []) };
    if (p.type === "warning") return { level: "warning", text: argsText(p.args ?? []) };
  } else if (msg.method === "Runtime.exceptionThrown") {
    const d = p.exceptionDetails;
    return { level: "error", text: d.exception?.description ?? d.text };
  } else if (msg.method === "Log.entryAdded") {
    if (p.entry.level === "error") return { level: "error", text: p.entry.text };
    if (p.entry.level === "warning") return { level: "warning", text: p.entry.text };
  }
  return null;
}

/**
 * A DevTools connection: `send` resolves with the reply's result, `lines` fills with the console events as they come.
 * @param {Deps} deps
 * @param {string} url
 * @returns {Promise<{ send: (method: string, params?: object) => Promise<any>, lines: ConsoleLine[], close: () => void }>}
 */
async function connect(deps, url) {
  const ws = new deps.WebSocket(url);
  await new Promise((resolve, reject) => {
    ws.onopen = () => resolve(undefined);
    ws.onerror = () => reject(new Error("the DevTools socket would not open"));
  });
  let id = 0;
  /** @type {Map<number, (d: any) => void>} */
  const pending = new Map();
  /** @type {ConsoleLine[]} */
  const lines = [];
  ws.onmessage = (m) => {
    const d = JSON.parse(String(m.data));
    if (d.id !== undefined) pending.get(d.id)?.(d);
    else {
      const line = consoleLineOf(d);
      if (line) lines.push(line);
    }
  };
  const send = (/** @type {string} */ method, params = {}) =>
    new Promise((resolve, reject) => {
      const mine = ++id;
      pending.set(mine, (d) => (d.error ? reject(new Error(`${method}: ${d.error.message}`)) : resolve(d.result)));
      ws.send(JSON.stringify({ id: mine, method, params }));
    });
  return { send, lines, close: () => ws.close() };
}

/**
 * Launches the browser on a random port and waits for its page target. Throws when the process dies or the port never answers.
 * @param {Deps} deps
 * @param {string} binary
 * @param {string[]} flags
 * @param {string} profile
 * @param {number} deadline
 */
async function launch(deps, binary, flags, profile, deadline) {
  // Port 0: the browser picks a free port and writes it into its profile, so parallel runs never meet on one port (a fixed
  // random port may be answered by another run's browser while this one has already died of the clash).
  const child = deps.spawn(binary, [...flags, "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--no-first-run", "about:blank"], { stdio: "ignore" });
  let exited = /** @type {string | null} */ (null);
  child.once("exit", (code, signal) => (exited = `exit ${code ?? signal}`));
  child.once("error", (e) => (exited = String(e)));
  const kill = async () => {
    if (exited !== null) return;
    child.kill("SIGTERM");
    for (let i = 0; i < 40 && exited === null; i++) await sleep(50);
    if (exited === null) child.kill("SIGKILL");
  };
  try {
    while (Date.now() < deadline) {
      if (exited !== null) throw new Error(`the browser stopped at launch (${exited})`);
      const port = deps.portOf(profile);
      if (port !== null) try {
        const list = await (await deps.fetch(`http://127.0.0.1:${port}/json`)).json();
        const target = list.find((/** @type {{ type: string }} */ t) => t.type === "page");
        if (target) return { kill, wsUrl: /** @type {string} */ (target.webSocketDebuggerUrl) };
      } catch {}
      await sleep(100);
    }
    throw new Error("the browser's DevTools port never answered");
  } catch (e) {
    await kill();
    throw e;
  }
}

/**
 * Loads the page in a headless Chromium-family browser and reads the selector once the page marked it done.
 * @param {PageSource} page
 * @param {RunOptions} [options]
 * @param {Deps} [deps]
 * @returns {Promise<PageRun>}
 */
export async function runChromium(page, options = {}, deps = REAL) {
  const selector = options.selector ?? "#result";
  const timeoutMs = options.timeoutMs ?? 30000;
  const binary = findChromium(options.binary, deps.exists);
  if (!binary) throw new Error(`no Chromium-family browser: ${options.binary ?? process.env.WB_CHROME ?? "Brave, Chrome and Chromium are not in /Applications"} (set WB_CHROME)`);
  const deadline = Date.now() + timeoutMs;
  const flags = [...(options.flags ?? DEFAULT_FLAGS)];
  if (options.size) flags.push(`--window-size=${options.size.replace("x", ",")}`);
  const file = materialize(page);
  const profile = mkdtempSync(join(tmpdir(), "host-conformance-"));
  /** @type {{ kill: () => Promise<void>, wsUrl: string } | undefined} */
  let proc;
  try {
    /** @type {unknown} */
    let lastError;
    for (let attempt = 0; attempt < LAUNCH_ATTEMPTS && !proc; attempt++) {
      try {
        proc = await launch(deps, binary, flags, profile, deadline);
      } catch (e) {
        lastError = e;
      }
    }
    if (!proc) throw lastError;
    const dt = await connect(deps, proc.wsUrl);
    try {
      await dt.send("Page.enable");
      await dt.send("Runtime.enable");
      await dt.send("Log.enable");
      await dt.send("Page.navigate", { url: file.url });
      // The page's own budget starts when it is navigated. Launch time is machine load, not page time: under load it
      // can eat a short timeout's whole window, so the page has not logged when the run gives up and the error names
      // no console (the flake of leaf 4IojfJ). The launch above keeps the original deadline, so a browser that never
      // starts still fails fast with its own message.
      const pageDeadline = Date.now() + timeoutMs;
      const probe = `(() => { const e = document.querySelector(${JSON.stringify(selector)}); return e && e.hasAttribute("data-done") ? JSON.stringify({ text: e.textContent, state: e.getAttribute("data-done") }) : null; })()`;
      while (Date.now() < pageDeadline) {
        /** @type {{ result?: { value?: string | null } }} */
        let r = {};
        try {
          r = await dt.send("Runtime.evaluate", { expression: probe, returnByValue: true });
        } catch {} // the context is gone for a moment while the page navigates
        const value = r.result?.value;
        if (typeof value === "string") {
          await sleep(30); // events sent just before the answer
          const got = JSON.parse(value);
          return { engine: "chromium", text: got.text, failed: got.state === "error", console: dt.lines };
        }
        await sleep(50);
      }
      const seen = dt.lines.map((l) => `${l.level}: ${l.text}`).join(" | ");
      throw new Error(`chromium: ${selector} was not marked data-done within ${timeoutMs} ms${seen ? `; console: ${seen}` : ""}`);
    } finally {
      dt.close();
    }
  } finally {
    await proc?.kill();
    rmSync(profile, { recursive: true, force: true });
    file.cleanup();
  }
}
