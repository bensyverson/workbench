// Starts the page: finds the wasm and the documents the page file carries, starts the core,
// wires the editor, the DOM and the host together, and restarts the core with the text kept
// when it panics. Every branch here is about the browser.
import { EVENT, REQUEST, VIEW_NODE_BASE, encodeOpen, readFrame } from "./abi.js";
import { docsOfJson, docsOfPlain, openOfDocs, textOf } from "./docs.js";
import { INSTANCE, createDom, requestsOf } from "./dom.js";
import { createEditor, normalizeText } from "./text-input.js";
import { createHost, createStorage, offer, probeDownloads } from "./host.js";
import { createGpu } from "./gpu.js";
import { createAudio } from "./audio.js";
import { relayFromCore, relayFromRun, tellConsole } from "./relay.js";
import { createKeeper, watchHiding } from "./keep.js";
import { decodePicture, encodePicture } from "./pictures.js";
import { measureInDocument } from "./measure.js";
import { createDeviceFeed } from "./device-feed.js";
import { createLockOverlay } from "./lock-overlay.js";
import { createCap } from "./cap.js";
import { createQueues } from "./coalesce.js";
import { createFramePace } from "./frame-pace.js";
import { createAgent } from "./agent.js";
import { createModel } from "./model.js";
import { createTools } from "./tools.js";
import { createFiles } from "./files.js";
import { createSecrets } from "./secrets.js";
import { createFetcher } from "./fetch.js";

const root = /** @type {HTMLElement} */ (document.getElementById("wb-root"));
const now = () => performance.now();

/** @param {string} b64 */
function fromBase64(b64) {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

/** The attribute that says how the inlined core is encoded; absent means the base64 is the wasm itself. */
const ENCODING_ATTRIBUTE = "data-encoding";
/** The one encoding a page carries its core in besides none: gzip (a bundled page's core is most of its weight). */
const GZIP = "gzip";

/** @param {Uint8Array} gzipped @returns {Promise<Uint8Array>} */
async function gunzip(gzipped) {
  const stream = new Blob([gzipped.slice()]).stream().pipeThrough(new DecompressionStream(GZIP));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

/** The global the CDN loader's core.js assigns: the core's wasm as base64 (a script is the one way a published artifact may load it). */
const CORE_SCRIPT_GLOBAL = "wbCoreBase64";

/** The core's bytes: handed over by core.js, inlined in the page file (base64, gzipped when the element says so), or a sibling core.wasm next to a served page. */
async function readWasm() {
  const scripted = /** @type {any} */ (globalThis)[CORE_SCRIPT_GLOBAL];
  if (typeof scripted === "string" && scripted) return fromBase64(scripted);
  const inline = document.getElementById("wb-wasm");
  if (inline && inline.textContent && inline.textContent.trim()) {
    const bytes = fromBase64(inline.textContent.trim());
    return inline.getAttribute(ENCODING_ATTRIBUTE) === GZIP ? gunzip(bytes) : bytes;
  }
  return new Uint8Array(await (await fetch("core.wasm")).arrayBuffer());
}

/** The page file's documents: its plain-text elements, else the single-file page's `#wb-docs`. A malformed one throws, naming the document. @returns {import("./docs.js").PageDoc[]} */
function readDocs() {
  const plain = [...(document.querySelectorAll?.("script[data-wb-doc]") ?? [])];
  if (plain.length) {
    return docsOfPlain(plain.map((e) => ({ path: e.getAttribute("data-wb-doc") ?? "", text: e.textContent ?? "", encoding: e.getAttribute("data-wb-encoding") })));
  }
  const el = document.getElementById("wb-docs");
  return el && el.textContent ? docsOfJson(JSON.parse(el.textContent)) : [];
}

/** @type {Uint8Array} */
let wasm;
/** @type {ReturnType<typeof createEditor> | null} */
let editor = null;
/** @type {ReturnType<typeof createHost>} */
let host;
let docName = "page.bench";
/** The single-file page's documents; a package's files name their package (`wb bundle --package`). */
/** @type {import("./docs.js").PageDoc[]} */
let docs = [];
/** The text the page last held, for a restart that happens before an editor exists. */
let lastText = "";
/** @type {ReturnType<typeof setTimeout> | undefined} */
let timer;

/** What turns the event log on from the start: `?events`, or `#events` where a viewer drops the query. */
const EVENTS_WORD = "events";

/** The event log while it is on; null when off (the editor then builds no line). @type {ReturnType<typeof eventsView> | null} */
let eventLog = null;
/** @type {ReturnType<typeof eventsView> | null} */
let eventsMade = null;

/** Shows the event log and starts logging, or hides it and stops. Its lines are kept across a hide. @param {boolean} on */
function setEvents(on) {
  if (on) {
    eventsMade ??= eventsView();
    if (!eventsMade.box.isConnected) document.body.appendChild(eventsMade.box);
    eventLog = eventsMade;
  } else {
    eventsMade?.box.remove();
    eventLog = null;
  }
}

/**
 * The Events button, always on the page: the one way in that no input source and no viewer can
 * take (Option+E is a dead key with some, and a viewer may drop the hash).
 */
function addEventsButton() {
  const b = document.createElement("button");
  b.id = "wb-events-toggle";
  b.textContent = "Events";
  b.setAttribute("title", "Show or hide the log of key, input and composition events");
  b.addEventListener("click", () => setEvents(!eventLog));
  document.body.appendChild(b);
}

/** The keys a person types for a Program's endpoints, and their dialog (web/secrets.js): the one holder of a value. */
const secrets = createSecrets({ document, now });

/** Ctrl+Alt+E (Ctrl+Option+E on a Mac) toggles the log too, where the input source leaves the key alone. */
function listenForEventsKey() {
  document.addEventListener("keydown", (e) => {
    if (e.code === "KeyE" && e.ctrlKey && e.altKey && !e.metaKey && !secrets.holds(e)) {
      e.preventDefault();
      setEvents(!eventLog);
    }
  }, true);
}

/**
 * A panel listing each key, input and composition event the editor sees, and the core's undo
 * depth after it, for checking an IME by hand. `wbEvents()` in the console returns the lines.
 */
function eventsView() {
  const MAX_LINES = 400;
  /** @type {string[]} */
  const lines = [];
  const box = document.createElement("div");
  box.id = "wb-events";
  const copy = document.createElement("button");
  copy.textContent = "Copy";
  copy.addEventListener("click", () => { void navigator.clipboard.writeText(lines.join("\n")); });
  const clear = document.createElement("button");
  clear.textContent = "Clear";
  const pre = document.createElement("pre");
  clear.addEventListener("click", () => { lines.length = 0; pre.textContent = ""; });
  box.appendChild(copy);
  box.appendChild(clear);
  box.appendChild(pre);
  /** @type {any} */ (window).wbEvents = () => lines.slice();
  return {
    box,
    /** @param {string} line */
    add: (line) => {
      lines.push(`${now().toFixed(0).padStart(7)} ${line}`);
      if (lines.length > MAX_LINES) lines.splice(0, lines.length - MAX_LINES);
      pre.textContent = lines.join("\n");
      pre.scrollTop = pre.scrollHeight;
    },
  };
}

/** A core that fails again and again is left alone: this many restarts in this many milliseconds. */
const RESTART_CAP = 2;
const RESTART_WINDOW_MS = 10000;
/** @type {number[]} */
let restarts = [];
/** The run worker's watchdog losses are at least `WATCHDOG_MS` apart, so the cap above could never trip on them: a
 * deterministic hang is recovered this many times in this many milliseconds, then left. */
const LOST_CAP = 3;
const LOST_WINDOW_MS = 60000;
const losses = createCap(LOST_CAP, LOST_WINDOW_MS);
let stopped = false;

/** A short message over the page, for what the core cannot know (a host that declined a save). @param {string} text */
function say(text) {
  const el = document.createElement("div");
  el.className = "wb-toast";
  el.setAttribute("role", "status");
  el.textContent = text;
  document.body.appendChild(el);
  const t = setTimeout(() => el.remove(), 8000);
  /** @type {any} */ (t).unref?.();
}

/** The node of the last gesture on a live view: its host is not marked updating while the run worker works (`dom.updating`). @type {number | undefined} */
let gestureNode;

/** Every call a gesture makes, in order, one at a time: a slider drag's or a pointer drag's previews collapse while the core is busy (web/coalesce.js). */
const queue = createQueues();

const dom = createDom(root, {
  sealed: (ev) => secrets.holds(ev),
  raised: (el, show) => secrets.raise(el, show),
  // a click or change on a node the chrome made is the editor core's; a node the run worker's live views made (an id from the
  // view range up) is heard through `view` below, never here
  event: (node, kind, value) => {
    if (node < VIEW_NODE_BASE) queue.core.submit({ node, kind, replaces: kind === EVENT.INPUT, run: () => send("event", [node, kind, value, now()]) });
  },
  // an event from a node the chrome made (a dock's tab, gutter or box) is the editor core's, as encoded bytes; every other is a live view's
  view: (bytes, seen, node, kind = 0, replaces = false) => {
    const chrome = node !== undefined && node < VIEW_NODE_BASE;
    const run = chrome ? () => send("chromeevent", [bytes, now()]) : seen ? () => live("liveeventseen", [bytes, seen]) : () => live("liveevent", [bytes]);
    if (!chrome && node !== undefined && node !== gestureNode) {
      gestureNode = node;
      // a gesture that starts while the run worker is busy: its host is not stale, whatever was marked a moment ago
      dom.holdUpdating(node);
    }
    (chrome ? queue.core : queue.run).submit({ node: node ?? 0, kind, replaces, run });
  },
  // a key a table matched goes to the instance whose table it was (the page's routing rule is in dom.js)
  key: (instance, bytes) => {
    if (instance === INSTANCE.CORE) queue.core.submit({ node: -1, kind: 0, run: () => send("chromeevent", [bytes, now()]) });
    else queue.run.submit({ node: -2, kind: 0, run: () => live("liveevent", [bytes]) });
  },
  mountEditor: (_id, el) => {
    editor = createEditor(el, {
      edit: async (s, e, t, t0) => (await send("edit", [s, e, t, now()], t0)).code,
      replace: (t, caret, t0) => send("replace", [t, caret, now()], t0),
      undo: () => send("undo", [now()]),
      redo: () => send("redo", [now()]),
      compose: (on) => send("compose", [on ? 1 : 0, now()]),
      window: (lo, hi) => send("window", [lo, hi]),
      idle: () => host.pending() === 0,
      get log() { return eventLog ? eventLog.add : undefined; },
    });
  },
});

// a picked or dropped file goes to the run worker with the element's id (web/files.js)
createFiles(document, {
  idOf: (el) => dom.idOf(el),
  give: (node, control, files) => queue.run.submit({ node, kind: 0, run: () => live("livefiles", [node, control, files]) }),
  say,
  sealed: (ev) => secrets.holds(ev),
});

/** The page's own storage for the editor core, which asks by key and bytes. */
const storage = createStorage();

/** The GPU's programs and draws, on the canvases the run worker's views made; its answers go back to that instance. */
const gpu = createGpu({
  canvasOf: (node) => dom.nodeOf(node),
  makeCanvas: () => document.createElement("canvas"),
  answer: (bytes) => { void live("livegpu", [bytes]); },
});

/** The person's ring depth for the page's sound, in milliseconds: `page.html?audio-ring=40` (a shorter ring sounds sooner and glitches under a stall; audio.js). */
const ringMs = Number(new URLSearchParams(location.search).get("audio-ring"));

/** The sound the run makes: it asks the run worker for blocks when the device's ring runs low, and tells the run its underruns. */
const audio = createAudio({
  ringSeconds: ringMs > 0 ? ringMs / 1000 : undefined,
  AudioContext: globalThis.AudioContext ?? /** @type {any} */ (globalThis).webkitAudioContext,
  AudioWorkletNode: globalThis.AudioWorkletNode,
  Blob,
  URL,
  protocol: location.protocol,
  now: () => performance.now(),
  setTimer: (fn, ms) => setTimeout(fn, ms),
  clearTimer: (h) => clearTimeout(/** @type {any} */ (h)),
  pull: (blocks) => live("liveaudiopull", [blocks]),
  underruns: (total) => { void live("liveaudiounder", [total]); },
  say: (text) => say(text),
});

/** The in-page agent's calls of `sample` (web/agent.js): the core says when, and what each call and the end came to. */
const agent = createAgent({ core: (op, args) => send(op, args), claude: () => /** @type {any} */ (globalThis).claude, log: () => (eventLog ? eventLog.add : undefined) });

/** A Program's asks of `sample` (web/model.js): the core says when and what. */
const model = createModel({ claude: () => /** @type {any} */ (globalThis).claude });

/** A Program's tool calls and the listings ahead of them (web/tools.js): the core says when and what. */
const tools = createTools({ claude: () => /** @type {any} */ (globalThis).claude });

/** A Program's `Fetch` on a plain page (web/fetch.js): the core says when and what, and the browser sends it. */
const fetcher = createFetcher({
  secrets,
  fetch: (request) => fetch(request),
  Request: globalThis.Request,
  Headers: globalThis.Headers,
  setTimer: (fn, ms) => setTimeout(fn, ms),
  clearTimer: (h) => clearTimeout(h),
});

/** Where the page keeps the run's `persist` values: the artifact's `db`, else the browser's storage. */
const kept = createKeeper(globalThis, { say: (text) => say(text) });
watchHiding(document, window, kept, () => live("livekeep", []));

/** Where the relay sends what one instance said to the other (web/relay.js). */
const relayTo = {
  agent,
  ask: (/** @type {string} */ call) => model.perform(call),
  tool: (/** @type {string} */ call) => tools.perform(call),
  list: (/** @type {string} */ server) => tools.list(server),
  perform: (/** @type {string} */ call) => fetcher.perform(call),
  key: (/** @type {import("./secrets.js").KeyAsk} */ ask) => secrets.ask(ask),
  forgetKeys: (/** @type {string} */ file) => secrets.forget(file),
  kept,
  pictures: { decode: decodePicture, encode: encodePicture },
  core: (/** @type {string} */ op, /** @type {any[]} */ args) => send(op, args),
  live: (/** @type {string} */ op, /** @type {any[]} */ args) => live(op, args),
  // The run worker whose frame a request came in from: the relay stamps a download with it and drops the answer when it is
  // no longer current (e3B3nx).
  worker: () => host.runner.worker(),
  keys: (/** @type {number} */ instance, /** @type {Uint8Array} */ bytes) => dom.setKeys(instance, bytes),
  storage,
  offer,
  say: (/** @type {string} */ text) => say(text),
  console: tellConsole,
  reopened: () => deviceFeed.reopened(),
  gpu,
  audio,
};

/** @param {import("./abi.js").Frame} f */
function handle(f) {
  dom.apply(f);
  if (editor) {
    editor.applyStep(f);
    editor.paint(f);
  }
  if (f.panic) console.error("the core stopped and was restarted:", f.panic);
  for (const r of requestsOf(f)) {
    if (relayFromCore(f, r, relayTo)) continue;
    if (r.kind === REQUEST.TIMER) {
      clearTimeout(timer);
      timer = setTimeout(() => { void send("tick", [now()]); }, r.a);
    } else if (r.kind === REQUEST.NEED_WASM) {
      void send("bundle", [wasm]);
    } else if (r.kind === REQUEST.RUN) {
      void startRun(r.c, f.blob.slice(r.a, r.a + r.b), r.d);
    }
  }
}

/**
 * Runs what the core asked for on the run worker and hands the answer back; the core drops a
 * report whose text changed meanwhile. A job a newer one replaced before it was posted, a run the
 * core's restart threw away, and a run the watchdog lost (the recovery job answers for it) answer nothing. A job made
 * for a run worker since thrown away is not posted: the core is told, and makes it again.
 * @param {number} job
 * @param {Uint8Array} bytes
 * @param {number} made
 */
async function startRun(job, bytes, made) {
  const res = await host.run(job, bytes, made);
  if (res.cancelled || res.superseded || res.lost) return;
  if (res.dropped) {
    await send("rundropped", [job, res.replaced, now()]);
    return;
  }
  if (res.report) {
    // a report the core dropped as stale answers no frame: its views are stale too
    const shown = await send("report", [res.report]);
    if (shown.frame) {
      await live("liveshow", [0]);
      deviceFeed.reopened();
    }
  } else await send("runfailed", [job, res.failed || "the run stopped"]);
}

/** The browser's own text widths, made on the first ask. @type {ReturnType<typeof measureInDocument> | undefined} */
let measuring;

/** Gamepad and MIDI readings for the live views, started when the core names the devices a Control takes. */
/** The cover over the live views while a Control that takes a key or a device waits for the first gesture (`LOCKED`). */
const lock = createLockOverlay(document);

/** The run worker is gone or was replaced: what it told the page (its key table, its lock) is stale until the next one speaks. */
function forgetRun() {
  gestureNode = undefined; // the replaced run's node ids are gone, and may be given out again
  dom.clearKeys(INSTANCE.RUN);
  lock.set(false);
}

/**
 * The run worker was replaced, which the editor core hears of first: what it keeps of the run is for the next one. A job it had reported as deferred (waiting for the store or a replay) died with it, and no
 * run is pending to say so: the editor core is told it failed, or it would read "checking..." until the next edit. The core
 * ignores a job that is not the one it has out.
 */
function runReplaced() {
  forgetRun();
  void send("runreplaced", []);
  const job = host.runner.takeHeld();
  if (job !== null) void send("runfailed", [job, "the run worker was replaced"]);
}

const deviceFeed = createDeviceFeed({
  navigator,
  send: (event) => { void live("liveevent", [event]); },
  requestFrame: (cb) => requestAnimationFrame(cb),
  now: () => performance.now(),
});
// the page's first user gesture unlocks the devices (a browser gives MIDI only after one)
for (const kind of ["pointerdown", "keydown"]) {
  document.addEventListener?.(kind, (e) => {
    // a press in a key's dialog unlocks no device: nothing of it reaches the run
    if (secrets.holds(e)) return;
    deviceFeed.gesture();
    audio.gesture();
  }, { capture: true });
}

/** The display frames the run worker asks for (`FRAMES`): one in flight, latest wins, at most about half the worker
 * (web/frame-pace.js). */
const frames = createFramePace({
  requestFrame: (cb) => requestAnimationFrame(cb),
  now: () => performance.now(),
  send: (wallMs) => live("liveframe", [wallMs]),
});

/** The run worker was replaced by its watchdog: the editor core answers with a recovery job, unless the run was lost
 * `LOST_CAP` times in `LOST_WINDOW_MS`. */
async function runLost() {
  // the worker that told the page its key table, its lock and its frames is gone, recovered or not
  frames.set(false);
  forgetRun();
  gpu.reset();
  if (!losses.admit(now())) {
    say("The run stopped answering again and was not recovered.");
    await send("rungaveup", []);
    return;
  }
  say("The run stopped answering; it is being recovered.");
  await send("runlost", []);
}

/**
 * A call on the live views, and the frame it answers applied: patches to the page; a timer while a drag is in flight; and
 * for a release its commits, which go to the editor core so they are one step of the undo history.
 * @param {string} op
 * @param {any[]} args
 */
async function live(op, args) {
  const buf = await host.live(op, args);
  if (buf) await applyLive(buf);
}

/**
 * A frame from the run worker's live views, whether it answers a call or came from work a call left (`MORE`): applied to
 * the page, its requests carried out, and its edit handed to the editor core.
 * @param {ArrayBuffer} buf
 */
async function applyLive(buf) {
  let f;
  try {
    f = readFrame(buf);
  } catch (err) {
    console.error("the live views sent a frame the page cannot read", err);
    return;
  }
  dom.apply(f);
  for (const r of requestsOf(f)) {
    if (relayFromRun(f, r, relayTo)) continue;
    if (r.kind === REQUEST.FRAMES) {
      frames.set(r.a !== 0);
    } else if (r.kind === REQUEST.DEVICES) {
      deviceFeed.want({ gamepad: r.a !== 0, midi: r.b !== 0 });
    } else if (r.kind === REQUEST.LOCKED) {
      // a gesture the page has already had unlocks the views as they open (`reopened`): no cover to flash
      lock.set(r.a !== 0 && !deviceFeed.gestured());
    } else if (r.kind === REQUEST.MEASURE) {
      // a panel waits for widths: the browser's own, all of one frame's ask in one answer
      measuring ??= measureInDocument(document);
      void live("livemeasured", [measuring.answer(f.blob.slice(r.a, r.a + r.b))]);
    }
  }
  // a release's or an action's edits, one undo step in whichever files they name: the editor core reads the bytes
  if (f.commits.length) await send("commit", [f.commits, f.commitMoves, now()]);
}

/**
 * One call to the core, and the frame it answers with applied.
 * @param {string} op
 * @param {any[]} args
 * @param {number=} t0
 */
async function send(op, args, t0) {
  const r = await host.call(op, args, t0);
  if (r.frame) {
    handle(r.frame);
    host.record(r.trace);
  }
  return r;
}

/** Builds the page, then opens the document. @param {string} text @param {string=} panicMessage */
async function open(text, panicMessage) {
  text = normalizeText(text);
  await send("init", []);
  if (editor) editor.setText(text);
  // the Program and the packages' files open together, so the editor bar's picker lists each; the Program's text is the one the page holds now
  await send("loadTexts", [encodeOpen(openOfDocs(docs, docName, text)), now()]);
  if (panicMessage) await send("notice", [panicMessage]);
  await agent.reenable();
}

/** The core keeps failing: a fresh one shows the notice, and the text stays in a box that cannot change. @param {string} text @param {string} message */
async function giveUp(text, message) {
  stopped = true;
  await send("init", []);
  if (editor) {
    editor.setText(text);
    editor.freeze();
  }
  await send("stopped", [message]);
}

/** The core panicked: the page keeps the text, throws the core away and starts a fresh one. @param {string} message */
async function recover(message) {
  if (stopped) return;
  const text = editor ? editor.text() : lastText;
  lastText = text;
  const t = now();
  restarts = restarts.filter((r) => t - r < RESTART_WINDOW_MS);
  const over = restarts.length >= RESTART_CAP;
  restarts.push(t);
  editor = null;
  // the text comes back under the first file's name, though it may be another's (a Preset's): no key kept by name stays
  secrets.forgetAll();
  dom.reset();
  forgetRun();
  gpu.reset();
  await host.restart();
  if (over) await giveUp(text, message);
  else await open(text, message);
}

/** A timing readout for `?trace`: where a key's time goes, leg by leg. */
function traceView() {
  const pre = document.createElement("pre");
  pre.id = "wb-trace";
  document.body.appendChild(pre);
  const f = (/** @type {{ median: number, p95: number }} */ l) => `${l.median.toFixed(1)} / ${l.p95.toFixed(1)}`;
  const timer = setInterval(() => {
    if (!pre.isConnected) return clearInterval(timer);
    const s = host.summary("edit", 50);
    if (!s.calls) return;
    const len = editor ? editor.box().length : 0;
    pre.textContent =
      `last ${s.calls} edits, ms (median / p95), ${len} chars, frame ${s.frameBytes} bytes\n` +
      `event to post     ${f(s.eventToPost)}\n` +
      `post to worker    ${f(s.toWorker)}\n` +
      `wasm call         ${f(s.wasm)}\n` +
      `copy frame out    ${f(s.copyOut)}\n` +
      `worker to page    ${f(s.fromWorker)}\n` +
      `apply frame       ${f(s.applyFrame)}\n` +
      `event to DOM      ${f(s.eventToDom)}`;
  }, 500);
  /** @type {any} */ (window).wbTrace = () => host.trace.slice();
  // The run worker: how long each start took, and each run's post and finish (cancelled or not).
  /** @type {any} */ (window).wbRuns = () => ({ startMs: host.runner.startMs.slice(), runs: host.runner.runs.slice() });
  // To see the panic recovery by hand: call wbCrash() in the console; the page restarts the core and keeps the text.
  /** @type {any} */ (window).wbCrash = () => send("crash", []);
  // The live views: the bytes of one call on them (`wbLive("liveshow", [0])` answers the frame's length), for finding out why none show.
  /** @type {any} */ (window).wbLive = async (/** @type {string} */ op, /** @type {any[]} */ args) => (await host.live(op, args))?.byteLength ?? null;
}

async function main() {
  listenForEventsKey();
  addEventsButton();
  if (location.search.includes(EVENTS_WORD) || (location.hash || "").includes(EVENTS_WORD)) setEvents(true);
  wasm = await readWasm();
  docs = readDocs();
  if (docs.length) docName = docs[0].name;
  host = createHost(/** @type {ArrayBuffer} */ (wasm.buffer.slice(wasm.byteOffset, wasm.byteOffset + wasm.byteLength)), {
    onPanic: (m) => { void recover(m); },
    onLive: (buf) => { void applyLive(buf); },
    onRunLost: () => { void runLost(); },
    onRunReplaced: runReplaced,
    // a run worker that owes an answer past a quarter second: the views it drew show their last drawing, marked updating
    onRunBusy: (busy) => dom.updating(busy, gestureNode),
  });
  await host.start();
  if (location.search.includes("trace")) traceView();
  probeDownloads();
  void agent.probe();
  // the Program may ride as base64 (a file with a CR or a NUL the HTML parser would rewrite): its text is the decode
  lastText = docs.length ? textOf(docs[0]) : "";
  await open(lastText);
}

main().catch((e) => {
  root.textContent = `The page could not start: ${e && e.message ? e.message : e}`;
});
