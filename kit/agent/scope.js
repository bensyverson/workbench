// `wb`, what eval code has in scope: reads of the Core's workbench, kit/wb's show, check and headless play of its text,
// and the two writes. One `createScope` serves one request, so it knows what the request wrote and can undo it; each
// eval call gets its own `wb`, which stops writing when the call is over.

import { listedDiagnostic } from "../core/diagnostics.js";
import { STALE_CAUSE, dropped } from "../core/editor.js";
import { reloadText } from "../core/load.js";
import { isPagePart } from "../workbench/index.js";
// by module, not through kit/wb's index: that would give the page the command line's preview and its painter, which
// nothing here runs and the published artifact's file limit counts (scripts/slice-artifact)
import { check } from "../wb/check.js";
import { formatCheck } from "../wb/check-rows.js";
import { format } from "../wb/format.js";
import { play } from "../wb/play.js";
import { BadRequest } from "../wb/read.js";
import { show, formatShow } from "../wb/show.js";
import { marked } from "./notice.js";

/** @import { createCore } from "../core/core.js" */
/** @import { LoadEnv, Loaded } from "../core/load.js" */
/** @import { ListedDiagnostic } from "../core/types.js" */

/** @typedef {ReturnType<typeof createCore<any>>} Core */
/** @import { Marked } from "./notice.js" */
/** @typedef {{ ok: boolean, diagnostics: Marked[] }} Written  `diagnostics`: when ok, all that is then listed; else why the text was not taken */
/**
 * One eval call, as its `wb` knows it. `over`: why it may no longer write, or null. `deadline`: when a play or a check
 * is cut. `ended`: resolves when the call has answered. `pending`: its writes. `applied`: the texts it has put in force.
 * `placed`: keeps where in the code a call that threw was made.
 * @typedef {{ over: () => string | null, deadline: number, ended: Promise<void>, pending: Promise<unknown>[], applied: number, placed: (error: unknown, stack: string) => void }} Call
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
function listedWhenIn(written) {
  const notices = written.diagnostics.filter((d) => d.notice).length;
  if (!written.diagnostics.length) return "nothing is listed";
  if (notices === written.diagnostics.length) return "nothing is listed as wrong (a notice is not a fault)";
  return notices ? "what is above and not a notice is listed as wrong" : "the above is listed";
}

/** @param {Written} written @param {string} refused  the last row of one not ok */
function writtenRows(written, refused) {
  const rows = written.diagnostics.map((d) => d.text);
  rows.push(written.ok ? `the text is in force, and ${listedWhenIn(written)}` : refused);
  return rows.map((row) => `${row}\n`).join("");
}

const UNBUILT = "the text did not build: nothing changed";
/** One that built, and that the Core would not put in force. */
const NOT_IN_FORCE = "the text was not put in force: nothing changed";

/** @param {string} s */
const quoted = (s) => JSON.stringify(s.length > 80 ? `${s.slice(0, 80)}...` : s);
/** @param {unknown} p @returns {p is [string, string]} */
const isPair = (p) => Array.isArray(p) && p.length === 2 && typeof p[0] === "string" && p[0] !== "" && typeof p[1] === "string";
const EDIT_TAKES = "wb.edit takes (find, replace), or one list of [find, replace] pairs: find is the exact text now in the file, not empty, and replace takes its place";

/**
 * The edits `wb.edit` was given, copied at the call. `where` names a pair in an error, and says nothing of the
 * two-argument form.
 * @param {unknown[]} args @returns {Array<{ find: string, replacement: string, where: string }>}
 */
function editsOf(args) {
  const [first, second] = args;
  if (!Array.isArray(first)) {
    if (!isPair([first, second])) throw new Error(EDIT_TAKES);
    return [{ find: /** @type {string} */ (first), replacement: /** @type {string} */ (second), where: "" }];
  }
  if (args.length !== 1 || !first.length) throw new Error(EDIT_TAKES);
  return first.map((pair, i) => {
    const where = `pair ${i + 1} of ${first.length}`;
    if (!isPair(pair)) throw new Error(`wb.edit: ${where} is not [find, replace], two strings with find not empty, so nothing was changed`);
    return { find: pair[0], replacement: pair[1], where };
  });
}

/** The text after each edit in turn, or a throw at the first whose text does not occur exactly once. @param {string} text @param {ReturnType<typeof editsOf>} edits */
function edited(text, edits) {
  return edits.reduce((now, { find, replacement, where }, i) => {
    let count = 0;
    for (let at = now.indexOf(find); at >= 0; at = now.indexOf(find, at + 1)) count += 1;
    if (count !== 1) {
      const turn = i ? " after the pairs before it" : "";
      const remedy = count ? "take more of the text around it" : i ? "take the text as it is at that turn" : "take the text as it is there";
      throw new Error(`wb.edit: ${where ? `${where}: ` : ""}${quoted(find)} occurs ${count} times in the file${turn}, and it must occur exactly once${where ? ", so nothing was changed" : ""}: read wb.source() and ${remedy}`);
    }
    const at = now.indexOf(find);
    return now.slice(0, at) + replacement + now.slice(at + find.length);
  }, text);
}

/** @param {{ core: Core, env: LoadEnv }} given */
export function createScope({ core, env }) {
  workbenchFile(core);
  const opened = core.opened;
  /** The writes in turn, so none is made from a text another is replacing. @type {Promise<unknown>} */
  let queue = Promise.resolve();
  /** The history steps the request has made and not undone, oldest first, each with the one it was made on. @type {Array<{ step: number, prior: number }>} */
  const wrote = [];
  /** The rows of each result `wb` gave out. @type {WeakMap<object, () => string>} */
  const rows = new WeakMap();

  /** @template {object} T @param {T} result @param {() => string} format @returns {T} */
  const keptRows = (result, format) => { rows.set(result, format); return result; };
  /** @param {boolean} ok @param {readonly ListedDiagnostic[]} diagnostics @returns {Written} */
  function written(ok, diagnostics, refused = UNBUILT) {
    const result = { ok, diagnostics: marked(/** @type {ListedDiagnostic[]} */ (plain(diagnostics))) };
    return keptRows(result, () => writtenRows(result, refused));
  }

  /** Why the request's workbench may be changed no more, or null. While another loads, a change would go into the one it replaces. */
  function away() {
    if (core.opened !== opened) return "another workbench was opened since the request began";
    return core.status === "loading" ? "another workbench is being opened" : null;
  }

  /** Why the call may write no more, or null. @param {Call} call */
  const refusal = (call) => away() ?? call.over();

  /** @param {Call} call */
  function mayWrite(call) {
    const why = refusal(call);
    if (why) throw new Error(`${why}, so nothing was changed`);
    workbenchFile(core);
  }

  const MOVED_TIMELINE = "the timeline was moved while this one was building, so it was dropped and nothing was changed: read wb.source() again";

  /** Whether the timeline moved since `asked` (the Core's count then): the write is then dropped, and listed as the Core lists its own. @param {number} asked @param {string} what */
  function overtaken(asked, what) {
    if (away() || core.timelineMoves === asked) return false;
    core.listed("editor", dropped(what).diagnostics);
    return true;
  }

  /**
   * Builds a text as the Core would and, only when it builds, applies it: a refused try is the agent's to read, and is
   * not added to what the person's page lists.
   * @param {Call} call @param {(text: string) => string} draftOf  from the text in force @param {number} asked  the Core's `timelineMoves` as the write was asked for
   */
  async function put(call, draftOf, asked) {
    mayWrite(call);
    // before the draft is made: queued behind another, it would else be made of the moment moved to
    const unmoved = () => { if (overtaken(asked, "the agent's write")) throw new Error(MOVED_TIMELINE); };
    unmoved();
    const base = /** @type {string} */ (core.text);
    const draft = draftOf(base);
    const next = await reloadText(/** @type {Loaded} */ (core.loaded), draft, env);
    mayWrite(call);
    unmoved();
    const moved = "the text changed while this one was building, so nothing was changed: read wb.source() again";
    if (core.text !== base) throw new Error(moved);
    if (!next.composed) return written(false, next.diagnostics);
    // refused in its turn if the person's own write was waiting before it, and once built if the call is then over
    const done = await core.apply(draft, base, () => refusal(call) === null);
    if (!done.ok) {
      if (done.stale) {
        mayWrite(call);
        throw new Error(done.cause === STALE_CAUSE.TIMELINE ? MOVED_TIMELINE : moved);
      }
      return written(false, done.diagnostics.map((d) => listedDiagnostic("editor", d)), NOT_IN_FORCE);
    }
    if (done.changed) {
      wrote.push({ step: done.step, prior: done.prior });
      call.applied += 1;
    }
    return written(true, core.diagnostics());
  }

  /** @param {Call} call @param {(text: string) => string} draftOf @returns {Promise<Written>} */
  function write(call, draftOf) {
    const before = queue;
    const asked = core.timelineMoves;
    const done = before.then(() => put(call, draftOf, asked));
    // one still building when its call has answered can change nothing, so what comes after does not wait for it, but
    // does still wait for what this one was queued behind
    const own = Promise.race([done.then(() => {}, () => {}), call.ended]);
    queue = Promise.all([before, own]);
    call.pending.push(own);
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
        const result = plain({ file: workbenchFile(core).sourceName, status: core.status, diagnostics: marked(core.diagnostics()), run: live() });
        return keptRows(result, () => {
          const notices = result.diagnostics.filter((/** @type {Marked} */ d) => d.notice).length;
          return [
            ...result.diagnostics.map((/** @type {Marked} */ d) => d.text),
            ...(result.run?.parts ?? []).map((/** @type {any} */ p) => (p.state === "stopped" ? `stopped   ${p.name}  ${p.code}` : `running   ${p.name}`)),
            `${result.status}: ${result.diagnostics.length} listed${notices ? `, ${notices} of them a notice` : ""}`,
          ].map((row) => `${row}\n`).join("");
        });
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
      /** @param {unknown[]} args */
      edit(...args) {
        const edits = editsOf(args);
        return write(call, (text) => edited(text, edits));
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
   * Undoes every step the request made, newest first, when those are still the last steps of the history and no other
   * came between them. A step that has left the history (undone, then written over) is not one of them.
   * @returns {Promise<{ ok: true } | { ok: false, why: string }>}
   */
  function undoRequest() {
    const asked = core.timelineMoves;
    const movedTimeline = "the timeline was moved while a step was being undone, so that step was not undone";
    /** @returns {Promise<{ ok: true } | { ok: false, why: string }>} */
    const job = async () => {
      // before the history is read: it is then another moment's
      if (overtaken(asked, "the Undo")) return { ok: false, why: movedTimeline };
      const changedSince = "the text was changed since, or between, the request's steps: undo them one at a time";
      // when none is left, the newest is still asked for below, and refused: nothing of the request is there to undo
      const reachable = wrote.filter((made) => core.hasStep(made.step));
      if (reachable.length) wrote.splice(0, wrote.length, ...reachable);
      const apart = wrote.some((made, i) => i > 0 && made.prior !== wrote[i - 1].step);
      while (wrote.length) {
        const gone = away();
        if (gone) return { ok: false, why: gone };
        if (apart) return { ok: false, why: changedSince };
        // refused in its turn unless the step in force is the request's, a write of the person's waiting before it included
        const done = await core.undo(wrote[wrote.length - 1].step, () => away() === null);
        if (!done.ok) {
          const stale = done.cause === STALE_CAUSE.TIMELINE ? movedTimeline : changedSince;
          return { ok: false, why: done.stale ? away() ?? stale : done.diagnostics.map((d) => `${d.code} ${d.message}`).join("; ") };
        }
        wrote.pop();
      }
      return { ok: true };
    };
    const done = queue.then(job);
    queue = done.catch(() => {});
    return done;
  }

  return { wbFor, undoRequest };
}
