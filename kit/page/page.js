// createPage: a composed run for a host page to build on (declared Controls, 2026-11-27; the view is the web,
// 2026-11-29: the page has no canvas of its own). It creates the run (kit/run, a display run under the real-time
// driver) and advances it on the frames the host gives it; turns key events into the declared Controls' page inputs,
// stamped with the device's own time; lists and drags Grips, each in its part's own frame; and holds the run locked
// until one gesture. It draws nothing, builds no UI and touches no DOM: a part's picture is its views', which the host
// mounts, and the frame source and the events are the host's, so Node tests drive it by hand.

import { createRun, createDriver, RunError } from "../run/index.js";
import { qText, toNumber, add, cmp } from "../define/rational.js";
import { msAfter, msFloor } from "./instant.js";
import { fileSiteOf, isUI } from "../define/index.js";
import { PAGE, CLOCKS } from "../workbench/index.js";
import { MAX_PAGE_DIAGNOSTICS } from "./codes.js";
import { keyMap, keyState } from "./keys.js";
import { createGripDesk } from "./grip-desk.js";
import { targetProblem } from "./writeback.js";
import { createControls } from "./controls.js";
import { PREVIEW } from "./preview.js";
import { createUnwritten } from "./unwritten.js";

/** @typedef {import("./codes.js").PageDiagnostic} PageDiagnostic */
/**
 * What createPage takes. `composed` is kit/workbench's composed record (its page entry's `controls`, the declared
 * Controls); `runtimes` kit/define's defineRuntime results; `packages` kit/package's loadPackage results (the content
 * keys kit/run gives the parts, and each part's UI, whose Grips the page lists); `requestFrame(callback)` asks for one
 * display frame, calling back with a time in milliseconds (requestAnimationFrame); `keys` the host's override of the
 * declared key codes, `{ "<code>": "<target>" }`; `texts` each part's Program text, by part, so a Grip whose argument
 * is not a literal shows disabled (H011); `run` more of createRun's options (seed, params, inputs, catchUp,
 * checkpointEvery, build: `build(part, params, { args })` also previews a Grip's argument).
 * @typedef {{ composed: any, runtimes: any[], packages?: any[], requestFrame: (callback: (ms: number) => void) => unknown, keys?: Record<string, string>, texts?: Record<string, string>, textFile?: import("./writeback.js").TextFile, run?: Record<string, any> }} PageOptions
 */

/** @param {unknown} e */
const messageOf = (e) => (e instanceof Error ? e.message : String(e));

/**
 * A part's UI among the packages a page was given: one whose UI is of the part's Dialect (by value, else by name). A
 * package entry is kit/package's loadPackage result, or anything with a `ui` (a test's `{ name, ui }`).
 * @param {any[]} packages @param {any} dialect
 */
function uiFor(packages, dialect) {
  for (const p of packages) {
    const ui = /** @type {any} */ (isUI(p) ? p : p?.ui);
    if (isUI(ui) && (/** @type {any} */ (ui).dialect === dialect || p.dialect === dialect || /** @type {any} */ (ui).package === dialect.name)) return /** @type {any} */ (ui);
  }
  return null;
}

/** @param {PageOptions} options */
export function createPage(options) {
  const { composed, runtimes, requestFrame } = options;
  const packages = options.packages ?? [];
  if (typeof requestFrame !== "function") throw new Error("createPage needs requestFrame(callback), the host's frame source (requestAnimationFrame in a browser)");
  /** The page's declared Controls, as composed, and the ones some wire takes: a key for any other is not the page's. */
  const allControls = /** @type {Record<string, any>} */ (composed.parts.find((/** @type {any} */ p) => p.name === PAGE && p.dialect === PAGE)?.controls ?? {});
  const wiredNames = new Set(composed.wires.flatMap((/** @type {{ from: string }} */ w) => (w.from.startsWith(`${PAGE}.out.`) ? [w.from.slice(PAGE.length + 5)] : [])));
  const controls = Object.fromEntries(Object.entries(allControls).filter(([n]) => wiredNames.has(n)));
  const keys = keyMap(allControls, options.keys ?? {});
  const held = keyState(allControls, keys);
  const run = createRun(composed, { ...(options.run ?? {}), runtimes, packages, frames: "display" });
  const driver = createDriver(run);
  /**
   * Whether display frames move the run's time: the composed record's clock source says (`run.clock`), and the page
   * assumes nothing. With clock "none" the frames the host gives still reach the host, and an input steps the run at once.
   */
  const driven = run.clock === CLOCKS.display;
  /** @type {PageDiagnostic[]} */
  const diagnostics = [];
  /** Adds a diagnostic, keeping the list to MAX_PAGE_DIAGNOSTICS (the oldest go, in place: hosts hold the array). @param {PageDiagnostic} d */
  const report = (d) => {
    diagnostics.push(d);
    if (diagnostics.length > MAX_PAGE_DIAGNOSTICS) diagnostics.splice(0, diagnostics.length - MAX_PAGE_DIAGNOSTICS);
  };
  /** Takes a diagnostic back out of the list (in place), once what it said no longer holds: a Grip enabled again. @param {PageDiagnostic} d */
  const retract = (d) => { const i = diagnostics.indexOf(d); if (i >= 0) diagnostics.splice(i, 1); };
  const now = () => qText(run.T);

  // the lock (requirement 13): a page whose Controls take keys, MIDI, a gamepad or direct latency waits for one gesture
  let locked = Object.values(controls).some((c) => c.decl.keys !== undefined || c.decl.midi !== undefined || c.decl.gamepad !== undefined || c.latency !== undefined);
  if (locked) driver.pause();
  /** @type {Array<() => unknown>} */
  const unlockHooks = [];
  /** The text Control that has focus, which takes every key. @type {string | null} */
  let focused = null;
  /** The last display frame: its wall time and the run's T after it, for device stamps. @type {{ ms: number, T: number } | null} */
  let lastFrame = null;

  // ---- Grips (requirements 7 and 8) ----
  /** Each part's UI compiled against its record, made once per record. @type {Map<string, { record: any, compiled: any }>} */
  const compiled = new Map();
  /** @param {string} part */
  const uiOfPart = (part) => {
    const cp = composed.parts.find((/** @type {any} */ p) => p.name === part);
    const rt = runtimes.find((r) => r.dialect?.name === cp?.dialect);
    return rt ? uiFor(packages, rt.dialect) : null;
  };
  /** The record in force for a part. @param {string} part @returns {Record<string, any>} */
  const recordOf = (part) => (run.composed ?? composed).parts.find((/** @type {any} */ p) => p.name === part)?.record ?? {};
  /** @param {string} part */
  const compiledOf = (part) => {
    const record = recordOf(part);
    const had = compiled.get(part);
    if (had && had.record === record) return had.compiled;
    const ui = uiOfPart(part);
    const c = ui ? ui.compile(record) : null;
    compiled.set(part, { record, compiled: c });
    return c;
  };
  /** The most answers `writeProblem` keeps: a bound, not a tuning. */
  const WRITTEN_MAX = 512;
  /**
   * Why a target cannot be written: its answer is a function of the target, the part's record, its text and the file the
   * text is, and nothing about a value, so it is kept while those stand. A check asks it for every value a view can send,
   * and every Grip and Control with a `to` asks it on every frame (README, "What a judgment costs").
   * @type {Map<string, { record: unknown, text: unknown, file: unknown, urls: unknown, answer: { code: string, message: string, fix?: string } | null }>}
   */
  const written = new Map();
  /** Why a target cannot be written, or null. @param {string} part @param {string} to */
  const writeProblem = (part, to) => {
    const record = recordOf(part), text = options.texts?.[part], file = options.textFile;
    const key = JSON.stringify([part, to]);
    const kept = written.get(key);
    // the file's URL set grows as texts are built, under one file object: its size is part of what the answer read
    const urls = file?.urls?.size;
    if (kept && kept.record === record && kept.text === text && kept.file === file && kept.urls === urls) return kept.answer;
    const answer = writeProblemOf(part, to);
    if (written.size >= WRITTEN_MAX) written.clear();
    written.set(key, { record, text, file, urls, answer });
    return answer;
  };
  /** @param {string} part @param {string} to */
  const writeProblemOf = (part, to) => {
    const record = recordOf(part);
    if (typeof to !== "string" || !/^(param|arg)\./.test(to)) return { code: "H011", message: `the target ${JSON.stringify(to)} is neither "param.<name>" nor "arg.<address>"` };
    const site = fileSiteOf(record, to);
    if (!site) return { code: "H011", message: `no call of part ${part}'s Program is at ${to}` };
    const text = options.texts?.[part];
    // with the text, write-back's own checks, the file the call was made in first
    if (text) return targetProblem(text, record, to, /** @type {import("./writeback.js").TextFile} */ (options.textFile));
    return site.calls > 1 ? { code: "H011", message: `this call runs ${site.calls} times, so its argument is not one value` } : null;
  };
  /** The previews that failed and were reported, by part and target, until one builds again. */
  const failing = new Set();
  /** Why a target cannot be checked or previewed here, or null: an argument is built, so the host must pass `run.build`. @param {string} to */
  const buildProblem = (to) => (to.startsWith("param.") || typeof options.run?.build === "function" ? null : `a Grip or a Control on an argument is checked by building the part with the argument overridden, and this page has no build: pass run: { build(part, params, { args }) }`);
  /**
   * Why a value is not one the param declares, or null: a number inside its min and max (whole when it says so), as
   * the Program's call site declares them (H012). A refusal reported here is not a throw.
   * @param {string} part @param {string} to @param {unknown} value
   */
  const declaredProblem = (part, to, value) => {
    if (typeof value !== "number") return null;
    const site = fileSiteOf(recordOf(part), to);
    if (!Number.isFinite(value)) return `${value} is not a finite number`;
    if (typeof site?.min === "number" && value < site.min) return `${value} is below the minimum ${site.min}`;
    if (typeof site?.max === "number" && value > site.max) return `${value} is above the maximum ${site.max}`;
    if (site?.whole && !Number.isInteger(value)) return `${value} is not a whole number`;
    return null;
  };
  /**
   * Previews a target's value through the log: a `param` input, or a `rebuild` built with the argument overridden
   * (createPage's `run.build`), logged at once (logNow), or, with `PREVIEW.CHECK`, only judged (preview.js's PREVIEW).
   * A preview whose build fails (no record, or a throw: the Grammar or the Dialect refused the value), or whose param
   * input the run refused or logged and did not apply (setParam), is skipped and reported once as H012, so the drag
   * goes on and its release gives the last value the run took. True when the run took it, or, with `PREVIEW.CHECK` (a
   * wired Control's commit, which has no preview to show), when the value is accepted: a param's value inside its
   * declared bounds and one the run would not refuse (run.refusal: built, and started, when build-time code reads
   * the param); an argument's built, so the page must have a build (a host mistake, thrown).
   * @param {string} part @param {string} to @param {unknown} value @param {string} what @param {import("./preview.js").PreviewMode} [how]
   */
  function preview(part, to, value, what, how = PREVIEW.LOG) {
    const log = how !== PREVIEW.CHECK;
    const param = to.startsWith("param.") ? to.slice(6) : null;
    const build = options.run?.build;
    const missing = buildProblem(to);
    if (missing) throw new Error(missing);
    const key = `${part} ${to}`;
    try {
      if (param !== null) {
        // a commit with no preview to log is checked against the declaration, then asked of the run, the one judge
        if (log) {
          // the call returning is not always the run taking the value: setParam reads the run's note too
          const refused = previewParam(part, param, value);
          if (refused.length) throw new Error(refused.map((d) => `${d.code} ${d.message}`).join("\n"));
        } else {
          const why = declaredProblem(part, to, value);
          if (why) throw new Error(why);
          // with nothing logged: what the run would refuse the value with, put in force now (a param its declaration
          // does not take, one the part does not build or start with, one built at build time with no build to do it)
          const refusal = run.refusal({ kind: "param", part, name: param, value });
          if (refusal) throw refusal;
        }
      } else {
        const record = /** @type {Function} */ (build)(part, { ...run.params(part) }, { args: { [to.slice(4)]: value } });
        if (record === null || typeof record !== "object") throw new Error("its build gave no record (the Program refused the value)");
        if (log) { logNow({ kind: "rebuild", part, record }); unwritten.record(part); }
      }
      failing.delete(key);
      return true;
    } catch (e) {
      if (!failing.has(key)) {
        failing.add(key);
        report({ code: "H012", severity: "error", message: `the preview of ${what} of part ${part} at ${to} = ${JSON.stringify(value)} does not build, so it is skipped and the drag goes on: ${messageOf(e)}`, T: now(), part });
      }
      return false;
    }
  }

  /**
   * Puts a param's value in force at once (logNow) and says what the run refused it with, empty when it was taken:
   * the diagnostics of the RunError it threw (refused before it was logged), or the run's own note that it was logged
   * and not applied. Behind a param or rebuild input of the part still waiting in the log (a param wire's, after a
   * step) the run judges the input as it applies, and the call returns: a caller that read only the throw took a
   * refused value for one in force, and a commit wrote it back to the text (issues 8hm9AK and 17VQjR). Every sender
   * of a param input the host commits by asks here: a Grip's drag and a Control's change (preview), and the host's own
   * param edit (the session's setParam).
   * @param {string} part @param {string} name @param {unknown} value @returns {Array<{ code: string, message: string, part?: string }>}
   */
  function setParam(part, name, value) {
    const noted = run.diagnostics.length;
    /** @type {{ T: import("../define/rational.js").Q }} */
    let entry;
    try { entry = logNow({ kind: "param", part, name, value }); } catch (e) {
      if (e instanceof RunError) return e.diagnostics;
      throw e;
    }
    // the run holds the value: taken (the run's params are the truth, and a note at this stamp may be another input's)
    if (Object.is(run.params(part)[name], value)) return [];
    const T = qText(entry.T);
    return run.diagnostics.slice(noted).filter((d) => d.severity === "error" && d.part === part && d.param === name && d.T === T).map((d) => ({ code: d.code, message: d.message, part }));
  }

  /** What previews have put in force that no write has taken yet (unwritten.js). */
  const unwritten = createUnwritten();
  /** Whether the run holds a param as set, not as its record declares it. @param {string} part @param {string} name */
  const isSet = (part, name) => Object.hasOwn(run.setParams(part), name);
  /**
   * `setParam` as a preview: the run takes it, and the value before is held until a write takes it or it is withdrawn.
   * @param {string} part @param {string} name @param {unknown} value
   */
  function previewParam(part, name, value) {
    // a param no longer set shows what a text declares, so nothing held of it is a preview still
    if (!isSet(part, name)) unwritten.forget(part, name);
    const before = run.params(part)[name];
    const refused = setParam(part, name, value);
    if (!refused.length) unwritten.param(part, name, before, value);
    return refused;
  }
  /**
   * Takes out the previews no write has taken: each held param goes back through the log to the value before it,
   * unless something else has set it since. Answers the parts whose record a preview changed: the host puts their
   * text's back.
   */
  function withdrawPreviews() {
    const { records, params } = unwritten.take();
    keepingLater(() => {
      for (const p of params) {
        // an edit of the text that declares the previewed value unsets it: what shows is then the text's
        if (!isSet(p.part, p.name) || !Object.is(run.params(p.part)[p.name], p.shown) || Object.is(p.shown, p.before)) continue;
        const refused = setParam(p.part, p.name, p.before);
        if (refused.length) report({ code: "H012", severity: "error", message: `the preview of param.${p.name} of part ${p.part} cannot be taken out, so the run keeps ${JSON.stringify(p.shown)}: ${refused.map((d) => `${d.code} ${d.message}`).join("; ")}`, T: now(), part: p.part });
      }
    });
    return records;
  }

  /**
   * A cancelled drag's way back, through the log as its previews went (logNow), so a replay reaches the same state: a
   * param's value before the drag, or the record the drag began on, itself (a host that tells its text's records by
   * identity still knows it).
   * @param {string} part @param {string} to @param {unknown} value @param {unknown} record
   */
  function restore(part, to, value, record) {
    failing.delete(`${part} ${to}`);
    if (to.startsWith("param.")) previewParam(part, to.slice(6), value);
    else logNow({ kind: "rebuild", part, record });
  }

  // ---- Grips (requirements 7 and 8): grip-desk.js ----
  const gripDesk = createGripDesk({ composed, uiOfPart, compiledOf, state: (part) => run.state(part), params: (part) => run.params(part), composedNow: () => run.composed ?? composed, siteOf: (part, to) => fileSiteOf(recordOf(part), to), writeProblem, preview, restore, report, retract, now });

  // ---- Controls with `to` (requirements 1, 2 and 8): controls.js ----
  const desk = createControls({ composed, controls, uiOfPart, compiledOf, writeProblem, preview, buildProblem, logInput: (e, event) => logInput(e, event), report, retract, now });

  /** Whether what is logged now is the kit's own, not a person's (`keepingLater`). */
  let keeping = false;
  /**
   * A person's input or edit made from an earlier point discards the later history a scrub kept (kit/run's
   * `dropLater`), before it is logged, so none of it is played on the way to the input's stamp. Only one the run would
   * take does (`run.takes`), so a refused or failed one keeps it all. @param {Record<string, any>} e
   */
  const branch = (e) => { if (run.later && !keeping && run.takes(e)) run.dropLater(); };
  /** Runs `fn`, and what it logs discards no later history. @template R @param {() => R} fn @returns {R} */
  const keepingLater = (fn) => {
    const was = keeping;
    keeping = true;
    try { return fn(); } finally { keeping = was; }
  };

  /**
   * The latest stamp the page has logged a page input at, in seconds: no later page input is stamped before it. The
   * run's T going back (a rewind takes the inputs after it off the log) clears it.
   */
  let latest = 0;
  /** The run's T when the page last looked (each frame, each input). */
  let latestAt = 0;
  /** Whether the log still holds an input stamped at `t` seconds: a rewind to exactly the page's last T drops one stamped ahead without T going back. @param {number} t */
  const logged = (t) => run.log.inputs.some((/** @type {{ kind: string, T: unknown }} */ e) => { const [n, d = "1"] = String(e.T).split("/"); return e.kind !== "frame" && Number(n) / Number(d) === t; });
  const latestNow = () => { const t = toNumber(run.T); if (t < latestAt || (latest > t && !logged(latest))) latest = 0; latestAt = t; return latest; };
  /** The first millisecond after the run's T, in seconds. */
  const afterNow = () => msAfter(run.T);
  /**
   * Logs a page input (a Control's record) at the event's device time when it has
   * one, else the first millisecond after T, and never before the latest stamp the page logged: inputs reach the
   * log in the order the page made them, so a blur's release cannot precede the press it releases.
   * @param {Record<string, any>} e @param {{ timeStamp?: number }} [event]
   */
  const logInput = (e, event = {}) => {
    // with no clock nothing maps a device time onto T, and no frame would reach a later stamp: the input makes its instant now
    if (!driven) return logNow(e);
    const T = Math.max(typeof event.timeStamp === "number" ? stampOf(event.timeStamp) : afterNow(), latestNow());
    branch({ ...e, T });
    latest = T;
    return run.input({ ...e, T });
  };
  /**
   * Logs a preview or a release (a Grip's, a part-local Control's) to take effect at once (kit/run's inputNow, at T or
   * the first millisecond after it), running or paused: a drag shows on a paused stage, and each of a target's previews
   * and its release takes effect in the order the page logged them, so a release is the last word on its target
   * (one stamped as a page input, at a device time that can stand ahead of T, would land after it). No later page
   * input is stamped before it. @param {Record<string, any>} e
   */
  const logNow = (e) => {
    branch(e);
    const entry = run.inputNow(e);
    latest = Math.max(latest, toNumber(entry.T));
    return entry;
  };
  /**
   * A device time (an event's timeStamp, in ms) as a stamp in seconds: mapped onto T through the last display frame,
   * never at or before the last instant run (then the first millisecond after it), never past the furthest the
   * following frame can reach (the run's catch-up cap past the last frame: a late frame callback runs capped), never
   * before the latest stamp the page logged, and while paused, or in a run with no clock (nothing maps wall time onto T), the next instant.
   * @param {number} ms
   */
  function stampOf(ms) {
    const after = Math.max(afterNow(), latestNow());
    if (driver.paused || !lastFrame || !driven) return after;
    const t = Math.round((lastFrame.T + (ms - lastFrame.ms) / 1000) * 1000) / 1000;
    const from = cmp(add(run.lastFrame, run.catchUp), run.T) > 0 ? run.lastFrame : run.T;
    const most = msFloor(add(from, run.catchUp)) / 1000;
    return Math.max(after, Math.min(t, most));
  }

  /**
   * The one gesture: the run started, then every hook (MIDI access, an AudioContext). A hook that throws is H014 (a
   * device adapter refused), and the other hooks and adapters still work: the run never stays paused for it.
   */
  function unlock() {
    if (!locked) return;
    locked = false;
    driver.resume();
    for (const h of unlockHooks) {
      try { h(); } catch (e) { report({ code: "H014", severity: "warning", message: `an unlock hook threw ${messageOf(e)}: that device is not available, and the other adapters still work`, T: now() }); }
    }
  }

  let generation = 0;
  /** The H004 that stopped the frame loop, or null. @type {PageDiagnostic | null} */
  let halted = null;
  /** @type {number | null} */
  let last = null;
  /** @param {number} gen @returns {(ms: number) => void} */
  const tick = (gen) => (ms) => {
    if (gen !== generation) return;
    const wall = last === null ? 0 : (ms - last) / 1000;
    last = ms;
    try {
      gripDesk.flush();
      desk.flush();
      if (wall > 0) driver.frame(wall);
      lastFrame = { ms, T: toNumber(run.T) };
      latestNow();
    } catch (e) {
      // a frame that throws would throw again on the next, so the loop stops and the host sees why
      const what = e instanceof Error ? `${e.name}: ${e.message}` : String(e);
      halted = { code: "H004", severity: "error", message: `a frame threw ${what}; the page stopped its frame loop (page.start() runs it again)`, T: now() };
      report(halted);
      generation += 1;
      return;
    }
    requestFrame(tick(gen));
  };

  return {
    run, driver, options,
    /** The page diagnostics, H…, in the order they arose. */
    diagnostics,
    /** Whether the page waits for its one gesture (requirement 13). */
    get locked() { return locked; },
    /** Asks for frames: each one advances the run by its wall time (the driver caps it). */
    start() { generation += 1; halted = null; last = null; requestFrame(tick(generation)); },
    /** Asks for no more frames; the run stays where it is. */
    stop() { generation += 1; },
    stampOf, unlock,
    /**
     * A param edit, in force at once: what the run refused it with (N008, N010, N017), empty when the run took it. One
     * the run logged and did not apply is refused by the run's note, as one it threw for is.
     */
    setParam: (/** @type {string} */ part, /** @type {string} */ name, /** @type {unknown} */ value) => {
      const refused = setParam(part, name, value);
      if (!refused.length) unwritten.forget(part, name);
      return refused;
    },
    /**
     * A view's param gesture (a `wb-param`, preview or release): `setParam`, held as a preview until a write takes it
     * when the param can be written. One that cannot is set for good.
     * @param {string} part @param {string} name @param {unknown} value
     */
    gestureParam: (part, name, value) => (writeProblem(part, `param.${name}`) ? setParam(part, name, value) : previewParam(part, name, value)),
    /** A view's argument edit, a preview or a release: its record for a part, in force at once (logNow). @param {string} part @param {Record<string, any>} record */
    logRebuild: (part, record) => { logNow({ kind: "rebuild", part, record }); unwritten.record(part); },
    withdrawPreviews,
    /**
     * A release is handed to the host to write: call what this answers as the write ends, written or refused. Until
     * then its preview is one `withdrawPreviews` takes out.
     * @param {{ part: string, to: string, value: unknown }} commit @returns {(written: boolean) => void}
     */
    releasing: (commit) => (commit.to.startsWith("param.") ? unwritten.releasing(commit.part, commit.to.slice(6), commit.value) : () => {}),
    /**
     * Runs `fn`, and what it logs discards no later history: the kit's own sends, not a person's (a view's drag the
     * host cancels because the run moved under it).
     */
    keepingLater,
    /** Every Grip now, each `at` a point of its part's own frame: what a view's snapshot lists and a view draws. */
    grips: gripDesk.list,
    /** Takes hold of a Grip at a point of its part's frame (grip-desk.js's `grab`). */
    grab: gripDesk.grab,
    /**
     * Cancels every Grip drag in flight, putting back through the log what a preview of it changed: a host calls it
     * before it moves the run along its timeline, so no preview of a drag that will never be released stays in force.
     * A drag that has previewed nothing logs nothing.
     */
    cancelDrags: () => gripDesk.cancel(),
    /**
     * Drops every Grip drag in flight and every preview waiting for its frame, logging nothing: a host calls it after it
     * moved the run (a scrub, a new text).
     */
    dropDrags: () => { gripDesk.drop(); desk.drop(); },
    /** Registers a hook the gesture calls (MIDI access, an AudioContext's resume). @param {() => unknown} hook */
    onUnlock(hook) { unlockHooks.push(hook); },
    /**
     * The page's Controls: the wired ones in declaration order, then each part's part-local ones; with `to`, their
     * part, target and H011 (`disabled`), and a keyed one's instances: what the generated controls view shows.
     */
    controls: desk.list,
    control: desk.control,
    /** What `control` would throw for a record, or null, with no effect (controls.js's `judge`): the render check's question. */
    controlProblem: desk.judge,
    /** The target and value a Control's release writes, with no effect, or null for one with no `to` (controls.js's `writes`). */
    controlWrites: desk.writes,
    /** Gives a text Control focus (it takes every key), or none. @param {string | null} name */
    focus(name) { focused = name; },
    /**
     * A key event (`{ type: "keydown" | "keyup", code, timeStamp? }`, a KeyboardEvent will do) as a page input: true
     * when the key is the page's (the host may then preventDefault), false while locked, while a text Control has
     * focus, or for a key no wired Control binds.
     * @param {{ type: string, code: string, timeStamp?: number }} event
     */
    key(event) {
      if (event.type !== "keydown" && event.type !== "keyup") return false;
      if (locked || focused !== null) return false;
      const hit = keys.get(event.code);
      if (!hit || !Object.hasOwn(controls, hit.control)) return false;
      const change = held.press(event.code, event.type === "keydown");
      if (change === undefined) return false;
      if (change) logInput({ kind: "control", part: PAGE, name: change.name, value: change.value }, event);
      return true;
    },
    /**
     * Why a part's target (`param.<name>` or `arg.<address>`) cannot be written, or null: no call of the record in
     * force is there, the call runs several times, or, given the part's text, the argument is not a literal (H011) or
     * the text is not the one the record was built from (H012). What a Grip or a Control with `to` is disabled by.
     */
    writeProblem,
    /**
     * The focus left: every held button and trigger is let go; the run goes on. The releases are the kit's own, so a
     * later history stays, and each is put at its end too: the press may be in it, with no release of its own.
     */
    blur() {
      for (const change of held.release()) {
        if (!Object.hasOwn(controls, change.name)) continue;
        const e = { kind: "control", part: PAGE, name: change.name, value: change.value };
        // the end's first: with no clock the release made now plays the history up to its stamp, which may be its end
        run.addLater(e);
        keepingLater(() => logInput(e));
      }
    },
    /** What a host UI shows next: the instant, the run's N diagnostics and the page's H ones. */
    status() {
      return {
        T: now(), seconds: run.seconds, clock: run.clock, timeline: run.timeline, paused: driver.paused, halted, locked,
        diagnostics: run.diagnostics, page: diagnostics,
      };
    },
    /** The run's why text (kit/run's run.why). @param {string} [part] @param {unknown} [since] */
    why: (part, since) => run.why(part, /** @type {any} */ (since)),
  };
}
