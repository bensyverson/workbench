// A loaded workbench, running: kit/page's page, plus what the host adds on top of it: the scrubber (a rewind through
// the run, a step while paused), a param edit and a UI button as run inputs, and a snapshot for the panels each frame.
// It takes the canvas context and the frame source from the host, so Node tests drive it by hand. The UI's values,
// its Controls, its annotations and its sweeps are the kit's (kit/define's ui.compile, kit/page's sweepRuns). The
// stage side (project/2026-11-27-controls-draft.md, requirements 7 to 10): the Grips in canvas pixels and their drags,
// the host's zoom and pan, a custom element stage's events, and a new text of the Program put in force (`install`).

import { createPage, sweepRuns } from "../index.js";
import { RunError } from "../../run/index.js";
import { shownTiles, SeriesStore, numberPaths } from "./ui-eval.js";
import { createElementEvents } from "./element-events.js";
import { FIT } from "./viewport.js";
import { framesFor } from "../../define/index.js";
import { stackPlan } from "../../compose/index.js";
import { reachOf } from "../../compose/view-controls.js";
import { edgeInto, intoPart, fromPart } from "../pointer.js";

/** The phases a view's wb-grip takes: a commit is the default. */
const GRIP_PHASES = Object.freeze(["preview", "commit", "cancel"]);

/**
 * What a composed record says that a running session cannot take as an edit, by section, for telling a new text the
 * run can take from one that needs a new run. It is the whole record but what `install` hands the run or the run
 * plans again itself: each part's `record` (a rebuild input carries it), a wire's `convert` and a glue edge's `edge`
 * (planned from the records in force, kit/run's replan.js), and a glue edge's source `line`. So it holds no list of
 * what a composition is made of: a field kit/compose adds is compared, and a difference there is a new run, never an
 * edit accepted and not run (issue 43varg: the list this replaced lacked the glue's frame edges and a wire's options).
 * @param {any} c @returns {Record<string, string>}
 */
function shapeOf(c) {
  const { parts, wires, frames, ...rest } = c;
  return {
    parts: JSON.stringify((parts ?? []).map((/** @type {any} */ p) => (p.name === "page" ? p : { ...p, record: null }))),
    wires: JSON.stringify((wires ?? []).map((/** @type {any} */ { convert: _, ...w }) => w)),
    "frame edges": JSON.stringify((frames ?? []).map((/** @type {any} */ { edge: _, line: __, ...f }) => f)),
    ...Object.fromEntries(Object.entries(rest).map(([k, v]) => [k, JSON.stringify(v ?? null)])),
  };
}
/** The sections two composed records differ in (shapeOf's). @param {any} a @param {any} b @returns {string[]} */
function shapeDiff(a, b) {
  const x = shapeOf(a), y = shapeOf(b);
  return [...new Set([...Object.keys(x), ...Object.keys(y)])].filter((k) => x[k] !== y[k]);
}

/**
 * @typedef {object} SessionOptions
 * @property {any} context  a Canvas 2D context
 * @property {(callback: (ms: number) => void) => unknown} requestFrame
 * @property {(bytes: Uint8Array, info: any) => any} [decode]
 * @property {(snapshot: Snapshot) => void} [onFrame]  called after each display frame and each step, rewind or input made through the session
 * @property {{ inputs?: Array<Record<string, any>>, seed?: number }} [run]  a run to start from (Open on a failed test: its input log and seed)
 * @property {(message: string) => void} [onProblem]  a snapshot or an `onFrame` that throws, said once while it keeps throwing the same (the frames go on)
 * @property {(refusals: Array<{ code: string, severity: "error" | "warning", message: string, fix?: string }>) => void} [onStage]  a custom element's refusal found after its event (a preview that does not build when the frame builds it, H012), with its own code, for the stage's list; without it, said through onProblem
 * @property {(commit: { part: string, to: string, value: unknown }) => void} [onCommit]  a release to write back into the part's text (the editor's write, kit/page's writeBack): a Control with `to`, a Grip, a custom element's commit
 */

/**
 * What the panels show at one moment.
 * @typedef {object} Snapshot
 * @property {any} status  `page.status()`
 * @property {number} head  the furthest time the run has reached, which the scrubber's top is
 * @property {{ part: string, tiles: ReturnType<typeof shownTiles>, state: any, params: Record<string, any>, traces: { path: string, value: number }[] }[]} parts
 */

/** @typedef {{ running: boolean, progress: number, result: import("../sweep.js").Sweep | null, abort: AbortController }} SweepState */

/**
 * @param {import("./load.js").Loaded} loaded  a workbench that built (`composed` is not null)
 * @param {SessionOptions} options
 */
export function createSession(loaded, options) {
  const composed = loaded.composed;
  if (!composed) throw new Error("the workbench did not build, so there is nothing to run");
  const frame = options.requestFrame;
  /** @type {() => void} */
  let notify = () => {};
  /** Flushes a custom element's argument previews, once a frame (set below). @type {() => void} */
  let flushEdits = () => {};
  /** The user parts: not the page, not a layer. */
  const userParts = composed.parts.filter((/** @type {any} */ p) => p.name !== "page" && p.layer === undefined).map((/** @type {any} */ p) => /** @type {string} */ (p.name));
  /** Each part's Program text now (the glue's, or the preset's example): `install` changes it. @type {Record<string, string>} */
  const texts = loaded.source ? Object.fromEntries(userParts.map((/** @type {string} */ n) => [n, loaded.source])) : {};
  /** The build in force: `install` swaps in the new text's, so a preview builds the text the record came from. */
  let rebuild = loaded.rebuild;
  /** The composition the text in force built (`install` swaps it), whose records a workbench with no rebuild puts in force. */
  let textComposed = composed;
  /**
   * The records built from the text in force: its build's, `install`'s, and a build-time param's rebuild of it (a
   * preview built with an argument overridden is not one). A record in force that is not among them came from another
   * text (a scrub back past a write-back), and the session puts the text in force again (`restoreText`).
   * @type {WeakSet<object>}
   */
  let ofText = new WeakSet(composed.parts.map((/** @type {any} */ p) => p.record).filter((/** @type {unknown} */ r) => r !== null && typeof r === "object"));
  /** @param {string} part @param {Record<string, unknown>} params @param {{ args?: Record<string, unknown> }} [more] */
  const built = (part, params, more) => {
    const record = /** @type {NonNullable<typeof rebuild>} */ (rebuild)(part, params, more);
    if (record !== null && typeof record === "object" && !Object.keys(more?.args ?? {}).length) ofText.add(record);
    return record;
  };
  const page = createPage({
    composed, runtimes: loaded.runtimes, packages: loaded.packages.map((p) => p.loaded), context: options.context,
    requestFrame: (cb) => frame((ms) => { flushEdits(); cb(ms); notify(); }),
    texts,
    ...(options.decode ? { decode: options.decode } : {}),
    ...(loaded.rebuild || options.run ? { run: { ...(loaded.rebuild ? { build: built } : {}), ...(options.run ?? {}) } } : {}),
  });
  /** The record in force for a part (a rebuild changes it, one that keeps the key included). @param {string} part @returns {Record<string, any>} */
  const recordOf = (part) => (page.run.composed ?? composed).parts.find((/** @type {any} */ p) => p.name === part)?.record ?? {};
  const series = new SeriesStore();
  let head = 0;
  const uiOf = (/** @type {string} */ part) => {
    const dialect = composed.parts.find((/** @type {any} */ p) => p.name === part)?.dialect;
    return loaded.packages.find((p) => p.name === dialect)?.loaded.ui ?? null;
  };
  /**
   * Each runs component's sweep, by part and the component's id (its `y`): two parts' tiles with one label are two
   * sweeps. `result` is the last finished one; `progress` the running one's share done.
   * @type {Map<string, SweepState>}
   */
  const sweeps = new Map();
  /** @param {string} part @param {{ y: string }} spec */
  const sweepKey = (part, spec) => JSON.stringify([part, spec.y]);
  /** Each part's UI compiled against its record in force (kit/define's `ui.compile`), made once per record. @type {Map<string, { record: any, ui: import("../../define/ui/compile.js").UICompiled | null }>} */
  const compiled = new Map();
  /** @param {string} part */
  const compiledOf = (part) => {
    const record = recordOf(part);
    if (compiled.get(part)?.record !== record) compiled.set(part, { record, ui: uiOf(part)?.compile(record) ?? null });
    return compiled.get(part)?.ui ?? null;
  };
  /** The host's zoom and pan of the stage, which kit/page draws through (not logged). */
  /** @type {{ zoom: number, pan: number[] }} */
  let view = { zoom: FIT.zoom, pan: [...FIT.pan] };

  /** @returns {Snapshot} */
  function snapshot() {
    const status = page.status();
    head = Math.max(head, status.seconds);
    // the page and a layer have no state, params or UI of their own: a layer's picture is its producers'
    const parts = composed.parts.filter((/** @type {any} */ p) => p.name !== "page" && p.layer === undefined).map((/** @type {any} */ p) => {
      const state = page.run.state(p.name);
      // the run's params, which follow a rewind, not a copy of what the person set
      const params = page.run.params(p.name);
      const ui = compiledOf(p.name);
      const tiles = state && ui ? shownTiles(ui.evaluate(state, params).tiles) : [];
      for (const t of tiles) t.body.forEach((c, i) => plots(`${p.name}.${t.id}.${i}`, c, status.seconds));
      const traces = state ? numberPaths(state).map((path) => {
        const value = path.split(".").reduce((v, k) => v?.[k], state);
        series.add(`${p.name}/${path}`, status.seconds, value);
        return { path, value };
      }) : [];
      return { part: p.name, tiles, state, params, traces };
    });
    return { status, head, parts };
  }
  /** Records each plot component's value in the series store, under a key the page draws it from. @param {string} key @param {any} c @param {number} T */
  function plots(key, c, T) {
    if (c.kind === "plot") { series.add(key, T, c.y, c.window); c.key = key; }
    if (c.items) c.items.forEach((/** @type {any} */ i, /** @type {number} */ n) => plots(`${key}.${n}`, i, T));
  }
  /** The last problem said, so one that repeats every frame is said once. @type {string | null} */
  let said = null;
  /** Set by `stop()`: a stopped session tells its panels nothing more (a page loaded after it owns them). */
  let stopped = false;
  notify = () => {
    if (stopped) return;
    // the scrubber's top, whether or not a panel reads the snapshot
    head = Math.max(head, page.run.seconds);
    try { options.onFrame?.(snapshot()); said = null; } catch (e) {
      const m = `the panels threw: ${e instanceof Error ? e.message : e}`;
      if (m !== said) { said = m; options.onProblem?.(m); }
    }
  };
  const changed = () => { page.draw(); notify(); };

  /** @param {string} part @param {string} name @param {number | string | boolean} value @returns {Array<{ code: string, message: string, part?: string }>} */
  const setParam = (part, name, value) => {
    // in force at once, running or paused, as every preview and commit the host logs is: so they take effect in the
    // order they were logged, and a commit is the last word on its target (issue 7HuCx4)
    try { page.run.inputNow({ kind: "param", part, name, value }); } catch (e) {
      if (e instanceof RunError) { notify(); return /** @type {any[]} */ (e.diagnostics); }
      throw e;
    }
    notify();
    return [];
  };
  /** @param {string} control @param {Record<string, unknown>} value @param {{ timeStamp?: number, phase?: "preview" | "commit" }} [event] @returns {Array<{ code: string, message: string }>} */
  const control = (control, value, event = {}) => {
    /** @type {{ part: string, to: string, value: unknown } | null} */
    let commit;
    try { commit = page.control(control, { ...value }, event); } catch (e) {
      if (e instanceof RunError) { notify(); return /** @type {any[]} */ (e.diagnostics); }
      throw e;
    }
    if (commit) options.onCommit?.(commit);
    notify();
    return [];
  };
  /**
   * What `setParam` would refuse, with no effect: the run is asked (kit/run's `run.refusal`, the check its log makes,
   * run without logging), so this holds no rule of its own (issue kyX0WI: it read the rules beside the run, and
   * disagreed with it). A value that does not fit the param's declaration (N008),
   * a build-time param with no build to rebuild by (N010), one whose rebuild the Program refuses (N017: the run calls
   * the build to know).
   * @param {string} part @param {string} name @param {number | string | boolean} value @returns {{ code: string, message: string } | null}
   */
  const paramProblem = (part, name, value) => page.run.refusal({ kind: "param", part, name, value })?.diagnostics[0] ?? null;
  /** @param {{ code: string, severity: "error" | "warning", message: string, fix?: string }} r */
  const refuse = (r) => { if (options.onStage) options.onStage([r]); else options.onProblem?.(`${r.code} ${r.message}`); };
  const elements = createElementEvents({
    shown: () => String(composed.show ?? ""),
    controls: () => /** @type {Array<{ name: string }>} */ (page.controls()),
    // the Controls a view may play are the composed record's to say (kit/compose's viewControls): nothing is derived here
    reach: (part, view) => reachOf(composed.viewControls, part, view),
    control, setParam,
    controlProblem: (name, record, event) => page.controlProblem(name, record, event),
    paramProblem,
    writeProblem: (part, to) => page.writeProblem(part, to),
    declares: (part, name) => Object.hasOwn(recordOf(part).params ?? {}, name),
    build: (part, to, value) => {
      if (!rebuild) throw new Error("this workbench has no build to preview an argument with");
      return rebuild(part, { ...page.run.params(part) }, { args: { [to.slice(4)]: value } });
    },
    // a preview as a commit, at once: the commit (and the write-back's rebuild after it) is never overtaken by a preview
    logRebuild: (part, record) => { page.run.inputNow({ kind: "rebuild", part, record }); },
    commit: (c) => options.onCommit?.(c),
    refused: (r) => refuse(r),
  });
  flushEdits = () => elements.flush();

  /** Each part whose text failed to rebuild after a scrub: the record in force it left and the params it was built with. @type {Map<string, { was: object, params: string }>} */
  const unrestored = new Map();
  /** The parts whose failed restore was said, once per text. */
  const unrestoredSaid = new Set();
  /**
   * Puts a record of the text in force at once (kit/run's inputNow: no frame shows the text new and the record old),
   * and, for each param whose declared value it changes from `was`'s, that value, unless the run already has it.
   * @param {string} part @param {Record<string, any>} record @param {Record<string, any>} was
   */
  function putInForce(part, record, was) {
    ofText.add(record);
    page.run.inputNow({ kind: "rebuild", part, record });
    const now = page.run.params(part);
    for (const [name, decl] of Object.entries(/** @type {Record<string, any>} */ (record.params ?? {}))) {
      if (decl?.value !== was.params?.[name]?.value && decl?.value !== now[name]) {
        try { page.run.inputNow({ kind: "param", part, name, value: decl.value }); } catch (e) { if (!(e instanceof RunError)) throw e; }
      }
    }
  }
  /**
   * The text is the source of truth, and a rewind is a branch of the run, not of the text (the integrator's ruling,
   * 2026-11-27): after a scrub or a seek, each part whose record in force is not the text's gets the text's, built with
   * the run's params, at the new T, as `install` does.
   */
  function restoreText() {
    for (const part of userParts) {
      const was = recordOf(part);
      if (ofText.has(was)) continue;
      // the same record in force and params rebuild the same way: a scrub held there does not log the failure again
      const params = JSON.stringify(page.run.params(part));
      const last = unrestored.get(part);
      if (last && last.was === was && last.params === params) continue;
      const record = rebuild ? built(part, { ...page.run.params(part) }) : textComposed.parts.find((/** @type {any} */ p) => p.name === part)?.record;
      if (!record) continue;
      putInForce(part, record, was);
      if (ofText.has(recordOf(part))) { unrestored.delete(part); continue; }
      unrestored.set(part, { was, params });
      if (unrestoredSaid.has(part)) continue;
      unrestoredSaid.add(part);
      const why = (/** @type {Array<{ code: string, message: string }>} */ (page.run.builds.at(-1)?.diagnostics ?? [])).map((d) => `${d.code} ${d.message}`).join("; ");
      refuse({ code: "H012", severity: "error", message: `the text's record of part ${part} does not rebuild at T = ${page.run.seconds}, so the record in force is not the text's: ${why}`, fix: "edit the text and Apply it" });
    }
  }

  // ---- views (project/2026-11-29-view-contract-draft.md): a view's snapshot, its events, a stack's placement ----
  /** A part's Dialect, from its package. @param {string} part */
  const dialectOf = (part) => {
    const name = composed.parts.find((/** @type {any} */ p) => p.name === part)?.dialect;
    return loaded.packages.find((p) => p.name === name)?.loaded.dialect ?? null;
  };
  /** A view a part's UI declares, or null. @param {string} part @param {string} view */
  const viewOf = (part, view) => { const views = uiOf(part)?.views ?? {}; return Object.hasOwn(views, view) ? views[view] : null; };
  /** Each part's frames (dims, extents, Dialect edges) for its record in force, made once per record. @type {Map<string, { record: any, frames: ReturnType<typeof framesFor> }>} */
  const framed = new Map();
  /** @param {string} part */
  const framesNow = (part) => {
    const record = recordOf(part);
    const dialect = dialectOf(part);
    if (!dialect) return null;
    if (framed.get(part)?.record !== record) framed.set(part, { record, frames: framesFor(dialect, record) });
    return framed.get(part)?.frames ?? null;
  };
  /** The frame a Grip's points are in: its own `frame`, else the one frame the UI's views draw in. @param {any} ui @param {any} decl */
  const gripFrame = (ui, decl) => {
    if (typeof decl?.frame === "string") return decl.frame;
    const drawn = [...new Set(Object.values(/** @type {Record<string, any>} */ (ui?.views ?? {})).map((v) => v.frame).filter((f) => typeof f === "string"))];
    return drawn.length === 1 ? drawn[0] : null;
  };
  /** The edge kit/page's Grips reach a part through (the shown layer's, else none): a view's points are its part's own. @param {string} part */
  const gripEdge = (part) => {
    const shown = page.status().view;
    return shown ? edgeInto(page.run.composed ?? composed, shown.part, part, String(uiOf(part)?.stage?.draw ?? "view")) : null;
  };
  /** @param {unknown} v @returns {any} */
  const frozen = (v) => { if (v !== null && typeof v === "object" && !Object.isFrozen(v)) { Object.freeze(v); for (const x of Object.values(v)) frozen(x); } return v; };
  /** The failed reads said, once each. */
  const readsSaid = new Set();
  /** The drags a view's wb-grip events hold, by part, Grip and index. @type {Map<string, ReturnType<typeof page.grab>>} */
  const gripDrags = new Map();
  /** Drops every held drag, a view's and the page's own, logging nothing: the run moved under them (a scrub, a seek, a new text). */
  const dropDrags = () => { gripDrags.clear(); page.dropDrags(); };
  /** @param {string} code @param {string} message @returns {{ code: string, severity: "error" | "warning", message: string }} */
  const no = (code, message) => ({ code, severity: code === "H011" ? "warning" : "error", message });
  /**
   * A view's wb-grip, `{ grip, index?, at, phase?, alt? }`: `at` is the pointer in the view's frame. The first event
   * of a Grip takes hold of it there (a commit alone is a whole drag from the Grip's own point); each event moves it,
   * so the value is kit/page's (grips.js: the kind's math, the target's range, the step); a preview shows through
   * the log, at most once a frame, and a commit hands `{ part, to, value }` to onCommit, as a Grip drawn by the host does.
   * A `cancel` (it needs no `at`) drops the held drag and its preview: the record the drag began on is in force again,
   * through the log, and nothing is written back; with no drag held it does nothing. A held drag the page dropped
   * (grip-desk.js: the part's record changed other than by the drag) is forgotten, so the event begins a new one.
   * @param {string} part @param {any} d
   */
  function viewGrip(part, d) {
    const index = d.index === undefined ? 0 : d.index;
    const cancel = d.phase === "cancel";
    const point = Array.isArray(d.at) && d.at.length === 2 && d.at.every((/** @type {unknown} */ x) => typeof x === "number" && Number.isFinite(x));
    if (typeof d.grip !== "string" || !Number.isInteger(index) || !(point || (cancel && d.at === undefined)) || (d.phase !== undefined && !GRIP_PHASES.includes(d.phase))) {
      return [no("N012", `a view's wb-grip of part ${part} sent ${JSON.stringify(d)}, and its detail is { grip: "<grip>", index?: <n>, at: [<x>, <y>], phase?: "preview" | "commit" | "cancel" } (a cancel needs no at)`)];
    }
    const phase = d.phase === "preview" ? "preview" : "commit";
    const key = JSON.stringify([part, d.grip, index]);
    let held = gripDrags.get(key);
    if (held && !held.live) { gripDrags.delete(key); held = undefined; }
    if (cancel) {
      if (!held) return [];
      gripDrags.delete(key);
      held.cancel();
      notify();
      return [];
    }
    const edge = gripEdge(part);
    if (!held) {
      const all = page.grips().filter((g) => g.part === part);
      const g = all.find((x) => x.grip === d.grip && x.index === index);
      if (!g) return [no("H011", `a view's wb-grip names the Grip ${d.grip} [${index}], which part ${part} lacks: its Grips are ${[...new Set(all.map((x) => x.grip))].join(", ") || "none"}`)];
      if (g.disabled) return [no("H011", `a view's wb-grip of the Grip ${d.grip} [${index}] of part ${part}: ${g.disabled.message}`)];
      try { held = page.grab({ part, grip: d.grip, index }, phase === "commit" ? g.at : fromPart(d.at, edge)); } catch (e) { return [no("H011", `a view's wb-grip of the Grip ${d.grip} [${index}] of part ${part}: ${e instanceof Error ? e.message : e}`)]; }
      gripDrags.set(key, held);
    }
    held.move(fromPart(d.at, edge), { alt: !!d.alt });
    if (phase === "preview") return [];
    gripDrags.delete(key);
    const commit = held.release();
    if (commit) options.onCommit?.({ part, ...commit });
    notify();
    return [];
  }

  return {
    page, series, snapshot, compiledOf, recordOf,
    /** The layout the page shows (kit/compose's composed `layout`: a glue's, or the shown part's own UI's), or null. */
    layout: composed.layout ?? null,
    /**
     * What a view's custom element is handed, frozen: `T` (the run's time, for display), the part's committed `state`,
     * its `params`, its value `outputs`, this view's `reads` (a failed one is `{ error }`, listed once: H016), its
     * `grips` (those in the view's frame, each `{ id, index, kind, label?, at, disabled }`), its `frame` (`{ name,
     * extent }`, null when the view declares none) and `status` (`paused`; `live` false while scrubbed back). Null
     * for a view the part's UI lacks, or a part whose init failed.
     * @param {string} part @param {string} view
     */
    viewSnapshot(part, view) {
      const v = viewOf(part, view);
      const state = v ? page.run.state(part) : null;
      if (!v || state === null || state === undefined) return null;
      const params = page.run.params(part);
      const status = page.status();
      head = Math.max(head, status.seconds);
      const reads = compiledOf(part)?.reads(view, state, params) ?? {};
      for (const [name, value] of Object.entries(reads)) {
        const error = value !== null && typeof value === "object" && typeof (/** @type {any} */ (value)).error === "string" && Object.keys(value).length === 1 ? /** @type {any} */ (value).error : null;
        const said = `${part}.${view}.${name}: ${error}`;
        if (error === null || readsSaid.has(said)) continue;
        readsSaid.add(said);
        refuse({ code: "H016", severity: "error", message: `${part}.view.${view}'s read '${name}' failed, so it is { error } in the snapshot: ${error}` });
      }
      const dialect = dialectOf(part);
      /** @type {Record<string, unknown>} */
      const outputs = {};
      for (const o of Object.values(/** @type {Record<string, any>} */ (dialect?.seams?.out ?? {}))) {
        if (o.seam?.kind === "event" || o.seam?.kind === "draw") continue;
        try { outputs[o.name] = page.run.output(part, o.name); } catch { /* an output that cannot be read is left out */ }
      }
      const frame = typeof v.frame === "string" ? v.frame : null;
      const ui = uiOf(part);
      const edge = frame === null ? null : gripEdge(part);
      const grips = frame === null ? [] : page.grips().filter((g) => g.part === part && gripFrame(ui, g.decl) === frame)
        .map((g) => ({ id: g.grip, index: g.index, kind: g.kind, ...(g.label ? { label: g.label } : {}), at: intoPart(g.at, edge), disabled: !!g.disabled }));
      return frozen({
        T: status.seconds, state, params, outputs, reads, grips,
        frame: frame === null ? null : { name: frame, extent: framesNow(part)?.extents[frame] ?? null },
        status: { paused: !!status.paused, live: status.seconds >= head },
      });
    },
    /**
     * What decides a view's snapshot, as a list to compare: the part's state and record in force (by identity), its
     * params, the run's time, and whether it is paused and live. A host sets a snapshot only when one of these changed.
     * @param {string} part @returns {unknown[]}
     */
    viewInstant(part) {
      const status = page.status();
      head = Math.max(head, status.seconds);
      return [page.run.state(part), recordOf(part), JSON.stringify(page.run.params(part)), status.seconds, !!status.paused, status.seconds >= head];
    },
    /**
     * A view's event, for the view's own part: `wb-control`, `wb-param` and `wb-edit` as a custom element stage's are
     * checked (element-events.js), and `wb-grip` (above). A `wb-control` reaches only the Controls the part's own UI
     * declares, a shared one only over a wire to the part (N013 otherwise): the composed record's `viewControls` says
     * which, by view, so a sender that knows its view names it (`view`). The refusals with the kit's own codes, empty
     * when it was taken.
     * @param {string} part @param {string} type @param {any} detail @param {string} [view]
     */
    viewEvent(part, type, detail, view) {
      if (!userParts.includes(part)) return [no("N013", `a view's ${type} is of part ${JSON.stringify(part)}, which the composition lacks`)];
      return type === "wb-grip" ? viewGrip(part, detail ?? {}) : elements.handle(type, detail, part, view);
    },
    /**
     * What `viewEvent` would refuse for a view's `wb-control`, `wb-param` or `wb-edit`, with no effect: nothing is
     * logged, played or committed (element-events.js's `judge`: the same checks in the same order). The render check
     * asks it for every event a view's markup can send (kit/view's W009), so the check refuses what the host refuses.
     * Its answer is for the state the run is in: a keyed Control's instances, the arguments that are there. What it
     * cannot say: whether a Control's value written back builds (H012, the page's diagnostic). A `wb-grip` is not
     * judged: the fuzzer drags every Grip.
     * @param {string} part @param {string} type @param {any} detail @param {string} [view]
     * @returns {Array<{ code: string, severity: "error" | "warning", message: string, fix?: string }>}
     */
    viewJudge(part, type, detail, view) {
      if (!userParts.includes(part)) return [no("N013", `a view's ${type} is of part ${JSON.stringify(part)}, which the composition lacks`)];
      return type === "wb-grip" ? [] : elements.judge(type, detail, part, view);
    },
    /**
     * A stack of the layout, planned for the records in force (kit/compose's stackPlan): its box and each view's
     * placement in it, or the message of a plan that failed.
     * @param {any} node  a `stack` node of `layout`
     */
    stack: (node) => stackPlan(page.run.composed ?? composed, node, (name) => (userParts.includes(name) ? framesNow(name) : null)),
    /** A part's text view (its Dialect's `text(state)`), which a view that failed falls back to; the throw's message when it throws. @param {string} part */
    partText(part) {
      const state = page.run.state(part);
      try { return state === null || state === undefined ? "" : String(dialectOf(part)?.text(state) ?? ""); } catch (e) { return `the text view threw: ${e instanceof Error ? e.message : e}`; }
    },
    /** Each part's Program text, as the page reads it (`install` changes it). */
    texts,
    start() { if (stopped) throw new Error("this session is stopped, and a stopped session is final: create a new one"); page.start(); },
    /** Stops the frames and aborts every running sweep, so nothing of this session reaches the panels afterward. Final: a later sweep runs nothing, and start throws. */
    stop() { stopped = true; page.stop(); for (const s of sweeps.values()) s.abort.abort(); },
    pause() { page.driver.pause(); notify(); },
    resume() { page.driver.resume(); notify(); },
    /** One instant forward (paused or not). */
    step() { page.driver.step(); changed(); },
    /** Runs to `seconds` and stops there, paused: where Open puts a failed test, at the instant its expectation read (the scrubber's top is then that instant). @param {number} seconds */
    seek(seconds) {
      page.driver.pause();
      page.run.runUntil(seconds);
      dropDrags();
      restoreText();
      changed();
    },
    /** Moves to `seconds`: a rewind below where the run is, a run forward up to the furthest point it reached. Pauses. @param {number} seconds */
    scrub(seconds) {
      page.driver.pause();
      const t = Math.max(0, Math.min(seconds, head));
      if (t < page.run.seconds) page.run.rewind(t); else page.run.runUntil(t);
      dropDrags();
      restoreText();
      changed();
    },
    /** Whether every part's record in force was built from the text in force (a rewind past the session can leave one that was not). */
    textInForce: () => userParts.every((/** @type {string} */ part) => ofText.has(recordOf(part))),
    /**
     * A param edit, as a logged input in force at once, running or paused: the diagnostics
     * the run refused it with (N008: a value that does not fit the param's declaration; N010: a build-time param and
     * no build; N017: a build-time param's value the Program does not build with), empty when it was logged.
     */
    setParam,
    /**
     * A declared Control's change from an on-screen form or a custom element's wb-control, through kit/page's
     * `page.control`: a Control with an input logs it as the page's input, stamped from the event's own time when it
     * has one; one with `to` previews (`phase: "preview"`) or, released, hands its commit to `onCommit`. Throws for a
     * Control the page lacks, and a run's refusal (N012: a value that does not fit) comes back as its diagnostics.
     */
    control,
    /**
     * The on-screen forms the generated controls view shows: each wired Control in declaration order, then each part's
     * part-local one, with what a form needs (its kind, label and kind keys, `keyed`, a keyed one's `instances`, and
     * with `to` its part, target and `disabled`). An unwired Control with an input has no form.
     */
    forms: () => page.controls().map((c) => {
      const { each: _, ...decl } = c.decl ?? {};
      return {
        name: c.name, kind: c.kind, records: c.records, ...(decl.label ? { label: decl.label } : {}), ...decl, keyed: !!c.keyed,
        ...(c.local ? { local: true } : {}), ...(c.part ? { part: c.part } : {}), ...(c.to ? { to: c.to, disabled: c.disabled } : {}), ...(c.instances ? { instances: c.instances } : {}),
      };
    }),
    /** A param's annotation in the params view (the compiled UI's `annotation`). @param {string} part @param {string} name @param {any} state @param {Record<string, any>} params */
    paramAnnotation: (part, name, state, params) => compiledOf(part)?.annotation("params", name, state, params) ?? {},
    /**
     * A runs tile's sweep (kit/page's sweepRuns), in slices that yield, so the page stays live; one of the same
     * component already running is cancelled. Its state is `sweepState`, and each change notifies.
     * @param {string} part @param {any} spec @returns {Promise<import("../sweep.js").Sweep>}
     */
    async sweep(part, spec) {
      if (stopped) return { points: [], cancelled: true };
      const key = sweepKey(part, spec);
      const was = sweeps.get(key);
      was?.abort.abort();
      const ui = compiledOf(part);
      if (!ui) return { points: [], error: `part ${part} has no UI` };
      const abort = new AbortController();
      /** @type {SweepState} */
      const state = { running: true, progress: 0, result: was?.result ?? null, abort };
      sweeps.set(key, state);
      notify();
      const r = await sweepRuns({ composed, runtimes: loaded.runtimes, packages: loaded.packages.map((p) => p.loaded), part, spec, compiled: ui, ...(loaded.rebuild ? { build: loaded.rebuild } : {}), signal: abort.signal, onProgress: (f) => { state.progress = f; notify(); } });
      // a sweep a rerun cancelled leaves the rerun's state alone
      if (sweeps.get(key) === state) { Object.assign(state, { running: false, ...(r.cancelled ? {} : { result: r }) }); notify(); }
      return r;
    },
    /** A component's sweep as it stands, or null when none ran. @param {string} part @param {{ y: string }} spec */
    sweepState(part, spec) {
      const s = sweeps.get(sweepKey(part, spec));
      return s ? { running: s.running, progress: s.progress, result: s.result } : null;
    },
    /** Cancels a component's running sweep. @param {string} part @param {{ y: string }} spec */
    cancelSweep(part, spec) { sweeps.get(sweepKey(part, spec))?.abort.abort(); },
    /** A key as the page's control: true when it was one (the host prevents its default). @param {{ type: string, code: string }} event */
    key: (event) => page.key(event),
    why: () => page.why(),

    /**
     * The Grips over the stage, in canvas pixels (kit/page's `page.grips()` through the zoom and pan): what the host
     * draws in a layer above the canvas, a disabled one with its H011.
     */
    grips: () => page.grips().map((g) => {
      const [x, y] = page.fromStage(g.at);
      return { part: g.part, grip: g.grip, index: g.index, kind: g.kind, ...(g.label ? { label: g.label } : {}), x, y, to: g.to, disabled: g.disabled };
    }),
    /**
     * Takes hold of a Grip at a canvas point: its moves preview through the log (kit/page's `page.grab`, at most one
     * input a frame), and its release hands `{ part, to, value }` to `onCommit` and returns it; `cancel()` drops the
     * drag and its preview instead. A drag the page dropped (a scrub, a new text, another edit's record) releases null.
     * @param {{ part: string, grip: string, index: number }} ref @param {number} x @param {number} y
     */
    grab(ref, x, y) {
      const drag = page.grab(ref, page.toStage(x, y));
      return {
        /** @param {number} px @param {number} py @param {{ alt?: boolean }} [o] */
        move: (px, py, o = {}) => drag.move(page.toStage(px, py), o),
        release() {
          const released = drag.release();
          const commit = released ? { part: ref.part, ...released } : null;
          if (commit) options.onCommit?.(commit);
          notify();
          return commit;
        },
        cancel() { drag.cancel(); notify(); },
      };
    },
    /** The host's zoom and pan now. */
    get view() { return { zoom: view.zoom, pan: [...view.pan] }; },
    /** Sets the zoom and pan (viewport.js's navigator gives them) and draws through it: not logged. @param {{ zoom: number, pan: readonly number[] }} v */
    setView(v) { view = { zoom: v.zoom, pan: [...v.pan] }; page.setView(view); changed(); },
    /** Fit: the unzoomed stage. */
    fit() { view = { zoom: FIT.zoom, pan: [...FIT.pan] }; page.setView(view); changed(); },
    /**
     * A custom element stage's event (`wb-control`, `wb-param`, `wb-edit`, element-events.js): the refusals with the
     * kit's own codes, empty when it was logged.
     * @param {string} type @param {any} detail
     */
    element: (type, detail) => elements.handle(type, detail),
    /**
     * A new text of the Program put in force (load.js's `reloadText` built it): when the composed record differs only
     * in its parts' records (`shapeOf`: the same parts, wires and their options, glue frame edges, layout, shown part
     * and clock), each part's rebuild is logged (built with the run's params, so the record is the last
     * preview's and the part does not restart again), a param whose declared value changed gets it as an input, and
     * the texts follow. Otherwise the run cannot take it: `{ ok: false, reload: true, why }`, and the host starts a new
     * run on it.
     * @param {import("./load.js").Loaded} next
     * @returns {{ ok: true } | { ok: false, reload: true, why: string }}
     */
    install(next) {
      if (!next.composed) return { ok: false, reload: true, why: "the text did not build" };
      const differs = shapeDiff(next.composed, composed);
      if (differs.length) return { ok: false, reload: true, why: `the composition changed in more than its parts' records (its ${differs.join(", ")}), which a run cannot take as an edit, so it runs again as a new run` };
      dropDrags();
      rebuild = next.rebuild;
      textComposed = next.composed;
      ofText = new WeakSet();
      unrestored.clear();
      unrestoredSaid.clear();
      for (const part of userParts) {
        const was = recordOf(part);
        const record = next.rebuild ? built(part, { ...page.run.params(part) }) : next.composed.parts.find((/** @type {any} */ p) => p.name === part).record;
        if (next.source) texts[part] = next.source;
        putInForce(part, record, was);
      }
      changed();
      return { ok: true };
    },
  };
}
