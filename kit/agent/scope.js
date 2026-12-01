// `wb`, what eval code has in scope: reads of the Core's workbench, kit/wb's show, check and headless play of its text,
// and the two writes. One `createScope` serves one request, so it knows what the request wrote and can undo it; each
// eval call gets its own `wb`, which stops writing when the call is over.

import { listedDiagnostic } from "../core/diagnostics.js";
import { reloadText } from "../core/load.js";
import { isPagePart } from "../workbench/index.js";
import { show, formatShow, check, formatCheck, play, format, BadRequest } from "../wb/index.js";

/** @import { createCore } from "../core/core.js" */
/** @import { LoadEnv, Loaded } from "../core/load.js" */
/** @import { ListedDiagnostic } from "../core/types.js" */

/** @typedef {ReturnType<typeof createCore<any>>} Core */
/** @typedef {{ ok: boolean, diagnostics: ListedDiagnostic[] }} Written  `diagnostics`: when ok, all that is then listed; else why the text did not build */
/**
 * One eval call, as its `wb` knows it. `over`: why it may no longer write, or null. `deadline`: when a play or a check
 * is cut. `pending`: its writes. `applied`: the texts it has put in force. `placed`: keeps where in the code a call that
 * threw was made.
 * @typedef {{ over: () => string | null, deadline: number, pending: Promise<unknown>[], applied: number, placed: (error: unknown, stack: string) => void }} Call
 */

const RUN_OPTIONS = ["seconds", "state", "taps", "at", "text"];
/** kit/wb's refusals name its command's flags: here they are `run`'s options. @type {ReadonlyArray<[RegExp, string]>} */
const FLAGS = [[/--for <seconds>/g, "seconds"], [/--for\b/g, "seconds"], [/--at\b/g, "at"], [/--tap\b/g, "taps"], [/--state\b/g, "state"]];
/** @param {string} text */
const asOptions = (text) => FLAGS.reduce((out, [flag, name]) => out.replace(flag, name), text);

/** @param {unknown} v @returns {any} */
const plain = (v) => JSON.parse(JSON.stringify(v));

/** The Core's loaded workbench file, or a throw: the one thing this scope writes. @param {Core} core @returns {Loaded} */
function workbenchFile(core) {
  const loaded = core.loaded;
  if (loaded?.program?.kind !== "file" || core.text === null) throw new Error("there is no workbench file open to read or change");
  return loaded;
}

/** @param {unknown} options */
function runOptions(options) {
  const given = /** @type {Record<string, any>} */ (options ?? {});
  /** @param {string} message @returns {never} */
  const bad = (message) => { throw new Error(`wb.run ${message}`); };
  if (typeof given !== "object" || Array.isArray(given)) bad(`takes { ${RUN_OPTIONS.join(", ")} }`);
  const unknown = Object.keys(given).find((k) => !RUN_OPTIONS.includes(k));
  if (unknown !== undefined) bad(`takes { ${RUN_OPTIONS.join(", ")} }, not "${unknown}"`);
  const { seconds, state, taps, at, text } = given;
  if (seconds !== undefined && !(typeof seconds === "number" && seconds > 0 && Number.isFinite(seconds))) bad("takes seconds as a number above 0");
  if (state !== undefined && typeof state !== "boolean" && typeof state !== "string") bad("takes state as true or one part's name");
  if (taps !== undefined && !(Array.isArray(taps) && taps.every((t) => typeof t === "string"))) bad('takes taps as a list of "<part>.out.<output>"');
  if (at !== undefined && typeof at !== "number" && typeof at !== "string") bad('takes at as seconds or "<n>/<d>"');
  if (at !== undefined && !state && !taps?.length) bad("reads nothing with at alone: add state or taps");
  if (text !== undefined && typeof text !== "string") bad("takes text as a whole workbench file");
  return { seconds, state, taps, at, text };
}

/** @param {Written} written */
function writtenRows(written) {
  const rows = written.diagnostics.map((d) => d.text);
  rows.push(written.ok ? `the text is in force${rows.length ? ", and the above is listed" : ", and nothing is listed"}` : "the text did not build: nothing changed");
  return rows.map((row) => `${row}\n`).join("");
}

/** @param {{ core: Core, env: LoadEnv }} given */
export function createScope({ core, env }) {
  workbenchFile(core);
  const opened = core.opened;
  /** The writes in turn, so none is made from a text another is replacing. @type {Promise<unknown>} */
  let queue = Promise.resolve();
  /** What the request has put in force: how many undo steps, the text it left, and whether another's came between them. */
  const wrote = { steps: 0, left: /** @type {string | null} */ (null), mixed: false };
  /** The rows of each result `wb` gave out. @type {WeakMap<object, () => string>} */
  const rows = new WeakMap();

  /** @template {object} T @param {T} result @param {() => string} format @returns {T} */
  const keptRows = (result, format) => { rows.set(result, format); return result; };
  /** @param {boolean} ok @param {readonly ListedDiagnostic[]} diagnostics @returns {Written} */
  function written(ok, diagnostics) {
    const result = { ok, diagnostics: /** @type {ListedDiagnostic[]} */ (plain(diagnostics)) };
    return keptRows(result, () => writtenRows(result));
  }

  /** @param {Call} call */
  function mayWrite(call) {
    const why = core.opened !== opened ? "another workbench was opened since the request began" : call.over();
    if (why) throw new Error(`${why}, so nothing was changed`);
    workbenchFile(core);
  }

  /**
   * Builds a text as the Core would and, only when it builds, applies it: a refused try is the agent's to read, and is
   * not added to what the person's page lists.
   * @param {Call} call @param {(text: string) => string} draftOf  from the text in force
   */
  async function put(call, draftOf) {
    mayWrite(call);
    const base = /** @type {string} */ (core.text);
    const draft = draftOf(base);
    const next = await reloadText(/** @type {Loaded} */ (core.loaded), draft, env);
    mayWrite(call);
    const moved = "the text changed while this one was building, so nothing was changed: read wb.source() again";
    if (core.text !== base) throw new Error(moved);
    if (!next.composed) return written(false, next.diagnostics);
    // refused in its turn if the person's own write was waiting before it
    const done = await core.apply(draft, base);
    if (!done.ok) {
      if (done.stale) throw new Error(moved);
      return written(false, done.diagnostics.map((d) => listedDiagnostic("editor", d)));
    }
    if (done.changed) {
      if (wrote.steps && base !== wrote.left) wrote.mixed = true;
      wrote.steps += 1;
      wrote.left = core.text;
      call.applied += 1;
    }
    return written(true, core.diagnostics());
  }

  /** @param {Call} call @param {(text: string) => string} draftOf @returns {Promise<Written>} */
  function write(call, draftOf) {
    const done = queue.then(() => put(call, draftOf));
    queue = done.catch(() => {});
    call.pending.push(queue);
    return done;
  }

  /** The live run, as plain data, or null when nothing runs. */
  function live() {
    const run = core.run;
    if (!run) return null;
    const status = run.page.status();
    const parts = /** @type {any[]} */ (core.loaded?.composed?.parts ?? []).filter((p) => !isPagePart(p));
    return {
      seconds: status.seconds, paused: status.paused, halted: status.halted?.code ?? null,
      parts: parts.map((p) => {
        const stop = run.page.run.stopped(p.name);
        return stop ? { name: p.name, state: "stopped", at: stop.T, code: stop.code } : { name: p.name, state: "running" };
      }),
    };
  }

  /** What kit/wb is asked about: the workbench file, as `text` or as it is in force. */
  function asked() {
    const loaded = workbenchFile(core);
    return { glue: { path: loaded.sourceName, text: /** @type {string} */ (core.text) }, packages: loaded.given };
  }

  /** @param {Call} call */
  const expired = (call) => () => call.over() !== null || Date.now() >= call.deadline;

  /** @param {Call} call */
  function wbFor(call) {
    const api = {
      source: () => /** @type {string} */ (core.text),
      report() {
        const result = plain({ file: workbenchFile(core).sourceName, status: core.status, diagnostics: core.diagnostics(), run: live() });
        return keptRows(result, () => [
          ...result.diagnostics.map((/** @type {ListedDiagnostic} */ d) => d.text),
          ...(result.run?.parts ?? []).map((/** @type {any} */ p) => (p.state === "stopped" ? `stopped   ${p.name}  ${p.code}` : `running   ${p.name}`)),
          `${result.status}: ${result.diagnostics.length} listed`,
        ].map((row) => `${row}\n`).join(""));
      },
      async show() {
        const result = await show(asked(), env);
        return keptRows(result, () => formatShow(result));
      },
      async check() {
        const result = await check(asked(), { expired: expired(call) }, env);
        return keptRows(result, () => formatCheck(result));
      },
      /** @param {unknown} [options] */
      async run(options) {
        const { seconds, state, taps, at, text } = runOptions(options);
        const loaded = workbenchFile(core);
        // built as an Apply builds it, on the packages already loaded: what plays is what apply would put in force
        const next = await reloadText(loaded, text ?? /** @type {string} */ (core.text), env);
        const target = { target: next.sourceName, roots: {}, loaded: { ...next, diagnostics: [...next.packageDiagnostics, ...next.diagnostics] } };
        try {
          const result = await play(target, { seconds, state, taps, at, expired: expired(call) }, env);
          return keptRows(result, () => format(result));
        } catch (e) {
          if (!(e instanceof BadRequest)) throw e;
          throw new Error(`wb.run: ${asOptions(e.message)}\n  fix: ${asOptions(e.remedy)}`);
        }
      },
      /** @param {unknown} result */
      text(result) {
        const format = result !== null && typeof result === "object" ? rows.get(result) : undefined;
        if (!format) throw new Error("wb.text takes a result of wb.report, wb.show, wb.check, wb.run, wb.apply or wb.edit, as it was returned (await it)");
        return format();
      },
      /** @param {unknown} text */
      apply(text) {
        if (typeof text !== "string") throw new Error("wb.apply takes the whole new text of the file, as a string");
        return write(call, () => text);
      },
      /** @param {unknown} find @param {unknown} replacement */
      edit(find, replacement) {
        if (typeof find !== "string" || !find || typeof replacement !== "string") throw new Error("wb.edit takes (find, replace): the exact text now in the file, not empty, and what takes its place");
        return write(call, (text) => {
          let count = 0;
          for (let i = text.indexOf(find); i >= 0; i = text.indexOf(find, i + 1)) count += 1;
          if (count !== 1) throw new Error(`wb.edit: ${JSON.stringify(find.length > 80 ? `${find.slice(0, 80)}...` : find)} occurs ${count} times in the file, and it must occur exactly once: read wb.source() and take ${count ? "more of the text around it" : "the text as it is there"}`);
          const at = text.indexOf(find);
          return text.slice(0, at) + replacement + text.slice(at + find.length);
        });
      },
    };
    // where in the code a call was made, for an error thrown after an await has lost it
    return Object.freeze(Object.fromEntries(Object.entries(api).map(([name, fn]) => [name, (/** @type {any[]} */ ...args) => {
      const stack = new Error().stack ?? "";
      /** @param {unknown} e @returns {never} */
      const placed = (e) => { call.placed(e, stack); throw e; };
      try {
        const out = /** @type {any} */ (fn)(...args);
        if (!(out instanceof Promise)) return out;
        const kept = out.catch(placed);
        // a rejection of a call nobody awaited is not left unhandled
        kept.catch(() => {});
        return kept;
      } catch (e) { return placed(e); }
    }])));
  }

  /**
   * Undoes every text the request put in force, newest first, when those are still the last steps of the history.
   * @returns {Promise<{ ok: true } | { ok: false, why: string }>}
   */
  function undoRequest() {
    /** @returns {Promise<{ ok: true } | { ok: false, why: string }>} */
    const job = async () => {
      if (!wrote.steps) return { ok: true };
      if (core.opened !== opened) return { ok: false, why: "another workbench was opened since the request" };
      if (wrote.mixed || core.text !== wrote.left) return { ok: false, why: "the text was changed since, or between, the request's steps: undo them one at a time" };
      while (wrote.steps) {
        const done = await core.undo();
        if (!done.ok) return { ok: false, why: done.diagnostics.map((d) => `${d.code} ${d.message}`).join("; ") };
        wrote.steps -= 1;
        wrote.left = core.text;
      }
      return { ok: true };
    };
    const done = queue.then(job);
    queue = done.catch(() => {});
    return done;
  }

  return { wbFor, undoRequest };
}
