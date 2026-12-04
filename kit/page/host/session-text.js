// The text in force in a session, which is the text at the run's T: a new text put in force (`install`) is an entry of
// the run's log (kit/run's rebuild inputs carry it), so a scrub, a seek or a Resume moves the text with the run, and
// this reads which one is in force from the run (`run.edited`) and holds none of its own. Also the text's record put
// back where a refused write left a preview's. The one place a session holds its texts; what else it runs (a preview's
// build, a sweep) reads them here. No DOM.

import { isPagePart } from "../../workbench/index.js";
import { misfit } from "../../define/params.js";

/** @typedef {ReturnType<typeof import("../page.js").createPage>} Page */

/**
 * What a composed record says that a running session cannot take as an edit, by section, for telling a new text the
 * run can take from one that needs a new run. It is the whole record but what `install` hands the run or the run
 * plans again itself: each part's `record` (a rebuild input carries it), a wire's `convert` and a written edge's `edge`
 * (planned from the records in force, kit/run's replan.js), and a written edge's source `line`. So it holds no list of
 * what a composed record is made of: a field kit/workbench adds is compared, and a difference there is a new run, never an
 * edit accepted and not run (issue 43varg: the list this replaced lacked the written frame edges and a wire's options).
 * @param {any} c @returns {Record<string, string>}
 */
function shapeOf(c) {
  const { parts, wires, frames, ...rest } = c;
  return {
    parts: JSON.stringify((parts ?? []).map((/** @type {any} */ p) => (isPagePart(p) ? p : { ...p, record: null }))),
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
 * @param {object} o
 * @param {import("../../core/load.js").Loaded} o.loaded  the load the session was made of
 * @param {any} o.composed  its composed record
 * @param {string[]} o.userParts  every part but the page
 * @param {(r: { code: string, severity: "error" | "warning", message: string, fix?: string }) => void} o.refuse  says a refusal found here
 * @param {() => void} o.dropDrags  drops what a person holds: the run moved under it
 * @param {() => void} o.notify  tells the panels
 * @param {(message: string) => void} o.onProblem
 * @param {import("../../run/scheduler.js").RunOptions["build"]} [o.logBuild]  the host's build, which knows the texts of a log the session was handed
 */
export function createSessionText(o) {
  const { loaded, composed, userParts } = o;
  /**
   * A text as built: its rebuild and the composition it built, whose records hold the text's own param declarations (a
   * record a rebuild makes holds the values the build was handed). `load`: the load it was installed from (the
   * session's own for the first), null for a text the session did not build.
   * @typedef {{ source: string, rebuild: import("../../core/load.js").Loaded["rebuild"], composed: any, load: import("../../core/load.js").Loaded | null }} Text
   */
  /** @type {Text} */
  const first = { source: loaded.source, rebuild: loaded.rebuild, composed, load: loaded };
  /** Each text installed, by its edit's number, which the run's log carries. @type {Map<number, Text>} */
  const edits = new Map();
  /** The latest build of each text, which is what a text builds as. @type {Map<string, Text>} */
  const bySource = new Map([[first.source, first]]);
  let made = 0;
  /** The run's page, once it is made (`attach`). @type {Page} */
  let page;
  /** The text a source is: one this session built, else one a log it was handed holds, which only the host's build can build. @param {string} source @returns {Text} */
  const textOf = (source) => bySource.get(source) ?? {
    source, composed, load: null,
    rebuild: (/** @type {string} */ part, /** @type {Record<string, unknown>} */ params, /** @type {{ args?: Record<string, unknown> } | undefined} */ more) => {
      if (!o.logBuild) throw new Error("this session has not built the text the log holds, so it cannot build from it");
      return o.logBuild(part, params, { ...more, text: source });
    },
  };
  /** The text in force at the run's T: the last edit's the run has applied, else the one the session loaded. @returns {Text} */
  const current = () => {
    const e = page?.run.edited;
    if (!e) return first;
    const t = e.edit === undefined ? undefined : edits.get(e.edit);
    return t && t.source === e.text ? t : textOf(e.text);
  };
  /** Each part's Program text at the run's T (the workbench file, or the preset's example). @type {Record<string, string>} */
  const texts = {};
  if (loaded.source) for (const n of userParts) Object.defineProperty(texts, n, { enumerable: true, get: () => current().source });
  /**
   * The text each record was built from: the load's, `install`'s, and a build-time param's rebuild (a preview built
   * with an argument overridden has none). Every record the run puts in force is of the text in force then, or a
   * preview over it, so one that is not of that text is a preview no release wrote (`restore`).
   * @type {WeakMap<object, string>}
   */
  const textOfRecord = new WeakMap();
  /** @param {unknown} record @param {string} source */
  const builtFrom = (record, source) => { if (record !== null && typeof record === "object") textOfRecord.set(record, source); };
  for (const p of composed.parts) builtFrom(p.record, first.source);
  /** A part's param declarations in a text. @param {Text} t @param {string} part @returns {Record<string, any>} */
  const paramsIn = (t, part) => t.composed.parts.find((/** @type {any} */ p) => p.name === part)?.record?.params ?? {};
  /**
   * The run's build (a build-time param's input, a preview): from the text the run names, which it does once an edit's
   * is in force, else the one in force.
   * @param {string} part @param {Record<string, unknown>} params @param {{ text?: string, args?: Record<string, unknown> }} [more]
   */
  const built = (part, params, more = {}) => {
    const { text: source, ...rest } = more;
    const t = source === undefined || source === current().source ? current() : textOf(source);
    const record = /** @type {NonNullable<Text["rebuild"]>} */ (t.rebuild)(part, params, rest.args ? rest : undefined);
    if (!rest.args) builtFrom(record, t.source);
    return record;
  };
  /** The record in force for a part (a rebuild changes it, one that keeps the key included). @param {string} part @returns {Record<string, any>} */
  const recordOf = (part) => (page.run.composed ?? composed).parts.find((/** @type {any} */ p) => p.name === part)?.record ?? {};
  /** Whether the record in force for a part is one the text in force was built into. @param {string} part */
  const ownsRecord = (part) => textOfRecord.get(recordOf(part)) === current().source;
  /** The failed restores said, by part and text. */
  const unrestoredSaid = new Set();
  /** Whether the declarations `decls` declare `name` and take `value`. @param {Record<string, any> | undefined} decls @param {string} name @param {unknown} value */
  const takes = (decls, name, value) => !!decls?.[name] && !misfit(value, decls[name]);
  /**
   * A new record of the text `t` for a part, and the set params it is not built with (`unset`): the run puts both in
   * force together, so `$` and the record agree. The build is handed only values the run holds as set; every other
   * param takes what `t` declares. A declared value that `t` changes wins over a set one, where both texts' own
   * declarations show the param (a param only another's value adds keeps its set value). The build decides what `t`
   * takes. When it refuses, the values the texts' declarations show it cannot take (a param removed, or a value that
   * misfits) are left out, then tried again one at a time, so one the Program does take is kept. Throws when it does
   * not build without them either. A text with no rebuild gives its own record, built with none.
   * @param {Text} t @param {string} part @returns {{ record: Record<string, any>, unset: string[] }}
   */
  const recordFrom = (t, part) => {
    const set = page.run.setParams(part);
    if (!t.rebuild) return { record: t.composed.parts.find((/** @type {any} */ p) => p.name === part)?.record, unset: Object.keys(set) };
    const before = paramsIn(current(), part);
    const declared = paramsIn(t, part);
    const redeclared = (/** @type {string} */ n) => Object.hasOwn(before, n) && Object.hasOwn(declared, n) && before[n].value !== declared[n].value;
    const build = (/** @type {string[]} */ names) => /** @type {NonNullable<Text["rebuild"]>} */ (t.rebuild)(part, Object.fromEntries(names.map((n) => [n, set[n]])));
    let kept = Object.keys(set).filter((n) => !redeclared(n));
    /** @type {Record<string, any>} */
    let record;
    try { record = build(kept); } catch (e) {
      const suspects = kept.filter((n) => (Object.hasOwn(declared, n) ? !takes(declared, n, set[n]) : Object.hasOwn(before, n)));
      if (!suspects.length) throw e;
      kept = kept.filter((n) => !suspects.includes(n));
      record = build(kept);
      for (const n of suspects) {
        try { record = build([...kept, n]); kept = [...kept, n]; } catch { /* the Program does not take it: its declared value */ }
      }
    }
    // a workbench file's rebuild reads no params and so refuses none: its record's declarations say what it takes
    return { record, unset: Object.keys(set).filter((n) => !kept.includes(n) || !takes(record.params, n, set[n])) };
  };
  /** The rebuild input a record of the text is logged as. @param {string} part @param {ReturnType<typeof recordFrom>} made */
  const rebuildOf = (part, { record, unset }) => ({ kind: "rebuild", part, record, ...(unset.length ? { unset } : {}) });
  /**
   * Puts the text in force again where a record is not its own: a preview that no release wrote (a refused write's).
   * Each such part gets the text's record, built with the run's params, at once; it is no edit, so the log holds no
   * text for it. `parts`: those to look at.
   * @param {readonly string[]} [parts]
   */
  function restore(parts = userParts) {
    for (const part of parts) {
      if (ownsRecord(part)) continue;
      const text = current();
      /** @type {ReturnType<typeof recordFrom> | undefined} */
      let record;
      /** Why the Program did not build with the run's values, when it threw. */
      let threw = "";
      try { record = recordFrom(text, part); } catch (e) { threw = e instanceof Error ? e.message : String(e); }
      if (record?.record) {
        builtFrom(record.record, text.source);
        page.run.inputNow(rebuildOf(part, record));
        if (ownsRecord(part)) continue;
      } else if (!threw) continue;
      const key = JSON.stringify([part, text.source]);
      if (unrestoredSaid.has(key)) continue;
      unrestoredSaid.add(key);
      const why = threw || (/** @type {Array<{ code: string, message: string }>} */ (page.run.builds.at(-1)?.diagnostics ?? [])).map((d) => `${d.code} ${d.message}`).join("; ");
      o.refuse({ code: "H012", severity: "error", message: `the text's record of part ${part} does not rebuild at T = ${page.run.seconds}, so the record in force is not the text's: ${why}`, fix: "edit the text and Apply it" });
    }
  }

  /** One step after a text is in force: it cannot undo that, so its throw is said and no more. @param {string} what @param {() => void} step */
  const after = (what, step) => {
    try { step(); } catch (e) {
      try { o.onProblem(`the text is in force, and ${what} threw: ${e instanceof Error ? e.message : e}`); } catch { /* a host that cannot be told */ }
    }
  };

  /**
   * A new text of the Program put in force (load.js's `reloadText` built it): when the composed record differs only
   * in its parts' records (`shapeOf`: the same parts, wires and their options, written frame edges, layout, shown part
   * and clock), each part's rebuild is logged carrying the text, all at one stamp (built with the run's set params, so
   * the record is the last preview's and the part does not restart again; `recordFrom` says which are kept). It is an
   * entry of the run's timeline: made from an earlier point it discards the later history.
   * Otherwise, and when the run would fail to rebuild by one of its records, nothing is changed or logged and the
   * answer is `{ ok: false, reload: true, why }`: the host starts a new run on the text, which judges it. A throw
   * on the way leaves the run as it was too. `committed` is called once, as the run takes the text and before
   * anything is told of it; it must not fail. What throws after it is said through onProblem, the text in force.
   * @param {import("../../core/load.js").Loaded} next @param {() => void} [committed]
   * @returns {import("../../core/types.js").Installed}
   */
  function install(next, committed = () => {}) {
    if (!next.composed) return { ok: false, reload: true, why: "the text did not build" };
    const differs = shapeDiff(next.composed, composed);
    if (differs.length) return { ok: false, reload: true, why: `the workbench changed in more than its parts' records (its ${differs.join(", ")}), which a run cannot take as an edit, so it runs again as a new run` };
    /** @type {Text} */
    const edited = { source: next.source, rebuild: next.rebuild, composed: next.composed, load: next };
    // every part's record is built before anything changes: a Program may refuse the run's values together with the
    // text's new ones, and then the run cannot take the text as an edit
    /** @type {Map<string, ReturnType<typeof recordFrom>>} */
    const records = new Map();
    for (const part of userParts) {
      try { records.set(part, recordFrom(edited, part)); } catch (e) {
        return { ok: false, reload: true, why: `the edited text does not build with the run's param values (${e instanceof Error ? e.message : e}), so it runs again as a new run at its own` };
      }
    }
    // known to the run's build before the records go in: a param wire can ask it from the new text on the way
    const edit = ++made;
    const same = bySource.get(edited.source);
    edits.set(edit, edited);
    bySource.set(edited.source, edited);
    const forget = () => {
      edits.delete(edit);
      if (same) bySource.set(edited.source, same); else bySource.delete(edited.source);
    };
    /** @type {ReturnType<typeof page.run.rebuildNow>} */
    let failed;
    try {
      // every part or none (kit/run's rebuildNow), an edit from an earlier point discarding the later history
      failed = page.run.rebuildNow(userParts.map((/** @type {string} */ part) => {
        const record = /** @type {ReturnType<typeof recordFrom>} */ (records.get(part));
        builtFrom(record.record, edited.source);
        return { ...rebuildOf(part, record), text: edited.source, edit };
      }));
    } catch (e) {
      forget();
      throw e;
    }
    if (failed.length) {
      // the records go in one at a time, each planned against the others' old ones, so this may be a text that runs
      // whole: a new run is its judge
      forget();
      const why = failed.map((d) => `the run cannot rebuild part ${d.part} by this text in place: ${d.message}`).join("; ");
      return { ok: false, reload: true, why: `${why}, so it runs again as a new run` };
    }
    // the commit point: the run holds the text, and nothing from here takes that back
    committed();
    after("dropping the drags the run moved under", o.dropDrags);
    after("telling the panels", o.notify);
    return { ok: true };
  }

  return {
    /** Each part's Program text, as the page reads it. */
    texts,
    /** The text in force at the run's T: its source, its rebuild, its composition and its load. */
    get text() { return current(); },
    /** The run's build, from the text of the record in force. */
    build: built,
    recordOf,
    /** @param {Page} made  the run's page */
    attach(made) { page = made; },
    inForce: () => userParts.every(ownsRecord),
    restore,
    install,
  };
}
