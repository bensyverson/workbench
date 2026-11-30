// The generated fuzzer (project/2026-11-29-view-contract-draft.md, "The next iteration"; leaf X7ckxu). From a loaded
// workbench's declarations alone (each Control's kind and range, each param's range, each Grip) it makes a seeded
// sequence of the interactions a view can send, valid ones and a share of invalid ones, and sends them through the
// session a view's events go through (`session.viewEvent`), a few display frames apart. After each it asserts:
//
//   - nothing threw, and the page did not halt;
//   - the run reported no error (a step that threw, N004; a trap, N015; a state that does not fit the Dialect's, N002
//     and N003: the state checks);
//   - a valid interaction was not refused, and an invalid one was refused, not thrown and not taken;
//   - every render view passes the render check (kit/view) on the snapshot it would now be handed;
//
// and at the end that a replay of the log reaches the same state at every instant (N005). A failure carries the seed
// and the shortest prefix of the sequence that reproduces it, which `runInteractions` runs again. No DOM, no clock,
// no Node: frames are ticked by hand, and a Control's input is stamped from the tick's own time.

import { createSession } from "./session.js";
import { renderViews, headless, checkView } from "./view-check.js";
import { recordSends } from "./view-fuzz-drag.js";
import { replay } from "../../run/index.js";
import { reachOf } from "../../workbench/index.js";
import { seedRng, next } from "../../run/rng.js";

/**
 * @typedef {{ part: string, type: "wb-control" | "wb-param" | "wb-grip", detail: Record<string, any>, valid: boolean, expect: "taken" | "refused" | "any", what: string, frames: number }} Interaction
 *   `expect`: a valid interaction is taken; an invalid one is refused; "any" is one whose refusal the host may or may
 *   not make (an event of a drag whose Grip a rebuild disabled meanwhile, a cancel), which must only not throw
 * @typedef {{ code: string, message: string, at: number, prefix: Interaction[] }} FuzzFailure  `at`: the index of the interaction it failed after
 * @typedef {{ seed: number | null, interactions: Interaction[], failure: FuzzFailure | null, checked: { renders: number, replays: number }, skipped: string[] }} FuzzResult
 * @typedef {{ renders?: Record<string, (snapshot: any) => unknown> }} RunOptions
 *   `renders`: each render view's function, by `<part>.view.<view>` (view-check.js's loadRenders)
 */

/** The Control kinds a record is generated for. A pick needs its data file's rows and a point list its columns: not generated yet. */
const CONTROL_KINDS = ["number", "toggle", "choice", "text", "vector", "color", "buttons", "triggers", "record"];
/** Text that markup must escape, and text outside ASCII. */
const GLYPHS = ["a", "b", "Z", " ", "<", ">", "&", '"', "'", "é", "日", "😀", "</p>", "&amp;"];

/** @param {any} loaded @returns {Array<{ part: any, pkg: any, ui: any }>} */
const userParts = (loaded) => /** @type {any[]} */ (loaded.composed?.parts ?? []).flatMap((part) => {
  const pkg = loaded.packages.find((/** @type {any} */ p) => p.name === part.dialect);
  return pkg?.loaded?.ui ? [{ part, pkg, ui: pkg.loaded.ui }] : [];
});

/**
 * What the fuzzer will send for a workbench, and what it leaves out, each with why.
 * @param {any} loaded @returns {{ fuzzed: string[], skipped: string[], sources: Array<{ part: string, type: Interaction["type"], name: string, kind?: string, decl?: any }> }}
 */
export function interactionKinds(loaded) {
  /** @type {string[]} */
  const fuzzed = [], skipped = [];
  /** @type {Array<{ part: string, type: Interaction["type"], name: string, kind?: string, decl?: any }>} */
  const sources = [];
  for (const { part, ui } of userParts(loaded)) {
    for (const [name, c] of Object.entries(/** @type {Record<string, any>} */ (ui.controls ?? {}))) {
      const what = `${part.name} wb-control ${name} (${c.kind})`;
      // whether a view of the part may play it is the composed record's to say (kit/workbench's viewControls)
      const reach = reachOf(loaded.composed?.viewControls, part.name);
      const played = typeof reach?.[name] === "string";
      const rendered = Object.values(/** @type {Record<string, any>} */ (ui.views ?? {})).some((v) => typeof v.render === "string");
      if (!CONTROL_KINDS.includes(c.kind)) skipped.push(`${what}: no record is generated for a ${c.kind} yet`);
      else if (c.kind === "record" && !rendered) skipped.push(`${what}: its records come from a render view's markup, and the part declares none`);
      else if (c.keyed) skipped.push(`${what}: a keyed Control's instances are not generated yet`);
      else if (reach === null) skipped.push(`${what}: its part declares no view to send it`);
      else if (!played) skipped.push(`${what}: no wire takes it from the page`);
      else { fuzzed.push(what); sources.push({ part: part.name, type: "wb-control", name, kind: c.kind, decl: c.decl ?? c }); }
    }
    for (const [name, decl] of Object.entries(/** @type {Record<string, any>} */ (part.record?.params ?? {}))) {
      const what = `${part.name} wb-param ${name}`;
      if (typeof decl?.value !== "number") { skipped.push(`${what}: its value is not a number`); continue; }
      fuzzed.push(what);
      sources.push({ part: part.name, type: "wb-param", name, decl });
    }
    const framed = Object.values(/** @type {Record<string, any>} */ (ui.views ?? {})).some((v) => typeof v.frame === "string");
    for (const name of Object.keys(ui.grips ?? {})) {
      const what = `${part.name} wb-grip ${name}`;
      if (!framed) { skipped.push(`${what}: no view of the part has a frame, so no view draws its handle`); continue; }
      fuzzed.push(what);
      sources.push({ part: part.name, type: "wb-grip", name });
    }
  }
  return { fuzzed, skipped, sources };
}

/** A seeded stream with the draws the generator needs. @param {number} seed */
function stream(seed) {
  const st = seedRng(seed, "view-fuzz");
  const u = () => next(st);
  return {
    u,
    /** @param {number} n */
    int: (n) => Math.min(n - 1, Math.floor(u() * n)),
    /** @template T @param {readonly T[]} xs @returns {T} */
    pick: (xs) => xs[Math.min(xs.length - 1, Math.floor(u() * xs.length))],
    /** A number in a range, at its edges one time in three. @param {number} min @param {number} max @param {number} [step] */
    within(min, max, step) {
      const r = u();
      if (r < 1 / 6) return min;
      if (r < 1 / 3) return max;
      const x = min + u() * (max - min);
      return step && step > 0 ? Math.min(max, min + Math.round((x - min) / step) * step) : x;
    },
  };
}

/** A valid record for a Control, by its kind and keys. @param {string} kind @param {any} c @param {ReturnType<typeof stream>} r @returns {Record<string, unknown>} */
function recordFor(kind, c, r) {
  const span = (/** @type {any} */ v, /** @type {number} */ i, /** @type {number} */ d) => (Array.isArray(v) ? Number(v[i] ?? d) : typeof v === "number" ? v : d);
  switch (kind) {
    case "number": return { value: r.within(Number(c.min), Number(c.max), c.step) };
    case "toggle": return { value: r.u() < 0.5 };
    case "choice": return { value: r.pick(c.options) };
    case "text": return { value: Array.from({ length: r.int(Math.min(typeof c.max === "number" ? c.max : 12, 12) + 1) }, () => r.pick(GLYPHS)).join("").slice(0, typeof c.max === "number" ? c.max : undefined) };
    case "vector": return { value: Array.from({ length: c.dims === 3 ? 3 : 2 }, (_, i) => r.within(span(c.min, i, 0), span(c.max, i, 1))) };
    case "color": return { value: [r.within(0, 1), r.within(0, 1), r.within(0, 1)] };
    case "buttons": return Object.fromEntries(/** @type {string[]} */ (c.buttons ?? []).map((b) => [b, r.u() < 0.5]));
    default: return { index: (c.first ?? 0) + r.int(Math.max(1, c.count ?? 1)), on: r.u() < 0.5, velocity: r.within(0, 1) };
  }
}

/**
 * The next interactions from one source: one event, or a drag's events in order. `session` is read for what only a
 * run knows (which Grips are enabled, where the view's frame is, and what a view's markup declares now).
 * @param {ReturnType<typeof interactionKinds>["sources"][number]} s @param {ReturnType<typeof stream>} r @param {boolean} invalid @param {any} session @param {any} loaded
 * @param {RunOptions["renders"]} renders
 * @returns {Interaction[]}
 */
function generate(s, r, invalid, session, loaded, renders) {
  const frames = 1 + r.int(3);
  /** @param {Record<string, any>} detail @param {string} what @param {Interaction["expect"]} [expect] @returns {Interaction} */
  const one = (detail, what, expect) => ({ part: s.part, type: s.type, detail, valid: !invalid, expect: expect ?? (invalid ? "refused" : "taken"), what, frames });
  if (s.type === "wb-control" && s.kind === "record") {
    const sends = recordSends(loaded, session, renders ?? {}, s.part, s.name, r);
    if (!sends.length) return [];
    if (!invalid) return sends.map((x) => one({ control: s.name, value: x.record, phase: x.phase }, x.what));
    const kind = r.pick(["unknown-control", "unknown-field", "wrong-type", "not-a-record", "control-phase"]);
    const [{ record }] = sends;
    // every field given a value no type takes, since which fields the record has is the input's own to say
    const wrong = Object.fromEntries(Object.keys(record).map((k) => [k, { nope: true }]));
    return [one(kind === "unknown-control" ? { control: `${s.name}_`, value: record }
      : kind === "unknown-field" ? { control: s.name, value: { ...record, zz_: 1 } }
        : kind === "wrong-type" ? { control: s.name, value: Object.keys(record).length ? wrong : { zz_: 1 } }
          : kind === "not-a-record" ? { control: s.name, value: 7 }
            : { control: s.name, value: record, phase: "later" }, kind)];
  }
  if (s.type === "wb-control") {
    const record = recordFor(String(s.kind), s.decl, r);
    if (!invalid) return [one({ control: s.name, value: record, phase: r.u() < 0.3 ? "preview" : "commit" }, `${s.kind} ${s.name}`)];
    const kinds = ["unknown-control", "wrong-type", "unknown-field", "not-a-record", "control-phase", ...(s.kind === "number" ? ["control-range"] : [])];
    const kind = r.pick(kinds);
    const field = Object.keys(record)[0];
    const detail = kind === "unknown-control" ? { control: `${s.name}_`, value: record }
      : kind === "wrong-type" ? { control: s.name, value: { ...record, [field]: { nope: true } } }
        : kind === "unknown-field" ? { control: s.name, value: { ...record, zz: 1 } }
          : kind === "not-a-record" ? { control: s.name, value: 7 }
            : kind === "control-phase" ? { control: s.name, value: record, phase: "later" }
              : { control: s.name, value: { value: Number(s.decl.max) + 1 + r.int(5) } };
    return [one(detail, kind)];
  }
  if (s.type === "wb-param") {
    const { min, max, value } = s.decl;
    const lo = typeof min === "number" ? min : value - 1, hi = typeof max === "number" ? max : value + 1;
    if (!invalid) return [one({ param: s.name, value: r.within(lo, hi), phase: r.u() < 0.3 ? "preview" : "commit" }, `param ${s.name}`)];
    const kinds = ["unknown-param", "wrong-type", ...(typeof max === "number" ? ["param-range"] : [])];
    const kind = r.pick(kinds);
    return [one(kind === "unknown-param" ? { param: `${s.name}_`, value } : kind === "wrong-type" ? { param: s.name, value: "x" } : { param: s.name, value: hi + 1 + r.int(5) }, kind)];
  }
  // a Grip: where its handles are is the run's (the snapshot a framed view of the part is handed)
  const ui = loaded.packages.find((/** @type {any} */ p) => p.name === loaded.composed.parts.find((/** @type {any} */ q) => q.name === s.part)?.dialect)?.loaded?.ui;
  /** @type {Array<{ index: number, extent: any }>} */
  const handles = [];
  for (const [view, v] of Object.entries(/** @type {Record<string, any>} */ (ui?.views ?? {}))) {
    if (typeof v.frame !== "string") continue;
    const snap = session.viewSnapshot(s.part, view);
    for (const g of snap?.grips ?? []) if (g.id === s.name && !g.disabled && snap.frame?.extent) handles.push({ index: g.index, extent: snap.frame.extent });
  }
  const h = handles.length ? r.pick(handles) : null;
  const extent = h?.extent ?? { min: [0, 0], max: [1, 1] };
  // a point in the view's frame, or a little outside it: the host clamps the value to the target's range
  const point = () => [0, 1].map((i) => extent.min[i] + (r.u() * 1.2 - 0.1) * (extent.max[i] - extent.min[i]));
  if (invalid) {
    const kind = r.pick(["unknown-grip", "bad-index", "bad-at", "bad-phase"]);
    const base = { grip: s.name, index: h?.index ?? 0, at: point(), phase: "commit" };
    return [one(kind === "unknown-grip" ? { ...base, grip: `${s.name}_` } : kind === "bad-index" ? { ...base, index: 9999 } : kind === "bad-at" ? { ...base, at: r.u() < 0.5 ? [Number.NaN, 0] : [1] } : { ...base, phase: "later" }, kind)];
  }
  if (!h) return [];
  // a drag: previews, then its commit. After its first event a rebuild may disable the Grip, so the rest may be refused.
  const previews = r.int(4);
  const events = Array.from({ length: previews }, () => one({ grip: s.name, index: h.index, at: point(), phase: "preview", ...(r.u() < 0.2 ? { alt: true } : {}) }, `drag ${s.name}`, "any"));
  if (events.length) events[0].expect = "taken";
  const cancel = previews > 0 && r.u() < 0.15;
  return [...events, one({ grip: s.name, index: h.index, at: point(), phase: cancel ? "cancel" : "commit" }, cancel ? "grip-cancel" : `release ${s.name}`, cancel || previews > 0 ? "any" : "taken")];
}

/**
 * Runs interactions through a new session of the workbench and checks after each. With `more`, it goes on past the
 * given ones, asking `more()` for the next until it gives none.
 * @param {any} loaded @param {Interaction[]} given @param {RunOptions} [o] @param {(session: any) => Interaction[]} [more]
 * @returns {{ interactions: Interaction[], failure: FuzzFailure | null, checked: { renders: number, replays: number } }}
 */
export function runInteractions(loaded, given, o = {}, more) {
  const h = headless();
  /** @type {Array<{ code: string, severity: string, message: string }>} */
  const staged = [];
  /** @type {string[]} */
  const problems = [];
  const session = createSession(loaded, { requestFrame: h.requestFrame, onStage: (/** @type {any[]} */ ds) => staged.push(...ds), onProblem: (/** @type {string} */ m) => problems.push(m), onCommit: () => {} });
  const views = renderViews(loaded).filter((v) => Object.hasOwn(o.renders ?? {}, v.key));
  const checked = { renders: 0, replays: 0 };
  /** @type {Interaction[]} */
  const done = [];
  const seen = new Set();
  /** @type {{ code: string, message: string } | null} */
  let failed = null;
  const fail = (/** @type {string} */ code, /** @type {string} */ message) => { failed ??= { code, message }; };

  /** The checks that hold after every interaction, and before the first. */
  const check = () => {
    for (const d of session.page.run.diagnostics) {
      if (d.severity !== "error" || seen.has(d)) continue;
      seen.add(d);
      fail(d.code, `the run reported ${d.code}${d.part ? ` (${d.part})` : ""} at T = ${d.T}: ${d.message}`);
    }
    const status = session.page.status();
    if (status.halted) fail("H004", `the page halted: ${typeof status.halted === "string" ? status.halted : JSON.stringify(status.halted)}`);
    if (problems.length) fail("LOAD", `the session reported a problem: ${problems[0]}`);
    for (const v of views) {
      /** @type {any} */
      let snapshot;
      try { snapshot = session.viewSnapshot(v.part, v.view); } catch (e) { fail("H015", `${v.key}'s snapshot could not be built: ${e instanceof Error ? e.message : e}`); continue; }
      if (!snapshot) continue;
      checked.renders++;
      // a warning (a sampled check, W013) is no failure
      const [found] = checkView(session, v, /** @type {any} */ (o.renders)[v.key], snapshot).filter((d) => d.severity === "error");
      if (found) fail(found.code, `${found.message} (${found.fix})`);
    }
  };

  // a page whose Controls take keys starts locked until a person's first gesture
  try { session.page.unlock?.(); session.start(); h.frames(2); } catch (e) { fail("LOAD", `the session did not start: ${e instanceof Error ? e.message : e}`); }
  check();
  const queue = [...given];
  while (!failed) {
    if (!queue.length && more) queue.push(...more(session));
    const it = queue.shift();
    if (!it) break;
    done.push(it);
    staged.length = 0;
    /** @type {any[]} */
    let refusals = [];
    // a Control's input is stamped from the event's time: the tick's own, so a seed gives one log
    const detail = it.type === "wb-control" ? { ...it.detail, time: h.ms } : it.detail;
    try { refusals = session.viewEvent(it.part, it.type, detail) ?? []; } catch (e) { fail("THROW", `${it.type} ${JSON.stringify(it.detail)} of part ${it.part} threw instead of being ${it.valid ? "taken" : "refused"}: ${e instanceof Error ? e.message : e}`); }
    try { h.frames(it.frames); } catch (e) { fail("THROW", `a frame after ${it.type} ${JSON.stringify(it.detail)} threw: ${e instanceof Error ? e.message : e}`); }
    const said = [...refusals, ...staged];
    const expect = it.expect;
    const errors = said.filter((d) => d.severity === "error");
    if (expect === "taken" && errors.length) fail(errors[0].code, `a valid ${it.type} (${it.what}) of part ${it.part} was refused: ${JSON.stringify(it.detail)}: ${errors[0].code} ${errors[0].message}`);
    if (expect === "refused" && !said.length) fail("TAKEN", `an invalid ${it.type} (${it.what}) of part ${it.part} was not refused: ${JSON.stringify(it.detail)}`);
    check();
  }
  if (!failed) {
    checked.replays++;
    try {
      const run = session.page.run;
      // from the record the run began with: its rebuilds are in the log
      const again = replay(loaded.composed, { runtimes: loaded.runtimes, packages: loaded.packages.map((/** @type {any} */ p) => p.loaded), ...(loaded.rebuild ? { build: loaded.rebuild } : {}) }, run.record());
      for (const d of again.diagnostics) fail(d.code, `the replay of the log diverged: ${d.message}`);
    } catch (e) { fail("N005", `the replay of the log threw: ${e instanceof Error ? e.message : e}`); }
  }
  try { session.stop(); } catch { /* a session that never started */ }
  const f = /** @type {{ code: string, message: string } | null} */ (failed);
  return { interactions: done, checked, failure: f ? { ...f, at: done.length - 1, prefix: done } : null };
}

/**
 * Fuzzes a loaded workbench: `steps` seeded interactions, about one in five invalid. On a failure, `failure.prefix`
 * is the shortest prefix of the sequence that reproduces it.
 * @param {any} loaded @param {RunOptions & { seed: number, steps?: number, invalid?: number }} o  `invalid`: the share of invalid interactions, 0 to 1
 * @returns {FuzzResult}
 */
export function fuzzWorkbench(loaded, o) {
  const { sources, skipped } = interactionKinds(loaded);
  const r = stream(o.seed);
  const steps = o.steps ?? 100, share = o.invalid ?? 0.2;
  let made = 0;
  const run = runInteractions(loaded, [], o, (session) => {
    if (made >= steps || !sources.length) return [];
    // a source that has nothing to send now (a Grip with no enabled handle) passes its turn to the next draw
    for (let tries = 0; tries < 8; tries++) {
      const next = generate(r.pick(sources), r, r.u() < share, session, loaded, o.renders).slice(0, steps - made);
      if (next.length) { made += next.length; return next; }
    }
    return [];
  });
  let failure = run.failure;
  // a check after an interaction fails at the shortest prefix already; the replay runs once at the end, so its
  // shortest prefix is searched for, from the short end
  if (failure && failure.code === "N005") {
    for (let n = 1; n < run.interactions.length; n++) {
      const shorter = runInteractions(loaded, run.interactions.slice(0, n), o).failure;
      if (shorter) { failure = shorter; break; }
    }
  }
  // whether a record Control sends anything is its markup's to say, as the run found it: one that sent nothing was not tried
  const unsent = sources.filter((s) => s.kind === "record" && !run.interactions.some((i) => i.part === s.part && i.type === "wb-control" && i.detail.control === s.name))
    .map((s) => `${s.part} wb-control ${s.name} (record): nothing was sent, since its records come from what a render view's markup declares, and this run found no click or drag there that could send one`);
  return { seed: o.seed, interactions: run.interactions, failure, checked: run.checked, skipped: [...skipped, ...unsent] };
}

/**
 * A failure as text: what failed, the seed, and the shortest prefix that reproduces it, one interaction a line.
 * @param {FuzzResult} result @returns {string}
 */
export function formatFailure(result) {
  const f = result.failure;
  if (!f) return `fuzz passed${result.seed === null ? "" : ` (seed ${result.seed})`}: ${result.interactions.length} interactions, ${result.checked.renders} renders checked`;
  const n = f.prefix.length;
  return [
    `fuzz failed${result.seed === null ? "" : ` (seed ${result.seed})`} after interaction ${f.at + 1}: ${f.code} ${f.message}`,
    `shortest prefix that reproduces it (${n} interaction${n === 1 ? "" : "s"}):`,
    ...f.prefix.map((it, i) => `  ${i + 1}. ${it.part} ${it.type} ${JSON.stringify(it.detail)} (${it.valid ? "valid" : `invalid: ${it.what}`}), then ${it.frames} frame${it.frames === 1 ? "" : "s"}`),
  ].join("\n");
}
