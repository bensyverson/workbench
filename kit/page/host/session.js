// A loaded workbench, running: kit/page's page, plus what the host adds on top of it: the scrubber (a move along the
// run's timeline, which holds the Program's text; a step while paused), a param edit and a UI button as run inputs, and a snapshot for the panels each frame.
// It takes the frame source from the host and nothing of a canvas, so Node tests drive it by hand. The UI's values,
// its Controls, its annotations and its sweeps are the kit's (kit/define's ui.compile, kit/page's sweepRuns). It also
// holds what a view is handed and what a view sends (its snapshot, its events, a Grip's drag in the part's own
// frame), a view's events, and a new text of the Program put in force (`install`).

import { createPage, sweepRuns } from "../index.js";
import { RunError } from "../../run/index.js";
import { toNumber } from "../../define/rational.js";
import { shownTiles, SeriesStore, numberPaths } from "./ui-eval.js";
import { whyCache } from "./why-cache.js";
import { isPagePart, stackPlan, reachOf } from "../../workbench/index.js";
import { createElementEvents } from "./element-events.js";
import { textFileOf } from "../../core/text-file.js";
import { framesFor } from "../../define/index.js";
import { recordSchemas } from "../../view/drag.js";
import { declaredRanges } from "../../define/params.js";
import { createSessionText } from "./session-text.js";

/** The phases a view's wb-grip takes: a commit is the default. */
const GRIP_PHASES = Object.freeze(["preview", "commit", "cancel"]);

/**
 * @typedef {object} SessionOptions
 * @property {(callback: (ms: number) => void) => unknown} requestFrame
 * @property {(snapshot: Snapshot) => void} [onFrame]  called after each display frame and each step, rewind or input made through the session
 * @property {{ inputs?: Array<Record<string, any>>, seed?: number, build?: import("../../run/scheduler.js").RunOptions["build"] }} [run]  a run to start from (Open on a failed test: its input log and seed; `build` knows the texts of a log it holds)
 * @property {(load: import("../../core/load.js").Loaded) => void} [onText]  the run moved to another text of its timeline (a scrub, a seek, a step or Resume that played an edit again; not an `install`): the load that text was installed from, or the session's own for the first
 * @property {(message: string) => void} [onProblem]  a snapshot or an `onFrame` that throws, said once while it keeps throwing the same (the frames go on)
 * @property {(refusals: Array<{ code: string, severity: "error" | "warning", message: string, fix?: string }>) => void} [onStage]  a custom element's refusal found after its event (a preview that does not build when the frame builds it, H012), with its own code, for the page's diagnostics under `stage`; without it, said through onProblem
 * @property {(commit: { part: string, to: string, value: unknown }) => unknown} [onCommit]  a release to write back into the part's text (the editor's write, kit/page's writeBack): a Control with `to`, a Grip, a custom element's commit. Answers the write's end (a promise of `{ ok }`); until then, or with no answer, its preview is unwritten, and a scrub or a seek takes it out
 * @property {() => void} [onScrub]  the host is about to move the run along its timeline (a scrub or a seek), told before anything moves: a write asked for before must not land after it
 */

/**
 * What the panels show at one moment.
 * @typedef {object} Snapshot
 * @property {any} status  `page.status()`
 * @property {number} head  the scrubber's top: the end of the later history a scrub back kept, else the run's time
 * @property {boolean} timeline  whether the run has a timeline to scrub: false when its clock is "none", whose only history is the text's undo and the input log
 * @property {boolean} waiting the run is paused and a Control's input is logged ahead of it, so what it does is not shown until the run runs
 * @property {{ part: string, tiles: ReturnType<typeof shownTiles>, state: any, params: Record<string, any>, traces: { path: string, value: number }[] }[]} parts
 */

/** @typedef {{ running: boolean, progress: number, result: import("../sweep.js").Sweep | null, abort: AbortController }} SweepState */

/**
 * @param {import("../../core/load.js").Loaded} loaded  a workbench that built (`composed` is not null)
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
  /** The user parts: every part but the page. */
  const userParts = composed.parts.filter((/** @type {any} */ p) => !isPagePart(p)).map((/** @type {any} */ p) => /** @type {string} */ (p.name));
  const logBuild = options.run?.build;
  // the text in force, and which record is its own (session-text.js)
  const runText = createSessionText({
    loaded, composed, userParts, logBuild,
    // each is made further down, and none is called before the session is
    refuse: (r) => refuse(r), dropDrags: () => dropDrags(), notify: () => notify(),
    onProblem: (message) => options.onProblem?.(message),
  });
  const { texts, recordOf } = runText;
  const page = createPage({
    composed, runtimes: loaded.runtimes, packages: loaded.packages.map((p) => p.loaded),
    requestFrame: (cb) => frame((ms) => { flushEdits(); cb(ms); notify(); }),
    texts, textFile: textFileOf(loaded),
    // a handed log's build knows that log's texts alone, so beside a rebuild the run asks the session's, which turns to it
    // for those; `build: undefined` still means none
    ...(loaded.rebuild || options.run ? { run: { ...(loaded.rebuild ? { build: runText.build } : {}), ...(options.run ?? {}), ...(loaded.rebuild && logBuild ? { build: runText.build } : {}) } } : {}),
  });
  runText.attach(page);
  const series = new SeriesStore();
  /** The scrubber's top: where the later history ends (kit/run's `run.later`), else the run's time. */
  const headNow = () => (page.run.later ? toNumber(page.run.later) : page.run.seconds);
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
  /** @returns {Snapshot} */
  function snapshot() {
    const status = page.status();
    // the page has no state, params or UI of its own
    const parts = composed.parts.filter((/** @type {any} */ p) => !isPagePart(p)).map((/** @type {any} */ p) => {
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
    return { status, head: headNow(), timeline: status.timeline, waiting: status.paused && inputWaits(), parts };
  }
  /** Counts what a person sent: with the run's place and `drops`, what `inputWaits` is asked again for. */
  let sends = 0;
  /** The last answer of `inputWaits`, since reading the log copies all of it, and a paused page asks every frame. @type {{ at: string, waits: boolean }} */
  let waited = { at: "", waits: false };
  /** Whether a Control's input is logged ahead of the run: it takes effect when the run reaches it, not at once. */
  function inputWaits() {
    const at = `${sends} ${drops} ${page.run.seconds}`;
    if (waited.at !== at) {
      const ahead = (/** @type {{ kind: string, T: unknown }} */ e) => { const [n, d = "1"] = String(e.T).split("/"); return e.kind === "control" && Number(n) / Number(d) > page.run.seconds; };
      waited = { at, waits: page.run.log.inputs.some(ahead) };
    }
    return waited.waits;
  }
  /** Records each plot component's value in the series store, under a key the page draws it from. @param {string} key @param {any} c @param {number} T */
  function plots(key, c, T) {
    if (c.kind === "plot") { series.add(key, T, c.y, c.window); c.key = key; }
  }
  /** The last problem said, so one that repeats every frame is said once. @type {string | null} */
  let said = null;
  /** Set by `stop()`: a stopped session tells its panels nothing more (a page loaded after it owns them). */
  let stopped = false;
  /** The load of the text last told to the host: the run's own moves along its timeline change it (`onText`). */
  let told = loaded;
  notify = () => {
    if (stopped) return;
    const { load } = runText.text;
    if (load && load !== told) {
      told = load;
      try { options.onText?.(load); } catch (e) { options.onProblem?.(`the host threw on being told the text moved: ${e instanceof Error ? e.message : e}`); }
    }
    try { options.onFrame?.(snapshot()); said = null; } catch (e) {
      const m = `the panels threw: ${e instanceof Error ? e.message : e}`;
      if (m !== said) { said = m; options.onProblem?.(m); }
    }
  };

  /**
   * Puts a param's value in force and says what the run refused it with, empty when it was taken: kit/page's
   * `page.setParam`, the one function that reads whether the run took a param input (its throw, or its note of an
   * input it logged and did not apply), which a Control's commit and a Grip's release ask too. In force at once,
   * running or paused, as every preview and commit the host logs is: so they take effect in the order they were
   * logged, and a commit is the last word on its target (issue 7HuCx4).
   * @param {string} part @param {string} name @param {number | string | boolean} value @returns {Array<{ code: string, message: string, part?: string }>}
   */
  const setParam = (part, name, value) => {
    const refused = page.setParam(part, name, value);
    notify();
    return refused;
  };
  /** A release handed to the host to write, whose end settles what its preview held. @param {{ part: string, to: string, value: unknown }} c */
  const released = (c) => {
    const ended = page.releasing(c);
    const end = /** @type {any} */ (options.onCommit?.(c));
    if (typeof end?.then === "function") end.then((/** @type {any} */ r) => ended(r?.ok === true), () => ended(false));
  };
  /**
   * Before the run moves along its timeline: the host is told, so no write asked for lands after the move, and what no
   * write has taken is taken out at this moment, through the log: a Grip drag in flight, and every other preview held.
   */
  const leaving = () => {
    page.driver.pause();
    options.onScrub?.();
    page.cancelDrags();
    runText.restore(page.withdrawPreviews());
  };
  /** @param {string} control @param {Record<string, unknown>} value @param {{ timeStamp?: number, phase?: "preview" | "commit" }} [event] @returns {Array<{ code: string, message: string }>} */
  const control = (control, value, event = {}) => {
    /** @type {{ part: string, to: string, value: unknown } | null} */
    let commit;
    try { commit = page.control(control, { ...value }, event); } catch (e) {
      if (e instanceof RunError) { notify(); return /** @type {any[]} */ (e.diagnostics); }
      throw e;
    }
    if (commit) released(commit);
    sends++;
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
    controls: () => /** @type {Array<{ name: string }>} */ (page.controls()),
    // the Controls a view may play are the composed record's to say (kit/workbench's viewControls): nothing is derived here
    reach: (part, view) => reachOf(composed.viewControls, part, view),
    control,
    setParam: (part, name, value) => { const refused = page.gestureParam(part, name, value); notify(); return refused; },
    controlProblem: (name, record, event) => page.controlProblem(name, record, event),
    paramProblem,
    writeProblem: (part, to) => page.writeProblem(part, to),
    declares: (part, name) => Object.hasOwn(recordOf(part).params ?? {}, name),
    build: (part, to, value) => {
      if (!runText.text.rebuild) throw new Error("this workbench has no build to preview an argument with");
      return runText.build(part, { ...page.run.params(part) }, { args: { [to.slice(4)]: value } });
    },
    // what a build reads besides its target and value: the text the record in force was built from, and the part's params
    buildStamp: (part) => [runText.text, recordOf(part), JSON.stringify(page.run.params(part))],
    // a preview as a commit, at once: the commit (and the write-back's rebuild after it) is never overtaken by a preview
    logRebuild: (part, record) => { page.logRebuild(part, record); },
    commit: released,
    refused: (r) => refuse(r),
  });
  flushEdits = () => elements.flush();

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
  /** @param {unknown} v @returns {any} */
  const frozen = (v) => { if (v !== null && typeof v === "object" && !Object.isFrozen(v)) { Object.freeze(v); for (const x of Object.values(v)) frozen(x); } return v; };
  /** The failed reads said, once each. */
  const readsSaid = new Set();
  /** The drags a view's wb-grip events hold, by part, Grip and index. @type {Map<string, ReturnType<typeof page.grab>>} */
  const gripDrags = new Map();
  /** How many times the run has moved under what is held (`drops`). */
  let drops = 0;
  /** Drops every held drag, logging nothing: the run moved under them (a scrub, a seek, a new text). */
  const dropDrags = () => { drops++; gripDrags.clear(); elements.drop(); page.dropDrags(); };
  /** @param {string} code @param {string} message @returns {{ code: string, severity: "error" | "warning", message: string }} */
  const no = (code, message) => ({ code, severity: code === "H011" ? "warning" : "error", message });
  /**
   * A view's wb-grip, `{ grip, index?, at, phase?, alt? }`: `at` is where the hand is, in the view's frame, which is the part's own. The first event
   * of a Grip takes hold of it there (a commit alone is a whole drag from the Grip's own point); each event moves it,
   * so the value is kit/page's (grips.js: the kind's math, the target's range, the step); a preview shows through
   * the log, at most once a frame, and a commit hands `{ part, to, value }` to onCommit.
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
    if (!held) {
      const all = page.grips().filter((g) => g.part === part);
      const g = all.find((x) => x.grip === d.grip && x.index === index);
      if (!g) return [no("H011", `a view's wb-grip names the Grip ${d.grip} [${index}], which part ${part} lacks: its Grips are ${[...new Set(all.map((x) => x.grip))].join(", ") || "none"}`)];
      if (g.disabled) return [no("H011", `a view's wb-grip of the Grip ${d.grip} [${index}] of part ${part}: ${g.disabled.message}`)];
      try { held = page.grab({ part, grip: d.grip, index }, phase === "commit" ? g.at : d.at); } catch (e) { return [no("H011", `a view's wb-grip of the Grip ${d.grip} [${index}] of part ${part}: ${e instanceof Error ? e.message : e}`)]; }
      gripDrags.set(key, held);
    }
    held.move(d.at, { alt: !!d.alt });
    if (phase === "preview") return [];
    gripDrags.delete(key);
    const commit = held.release();
    if (commit) released({ part, ...commit });
    notify();
    return [];
  }

  return {
    page, series, snapshot, compiledOf, recordOf,
    /**
     * Counts each time the run moved under what a person holds (a scrub, a seek, a new text). A Grip's drag is dropped
     * here; a view holds its own record drag, so the stage that sees this change tells each view to cancel it.
     */
    get drops() { return drops; },
    /** The fields of each record Control a part's UI declares, which its render views' drags need. @param {string} part */
    controlRecords: (part) => recordSchemas(uiOf(part)),
    /** The layout the page shows (the composed record's `layout`: a workbench's, or the shown part's own UI's), or null. */
    layout: composed.layout ?? null,
    /**
     * What a view's custom element is handed, frozen: `T` (the run's time, for display), the part's committed `state`,
     * its `params`, their declared `ranges` (each `{ min, max, step? }`; none without both ends), its value `outputs`, this view's `reads` (a failed one is `{ error }`, listed once: H016), its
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
        if (o.seam?.kind === "event") continue;
        try { outputs[o.name] = page.run.output(part, o.name); } catch { /* an output that cannot be read is left out */ }
      }
      const frame = typeof v.frame === "string" ? v.frame : null;
      const ui = uiOf(part);
      const grips = frame === null ? [] : page.grips().filter((g) => g.part === part && gripFrame(ui, g.decl) === frame)
        .map((g) => ({ id: g.grip, index: g.index, kind: g.kind, ...(g.label ? { label: g.label } : {}), at: g.at, disabled: !!g.disabled }));
      return frozen({
        T: status.seconds, state, params, ranges: declaredRanges(recordOf(part).params), outputs, reads, grips,
        frame: frame === null ? null : { name: frame, extent: framesNow(part)?.extents[frame] ?? null },
        status: { paused: !!status.paused, live: !page.run.later },
      });
    },
    /**
     * What decides a view's snapshot, as a list to compare: the part's state and record in force (by identity), its
     * params, the run's time, and whether it is paused and live. A host sets a snapshot only when one of these changed.
     * @param {string} part @returns {unknown[]}
     */
    viewInstant(part) {
      const status = page.status();
      return [page.run.state(part), recordOf(part), JSON.stringify(page.run.params(part)), status.seconds, !!status.paused, !page.run.later];
    },
    /**
     * A view's event, for the view's own part: `wb-control`, `wb-param` and `wb-edit` are checked against the
     * declarations (element-events.js), and `wb-grip` (above). A `wb-control` reaches only the Controls the part's own UI
     * declares (N013 otherwise), and one the workbench file took away is dropped: the composed record's `viewControls`
     * says which, by view, so a sender that knows its view names it (`view`). The refusals with the kit's own codes,
     * empty when it was taken or dropped.
     * @param {string} part @param {string} type @param {any} detail @param {string} [view]
     */
    viewEvent(part, type, detail, view) {
      if (!userParts.includes(part)) return [no("N013", `a view's ${type} is of part ${JSON.stringify(part)}, which the workbench lacks`)];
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
      if (!userParts.includes(part)) return [no("N013", `a view's ${type} is of part ${JSON.stringify(part)}, which the workbench lacks`)];
      return type === "wb-grip" ? [] : elements.judge(type, detail, part, view);
    },
    /**
     * A stack of the layout, planned for the records in force (kit/workbench's stackPlan): its box and each view's
     * placement in it, or the message of a plan that failed.
     * @param {any} node  a `stack` node of `layout`
     */
    stack: (node) => stackPlan(page.run.composed ?? composed, node, (name) => (userParts.includes(name) ? framesNow(name) : null)),
    /** A part's text view (its Dialect's `text(state)`), which a view that failed falls back to; the throw's message when it throws. @param {string} part */
    partText(part) {
      const state = page.run.state(part);
      try { return state === null || state === undefined ? "" : String(dialectOf(part)?.text(state) ?? ""); } catch (e) { return `the text view threw: ${e instanceof Error ? e.message : e}`; }
    },
    /** Each part's Program text at the run's T, as the page reads it. */
    texts,
    start() { if (stopped) throw new Error("this session is stopped, and a stopped session is final: create a new one"); page.start(); },
    /** Stops the frames and aborts every running sweep, so nothing of this session reaches the panels afterward. Final: a later sweep runs nothing, and start throws. */
    stop() { stopped = true; page.stop(); for (const s of sweeps.values()) s.abort.abort(); },
    pause() { page.driver.pause(); notify(); },
    resume() { page.driver.resume(); notify(); },
    /** Runs `fn`, whose sends are the kit's own and discard no later history (kit/page's `keepingLater`). @template R @param {() => R} fn @returns {R} */
    keepingLater: (fn) => page.keepingLater(fn),
    /** One instant forward (paused or not). */
    step() { page.driver.step(); notify(); },
    /** Runs to `seconds` and stops there, paused: where Open puts a failed test, at the instant its expectation read (the scrubber's top is then that instant). @param {number} seconds */
    seek(seconds) {
      leaving();
      page.run.runUntil(seconds);
      dropDrags();
      notify();
    },
    /**
     * Moves to `seconds`, at most the scrubber's top: a rewind below where the run is, which keeps what was played after
     * it, and a run forward that plays it again, edits of the text included, so the text, the params and the state are
     * that moment's. Pauses. It discards nothing, and logs nothing but what takes out a preview no write has taken (a
     * drag in flight, a held preview, a release still being written), at the moment it leaves.
     * @param {number} seconds
     */
    scrub(seconds) {
      // a run with no clock has no timeline: nothing moves its time but an input, and undo is its history
      if (!page.run.timeline) return;
      const top = headNow();
      leaving();
      const head = headNow();
      // what is taken out on leaving is logged at the top when the run stands there, so the top asked for is the new one
      const t = seconds >= top ? head : Math.max(0, Math.min(seconds, head));
      if (t < page.run.seconds) page.run.rewind(t, { keepLater: true });
      // to the top itself, not the float it was shown as
      else page.run.runUntil(page.run.later && t >= head ? page.run.later : t);
      dropDrags();
      notify();
    },
    /** Whether every part's record in force was built from the text in force: false while a preview no release has written is. */
    textInForce: runText.inForce,
    /**
     * Puts the text in force again where a record is not its own (a preview a refused write left), logged at once.
     * @param {string} [part]  that part alone: another's preview may be a drag still under way
     */
    restore(part) {
      runText.restore(part === undefined ? undefined : [part]);
      notify();
    },
    /** The parts stopped because their init failed, each with its build's key and why. */
    unstarted: () => userParts.flatMap((/** @type {string} */ part) => {
      const by = page.run.stopped(part);
      if (!by || by.T !== null) return [];
      const said = page.run.diagnostics.findLast((d) => d.part === part && d.T === null && d.severity === "error");
      return [{ part, key: page.run.key(part), code: by.code, message: said?.message ?? "its init failed" }];
    }),
    /**
     * A param edit, as a logged input in force at once, running or paused: the diagnostics
     * the run refused it with (N008: a value that does not fit the param's declaration; N010: a build-time param and
     * no build; N017: a build-time param's value the part does not build with), empty when it was taken. One the run
     * logged and then did not apply (it could not judge it before logging it) is refused the same way, by the run's note.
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
     * with `to` its part, target and `disabled`). An unwired Control with an input has no form, nor has a record
     * Control: only a view sends it.
     */
    forms: () => page.controls().filter((c) => c.kind !== "record").map((c) => {
      const { each: _, ...decl } = c.decl ?? {};
      return {
        name: c.name, kind: c.kind, records: c.records, ...(decl.label ? { label: decl.label } : {}), ...decl, keyed: !!c.keyed,
        ...(c.local ? { local: true } : {}), ...(c.part ? { part: c.part } : {}), ...(c.sharedBy ? { sharedBy: c.sharedBy } : {}), ...(c.to ? { to: c.to, disabled: c.disabled } : {}), ...(c.instances ? { instances: c.instances } : {}),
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
      const r = await sweepRuns({ composed: runText.text.composed, runtimes: loaded.runtimes, packages: loaded.packages.map((p) => p.loaded), part, spec, compiled: ui, ...(runText.text.rebuild ? { build: runText.text.rebuild } : {}), signal: abort.signal, onProgress: (f) => { state.progress = f; notify(); } });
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
    key: (event) => {
      const taken = page.key(event);
      if (taken) sends++;
      return taken;
    },
    /** The window lost focus: every held Control is let go. Counted as sent, so a paused run says the release waits. */
    blur: () => { page.blur(); sends++; notify(); },
    why: whyCache({ builds: page.run.builds, why: (part, since) => page.why(part, since) }),

    /**
     * A new text of the Program put in force (session-text.js's `install`): each part's rebuild logged, all or none.
     * @param {import("../../core/load.js").Loaded} next @param {() => void} [committed]
     * @returns {import("../../core/types.js").Installed}
     */
    install: (next, committed) => runText.install(next, () => { told = next; committed?.(); }),
  };
}
