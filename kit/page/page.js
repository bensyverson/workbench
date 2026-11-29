// createPage: a composed run mounted on a canvas (the draw-list draft's ruling of 2026-11-26, leaf hca0YM; declared
// Controls, 2026-11-27). It creates the run (kit/run, a display run under the real-time driver) and advances it on the
// frames the host gives it; draws the shown part's Draw list each frame through the host's zoom and pan; turns key
// events into the declared Controls' page inputs, stamped with the device's own time; routes the pointer to the part
// under it; lists and drags Grips; holds the run locked until one gesture; and runs the draw-time profile check where
// it draws. It builds no UI and touches no DOM: the context, the frame source, the decoder and the events are the
// host's, so Node tests drive it by hand.

import { createRun, createDriver, pageView } from "../run/index.js";
import { drawCanvas } from "../draw/index.js";
import { qText, toNumber } from "../define/rational.js";
import { siteOf } from "../define/index.js";
import { PAGE } from "../compose/page.js";
import { CLOCKS } from "../compose/clock.js";
import { uiFor } from "../compose/page.js";
import { MAX_PAGE_DIAGNOSTICS } from "./codes.js";
import { keyMap, keyState } from "./keys.js";
import { decodeSources } from "./sources.js";
import { toStage, fromStage, hitsOf, edgeInto, intoPart, pointerRecord, PHASES } from "./pointer.js";
import { createGripDesk } from "./grip-desk.js";
import { targetProblem } from "./writeback.js";
import { createControls } from "./controls.js";
import { PREVIEW } from "./preview.js";

/** @typedef {import("./codes.js").PageDiagnostic} PageDiagnostic */
/** @typedef {import("./sources.js").Decode} Decode */
/**
 * What createPage takes. `composed` is kit/compose's built record (its `profile`, when it was built with one, is
 * the draw-time check's; its page entry's `controls`, the declared Controls); `runtimes` kit/define's defineRuntime
 * results; `packages` kit/package's loadPackage results (each image file's bytes, the content keys kit/run gives the
 * parts, and each part's UI, whose Grips the page lists); `context` a Canvas 2D context; `requestFrame(callback)` asks
 * for one display frame, calling back with a time in milliseconds (requestAnimationFrame); `decode(bytes, info)` turns
 * a PNG's bytes into a drawImage source, or a promise of one (createImageBitmap in a browser); `keys` the host's
 * override of the declared key codes, `{ "<code>": "<target>" }`; `texts` each part's Program text, by part, so a Grip
 * whose argument is not a literal shows disabled (H011); `run` more of createRun's options (seed, params, inputs,
 * catchUp, checkpointEvery, build: `build(part, params, { args })` also previews a Grip's argument).
 * @typedef {{ composed: any, runtimes: any[], packages?: any[], context: import("../draw/canvas.js").Context2D & { clearRect: Function }, requestFrame: (callback: (ms: number) => void) => unknown, decode?: Decode, keys?: Record<string, string>, texts?: Record<string, string>, run?: Record<string, any> }} PageOptions
 */

/** @param {unknown} e */
const messageOf = (e) => (e instanceof Error ? e.message : String(e));

/** @param {PageOptions} options */
export function createPage(options) {
  const { composed, runtimes, context: ctx, requestFrame } = options;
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
   * assumes nothing. With clock "none" the frames the host gives still paint, and an input steps the run at once.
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
  /** @type {Record<string, unknown>} */
  let sources = {};
  const now = () => qText(run.T);

  // the lock (requirement 13): a page whose Controls take keys, MIDI, a gamepad or direct latency waits for one gesture
  let locked = Object.values(controls).some((c) => c.decl.keys !== undefined || c.decl.midi !== undefined || c.decl.gamepad !== undefined || c.latency !== undefined);
  if (locked) driver.pause();
  /** @type {Array<() => unknown>} */
  const unlockHooks = [];
  /** The text Control that has focus, which takes every key. @type {string | null} */
  let focused = null;
  /** The host's zoom and pan of the stage: not logged, as a window size is not. */
  let viewport = { zoom: 1, pan: [0, 0] };
  /** The last display frame: its wall time and the run's T after it, for device stamps. @type {{ ms: number, T: number } | null} */
  let lastFrame = null;

  /** The page's view now, or null when there is nothing to draw (H002, reported once, at creation). */
  const view = () => {
    if (!composed.show || !composed.parts.some((/** @type {{ name: string }} */ p) => p.name === composed.show)) return null;
    const v = pageView(run, composed, runtimes);
    return v.port ? v : null;
  };
  const first = view();
  // a composition that shows a layout of views (kit/compose's layout) has no canvas stage to miss
  if (!first && !composed.layout) {
    const message = composed.show ? `the page shows ${composed.show}, which has no Draw output (a custom element stage or the text view draws it), so the canvas stays empty` : "the composition shows no part (.show(<part>) in the glue), so the canvas stays empty";
    report({ code: "H002", severity: "warning", message, T: now(), ...(composed.show ? { part: composed.show } : {}) });
  }
  /** The box in force: pageView's, which a rebuild that changes the shown picture's extent changes (leaf EggIAM). */
  let box = first?.box ?? null;
  const shown = composed.parts.find((/** @type {{ name: string }} */ p) => p.name === composed.show);
  if (first && !box && shown?.layer !== undefined) {
    report({ code: "H010", severity: "warning", message: `the page shows layer ${shown.name}, whose bottom frame ${shown.layer.frame} has no extent, so the page has no size and the canvas stays hidden (a layer has no text stage to fall back on)`, T: now(), part: shown.name });
  }
  /** @param {{ min: number[], max: number[] } | null} b */
  const sizeOf = (b) => (b ? { width: b.max[0] - b.min[0], height: b.max[1] - b.min[1] } : null);
  let size = sizeOf(box);

  const ready = decodeSources(composed.parts, runtimes, packages, options.decode).then((r) => {
    sources = r.sources;
    for (const p of r.problems) report({ code: "H003", severity: "warning", message: p.message, T: now(), part: p.part });
  });

  /**
   * The refusal last reported, so one refusal is one diagnostic while it lasts. Its key is what stays the same
   * while the picture moves: the output and the J codes the check found. @type {string | null}
   */
  let refused = null;
  /** Draws the shown list now, through the host's zoom and pan, and reports a draw-time refusal once. */
  function draw() {
    const v = view();
    // a host that keeps its canvas at the old size until it reads the new one is cleared over both
    const was = size;
    if (v?.box && box && (v.box.min.some((x, i) => x !== box?.min[i]) || v.box.max.some((x, i) => x !== box?.max[i]))) { box = v.box; size = sizeOf(box); }
    if (size) ctx.clearRect(0, 0, Math.max(size.width, was?.width ?? 0), Math.max(size.height, was?.height ?? 0));
    if (!v) return null;
    const moved = box && (box.min[0] !== 0 || box.min[1] !== 0);
    const zoomed = viewport.zoom !== 1 || viewport.pan[0] !== 0 || viewport.pan[1] !== 0;
    if (moved || zoomed) ctx.save();
    if (zoomed) { ctx.translate(viewport.pan[0], viewport.pan[1]); ctx.scale(viewport.zoom, viewport.zoom); }
    if (moved && box) ctx.translate(-box.min[0], -box.min[1]);
    drawCanvas(ctx, [...v.list], { images: v.images, sources });
    if (moved || zoomed) ctx.restore();
    const check = v.check;
    if (check && !check.ok) {
      const label = composed.profile.label;
      const why = check.diagnostics.map((d) => d.message.startsWith(`${label}: `) ? d.message.slice(label.length + 2) : d.message).join("; ");
      const key = `${v.part}.${v.port}: ${[...new Set(check.diagnostics.map((d) => d.code))].sort().join(" ")}`;
      if (key !== refused) {
        // the instant the shown list was committed at (null: its init's, at 0), not the frame's time
        const T = run.snapshot(v.part).T ?? "0";
        report({ code: "H001", severity: "error", message: `the ${label} refuses ${v.part}.out.${v.port} at T = ${T}: ${why}. The page draws it anyway, on Canvas`, T, part: v.part, check: check.diagnostics });
        refused = key;
      }
    } else refused = null;
    return v;
  }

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
  /** Why a target cannot be written, or null. @param {string} part @param {string} to */
  const writeProblem = (part, to) => {
    const record = recordOf(part);
    if (typeof to !== "string" || !/^(param|arg)\./.test(to)) return { code: "H011", message: `the target ${JSON.stringify(to)} is neither "param.<name>" nor "arg.<address>"` };
    const site = siteOf(record, to);
    if (!site) return { code: "H011", message: `no call of part ${part}'s Program is at ${to}` };
    if (site.calls > 1) return { code: "H011", message: `this call runs ${site.calls} times, so its argument is not one value` };
    const text = options.texts?.[part];
    return text ? targetProblem(text, record, to) : null;
  };
  /** The previews that failed and were reported, by part and target, until one builds again. */
  const failing = new Set();
  /** Why a target cannot be checked or previewed here, or null: an argument is built, so the host must pass `run.build`. @param {string} to */
  const buildProblem = (to) => (to.startsWith("param.") || typeof options.run?.build === "function" ? null : `a Grip or a Control on an argument is checked by building the part with the argument overridden, and this page has no build: pass run: { build(part, params, { args }) }`);
  /**
   * Why a value is not one the param declares, or null: a number inside its min and max (whole when it says so), which
   * a build would also refuse (H012). A page with no build, or a glue's rebuild that ignores params, has nothing else
   * to check a param commit against, and a refusal reported here is not a throw.
   * @param {string} part @param {string} to @param {unknown} value
   */
  const declaredProblem = (part, to, value) => {
    if (typeof value !== "number") return null;
    const site = siteOf(recordOf(part), to);
    if (!Number.isFinite(value)) return `${value} is not a finite number`;
    if (typeof site?.min === "number" && value < site.min) return `${value} is below the minimum ${site.min}`;
    if (typeof site?.max === "number" && value > site.max) return `${value} is above the maximum ${site.max}`;
    if (site?.whole && !Number.isInteger(value)) return `${value} is not a whole number`;
    return null;
  };
  /**
   * Previews a target's value through the log: a `param` input, or a `rebuild` built with the argument overridden
   * (createPage's `run.build`), logged at once (logNow), or, with `PREVIEW.CHECK`, only judged (preview.js's PREVIEW).
   * A preview whose build fails (no record, or a throw: the Grammar or the Dialect refused the value) is skipped and
   * reported once as H012, so the drag goes on and its release gives the last value that built. True when it was
   * logged, or, with `PREVIEW.CHECK` (a wired Control's commit, which has no preview to show), when the value is
   * accepted: a param's value inside its declared bounds, built when the page has a build; an argument's built, so the
   * page must have one (a host mistake, thrown).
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
        // a commit with no preview to log is checked against the declaration, then by building the part with the value
        if (log) logNow({ kind: "param", part, name: param, value });
        else {
          const why = declaredProblem(part, to, value);
          if (why) throw new Error(why);
          if (typeof build === "function") {
            const record = build(part, { ...run.params(part), [param]: value }, {});
            if (record === null || typeof record !== "object") throw new Error("its build gave no record (the Program refused the value)");
          }
        }
      } else {
        const record = /** @type {Function} */ (build)(part, { ...run.params(part) }, { args: { [to.slice(4)]: value } });
        if (record === null || typeof record !== "object") throw new Error("its build gave no record (the Program refused the value)");
        if (log) logNow({ kind: "rebuild", part, record });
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
   * A cancelled drag's way back, through the log as its previews went (logNow), so a replay reaches the same state: a
   * param's value before the drag, or the record the drag began on, itself (a host that tells its text's records by
   * identity still knows it).
   * @param {string} part @param {string} to @param {unknown} value @param {unknown} record
   */
  function restore(part, to, value, record) {
    failing.delete(`${part} ${to}`);
    if (to.startsWith("param.")) logNow({ kind: "param", part, name: to.slice(6), value });
    else logNow({ kind: "rebuild", part, record });
  }

  // ---- Grips (requirements 7 and 8): grip-desk.js ----
  const gripDesk = createGripDesk({ composed, uiOfPart, compiledOf, state: (part) => run.state(part), params: (part) => run.params(part), view, composedNow: () => run.composed ?? composed, siteOf: (part, to) => siteOf(recordOf(part), to), writeProblem, preview, restore, report, retract, now });

  // ---- Controls with `to` (requirements 1, 2 and 8): controls.js ----
  const desk = createControls({ composed, controls, uiOfPart, compiledOf, writeProblem, preview, buildProblem, logInput: (e, event) => logInput(e, event), report, retract, now });

  // ---- the pointer (requirements 5 and 10) ----
  /** The part a pointer is captured by, from its down to its up or cancel, and where it last was. @type {Map<number, { part: string, output: string, at?: number[] }>} */
  const captured = new Map();
  /** Which parts take the pointer, on which output. @param {string} part @param {string} output */
  const takes = (part, output) => composed.parts.find((/** @type {any} */ p) => p.name === part)?.pointer?.[output];
  /** The shown point's hits. @param {number} x @param {number} y */
  const hits = (x, y) => { const v = view(); return v ? hitsOf(v, toStage(x, y, viewport, box), run.composed ?? composed) : []; };
  /** The bottom part of the shown stage, and its output. */
  const bottom = () => {
    if (shown?.layer === undefined) return shown ? { part: shown.name, output: view()?.port ?? "view" } : null;
    /** @param {string} layer @returns {{ part: string, output: string }} */
    const under = (layer) => { const [part, , output] = composed.parts.find((/** @type {any} */ p) => p.name === layer).layer.inputs[0].split("."); return composed.parts.find((/** @type {any} */ p) => p.name === part)?.layer !== undefined ? under(part) : { part, output }; };
    return under(shown.name);
  };
  /**
   * A pointer event on the canvas (`{ type, x, y, pointerId, buttons, detail, deltaX, deltaY, shiftKey, altKey, metaKey,
   * ctrlKey, timeStamp? }`): logged for the topmost hit part that takes the pointer, else the next hit down, else the
   * bottom part; captured from a down to its up or cancel. True when a part took it. The first down unlocks the page.
   * @param {Record<string, any>} event
   */
  function pointer(event) {
    const phase = /** @type {Record<string, string>} */ (PHASES)[event.type];
    if (!phase) return false;
    if (locked) { if (phase !== "down") return false; unlock(); }
    const v = view();
    if (!v) return false;
    const point = toStage(event.x, event.y, viewport, box);
    const all = hitsOf(v, point, run.composed ?? composed);
    const id = Number(event.pointerId ?? 0);
    /** @type {{ part: string, output: string } | null} */
    let target = captured.get(id) ?? null;
    if (!target) {
      const hit = all.find((h) => takes(h.part, h.output));
      target = hit ? { part: hit.part, output: hit.output } : bottom();
    }
    if (!target || !takes(target.part, target.output)) return false;
    const at = intoPart(point, edgeInto(run.composed ?? composed, v.part, target.part, target.output));
    const own = all.find((h) => h.part === target.part);
    if (phase === "down") captured.set(id, { ...target, at });
    else if (captured.has(id)) /** @type {any} */ (captured.get(id)).at = at;
    if (phase === "up" || phase === "cancel") captured.delete(id);
    logInput({ kind: "pointer", part: target.part, output: target.output, value: pointerRecord(event, at, own?.id ?? "") }, event);
    return true;
  }

  /**
   * The latest stamp the page has logged a page input at, in seconds: no later page input is stamped before it. A
   * rewind starts a new branch (kit/run drops the inputs after it), so the run's T going back clears it.
   */
  let latest = 0;
  /** The run's T when the page last looked (each frame, each input). */
  let latestAt = 0;
  /** Whether the log still holds an input stamped at `t` seconds: a rewind to exactly the page's last T drops one stamped ahead without T going back. @param {number} t */
  const logged = (t) => run.log.inputs.some((/** @type {{ kind: string, T: unknown }} */ e) => { const [n, d = "1"] = String(e.T).split("/"); return e.kind !== "frame" && Number(n) / Number(d) === t; });
  const latestNow = () => { const t = toNumber(run.T); if (t < latestAt || (latest > t && !logged(latest))) latest = 0; latestAt = t; return latest; };
  /** The first millisecond after the run's T, in seconds. */
  const afterNow = () => (Math.floor(toNumber(run.T) * 1000) + 1) / 1000;
  /**
   * Logs a page input (a Control's record, a pointer event) at the event's device time when it has
   * one, else the first millisecond after T, and never before the latest stamp the page logged: inputs reach the
   * log in the order the page made them, so a blur's release cannot precede the press it releases.
   * @param {Record<string, any>} e @param {{ timeStamp?: number }} [event]
   */
  const logInput = (e, event = {}) => {
    // with no clock nothing maps a device time onto T, and no frame would reach a later stamp: the input makes its instant now
    if (!driven) return logNow(e);
    const T = Math.max(typeof event.timeStamp === "number" ? stampOf(event.timeStamp) : afterNow(), latestNow());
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
    const cap = toNumber(run.catchUp);
    const open = toNumber(run.lastFrame) + cap > toNumber(run.T);
    const most = Math.floor(((open ? toNumber(run.lastFrame) : toNumber(run.T)) + cap) * 1000) / 1000;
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
      draw();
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
    run, driver, ready, options,
    /** The canvas size the box in force needs, or null; a host resizes its canvas when this changes. */
    get size() { return size; },
    /** The page diagnostics, H…, in the order they arose. */
    diagnostics,
    /** The decoded image sources, by carried name (`<part>.<image>`). */
    get sources() { return sources; },
    /** Whether the page waits for its one gesture (requirement 13). */
    get locked() { return locked; },
    /** Asks for frames: each one advances the run by its wall time (the driver caps it) and draws. */
    start() { generation += 1; halted = null; last = null; requestFrame(tick(generation)); },
    /** Asks for no more frames; the run stays where it is. */
    stop() { generation += 1; },
    draw, stampOf, unlock,
    grips: gripDesk.list, grab: gripDesk.grab,
    /** Drops every Grip drag in flight, logging nothing: a host calls it after it moved the run (a scrub, a new text). */
    dropDrags: gripDesk.drop,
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
    pointer,
    /** The ops under a canvas point, topmost first, each in its part's own frame. @param {number} x @param {number} y */
    hits,
    /** A canvas point in the shown frame. @param {number} x @param {number} y */
    toStage: (x, y) => toStage(x, y, viewport, box),
    /** A shown-frame point in canvas pixels: toStage inverted, where a host draws its Grips. @param {number[]} p */
    fromStage: (p) => fromStage(p, viewport, box),
    /**
     * Why a part's target (`param.<name>` or `arg.<address>`) cannot be written, or null: no call of the record in
     * force is there, the call runs several times, or, given the part's text, the argument is not a literal (H011) or
     * the text is not the one the record was built from (H012). What a Grip or a Control with `to` is disabled by.
     */
    writeProblem,
    /** The host's zoom and pan of the stage (not logged). @param {{ zoom?: number, pan?: number[] }} v */
    setView(v) { viewport = { zoom: v.zoom ?? viewport.zoom, pan: v.pan ?? viewport.pan }; },
    /** The focus left: every held button and trigger is let go, and a captured pointer is cancelled; the run goes on. */
    blur() {
      for (const change of held.release()) if (Object.hasOwn(controls, change.name)) logInput({ kind: "control", part: PAGE, name: change.name, value: change.value });
      for (const [id, target] of captured) {
        logInput({ kind: "pointer", part: target.part, output: target.output, value: pointerRecord({ type: "pointercancel", pointerId: id }, target.at ?? [0, 0], "") });
      }
      captured.clear();
    },
    /** What a host UI shows next: the instant, the run's N diagnostics, the page's H ones, and the shown view. */
    status() {
      const v = view();
      return {
        T: now(), seconds: run.seconds, clock: run.clock, paused: driver.paused, halted, size, locked,
        view: v ? { part: v.part, port: v.port, ops: v.list.length, check: v.check } : null,
        diagnostics: run.diagnostics, page: diagnostics,
      };
    },
    /** The run's why text (kit/run's run.why). @param {string} [part] @param {unknown} [since] */
    why: (part, since) => run.why(part, /** @type {any} */ (since)),
  };
}
