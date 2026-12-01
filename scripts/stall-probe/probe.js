// Put into the COPY of the page measure.js serves, ahead of the page's own module: it times the display frames, gives
// the patched modules `__stall`, does what a person would (start, keys, edits, open panes), and leaves the report in
// the DOM. The scenario is the page URL's `stall` parameter, a JSON `Scenario`.

import { createRecorder } from "./recorder.js";

/**
 * @typedef {{ seconds: number, bucket?: number, keys?: boolean, edit?: number, panes?: boolean, off?: string[],
 *   realClick?: boolean, inject?: { kind: "span" | "task" | "render", ms: number, every: number } }} Scenario
 */

/** @type {Scenario} */
const cfg = JSON.parse(new URLSearchParams(location.search).get("stall") ?? '{"seconds":20}');
const framed = window.parent !== window;
const raf = window.requestAnimationFrame.bind(window);
const clock = () => performance.now();

/** @type {ReturnType<typeof createRecorder> | null} */
let rec = null;
Object.assign(globalThis, {
  __stall: {
    span: (/** @type {string} */ name, /** @type {() => unknown} */ fn) => (rec ? rec.span(name, fn) : fn()),
    capped: () => rec?.capped(),
    off: (/** @type {string} */ name) => !!cfg.off?.includes(name),
  },
});

/** @type {string[]} */
const errors = [];
addEventListener("error", (e) => errors.push(String(e.message)));
addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));

const busy = (/** @type {number} */ ms) => { const end = clock() + ms; while (clock() < end); };

// ---- frames ----
const channel = new MessageChannel();
let frameAt = -1;
let frames = 0;
let injected = 0;
/**
 * A task that posts itself again: a gap between two of them is time the main thread could take none (script, style,
 * layout, paint, garbage collection). A shorter gap than this is the loop's own turn.
 */
const HELD_MS = 5;
let beat = clock();
/** Counts the time since the last turn: at each turn, and as a frame begins, so a hold lands in the interval it was in. */
function take() {
  const now = clock();
  if (now - beat >= HELD_MS) rec?.blocked(now - beat);
  beat = now;
}
channel.port1.onmessage = () => { take(); channel.port2.postMessage(null); };
channel.port2.postMessage(null);

/** The known stall of a calibration run, once in `every` frames. */
function inject() {
  const how = cfg.inject;
  if (!how || ++frames % how.every !== 0) return;
  injected++;
  if (how.kind === "span") rec?.span("injected stall", () => busy(how.ms));
  // a task of its own, between two frames: no span sees it
  else if (how.kind === "task") setTimeout(() => busy(how.ms), 2);
  else {
    // no script time to speak of, and much to style, lay out and paint
    const box = document.createElement("div");
    box.style.cssText = "position:fixed;left:0;top:0;width:600px;height:400px;overflow:hidden;font-size:6px;z-index:9";
    box.innerHTML = "<span style='box-shadow:0 0 9px red'>x </span>".repeat(how.ms * 100);
    document.body.append(box);
    raf(() => raf(() => box.remove()));
  }
}

window.requestAnimationFrame = (callback) => raf((ts) => {
  if (ts !== frameAt) {
    frameAt = ts;
    take();
    rec?.frame(ts);
    if (rec) inject();
  }
  callback(ts);
});

// ---- what a person does ----
const sleep = (/** @type {number} */ ms) => new Promise((ok) => setTimeout(ok, ms));
const until = async (/** @type {() => unknown} */ test) => { while (!test()) await sleep(50); };
const el = (/** @type {string} */ selector) => /** @type {any} */ (document.querySelector(selector));
const button = (/** @type {string} */ label) => [...document.querySelectorAll("button")].find((b) => b.textContent === label);

/** Holds an arrow key for 600 ms of every second, a new one each time. */
async function drive() {
  const codes = ["ArrowRight", "ArrowDown", "ArrowLeft", "ArrowUp"];
  for (let i = 0; ; i++) {
    const code = codes[i % codes.length];
    dispatchEvent(new KeyboardEvent("keydown", { code, key: code, bubbles: true }));
    await sleep(600);
    dispatchEvent(new KeyboardEvent("keyup", { code, key: code, bubbles: true }));
    await sleep(400);
  }
}

/** Changes the first param value in the Program's text and presses Apply, every `seconds`. */
async function edit(/** @type {number} */ seconds) {
  for (let i = 0; ; i++) {
    await sleep(seconds * 1000);
    const area = el("textarea.editor-text");
    if (!area) { errors.push("edit: there is no editor"); return; }
    const text = area.value.replace(/value: (\d+)/, (/** @type {string} */ _, /** @type {string} */ n) => `value: ${Number(n) + (i % 2 ? -1 : 1)}`);
    if (text === area.value) { errors.push("edit: the text holds no `value: <n>`"); return; }
    area.value = text;
    area.dispatchEvent(new Event("input"));
    button("Apply")?.click();
  }
}

/** The smallest step performance.now takes, in ms. */
function resolution() {
  let best = Infinity;
  for (let i = 0, was = clock(); i < 200000; i++) { const n = clock(); if (n !== was) { best = Math.min(best, n - was); was = n; } }
  return best;
}

async function main() {
  await until(() => el("#pause") && el("#status") && !/starting|loading/.test(el("#status").textContent));
  await sleep(500);
  const lock = el("#lock");
  if (lock && !lock.hidden) {
    if (cfg.realClick) {
      const r = lock.getBoundingClientRect();
      if (framed) parent.postMessage({ stallLock: { x: r.x + r.width / 2, y: r.y + r.height / 2 } }, "*");
      else document.body.insertAdjacentHTML("beforeend", "<i id='stall-ready'></i>");
      await until(() => lock.hidden);
    } else lock.click();
  }
  if (cfg.panes) for (const d of document.querySelectorAll("details")) d.open = true;
  const started = clock();
  const startedAt = new Date().toISOString();
  rec = createRecorder({ now: clock, bucketMs: (cfg.bucket ?? 30) * 1000 });
  if (cfg.keys) drive();
  if (cfg.edit) edit(cfg.edit);
  await sleep(cfg.seconds * 1000);
  const done = rec;
  const ran = (clock() - started) / 1000;
  rec = null;
  const report = {
    scenario: cfg, framed, ran, startedAt, injected, traces: document.querySelectorAll(".trace").length, errors: errors.slice(0, 20),
    visibility: document.visibilityState, focused: document.hasFocus(), agent: navigator.userAgent, resolution: resolution(),
    status: el("#status")?.textContent ?? "",
    slowdowns: [...document.querySelectorAll("#diag *")].map((n) => n.textContent ?? "").find((t) => t.startsWith("N001")) ?? "",
    diagnostics: el("#diag-count")?.textContent ?? "",
    ...done.report(),
  };
  if (framed) parent.postMessage({ stallReport: report }, "*");
  else publish(report);
}

/** @param {unknown} report */
function publish(report) {
  const out = document.createElement("script");
  out.type = "application/json";
  out.id = "stall-out";
  out.textContent = encodeURIComponent(JSON.stringify(report));
  document.body.append(out);
}

main().catch((e) => publish({ failed: String(e?.stack ?? e) }));
