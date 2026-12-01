// The text in force in a session: which of its builds each record is from, a new text put in force (`install`), and
// the text put back where a scrub or a refused write left another's record. The one place a session holds a text; what
// else it runs (a preview's build, a sweep) reads it here. No DOM.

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
 */
export function createSessionText(o) {
  const { loaded, composed, userParts } = o;
  /** Each part's Program text now (the workbench file's, or the preset's example): `install` changes it. @type {Record<string, string>} */
  const texts = loaded.source ? Object.fromEntries(userParts.map((/** @type {string} */ n) => [n, loaded.source])) : {};
  /**
   * A text as built: its rebuild and the composition it built, whose records hold the text's own param declarations (a
   * record a rebuild makes holds the values the build was handed).
   * @typedef {{ rebuild: import("../../core/load.js").Loaded["rebuild"], composed: any }} Text
   */
  /** The text in force, at first the one the session loaded: `install` swaps it. @type {Text} */
  let text = { rebuild: loaded.rebuild, composed };
  /** The text each record was built from. @type {WeakMap<object, Text>} */
  const textOfRecord = new WeakMap();
  /** @param {unknown} record @param {Text} t */
  const builtFrom = (record, t) => { if (record !== null && typeof record === "object") textOfRecord.set(record, t); };
  for (const p of composed.parts) builtFrom(p.record, text);
  /**
   * The records built from the text in force: its build's, `install`'s, and a build-time param's rebuild of it (a
   * preview built with an argument overridden is not one). A record in force that is not among them came from another
   * text (a scrub back past a write-back), and the session puts the text in force again (`restoreText`).
   * @type {WeakSet<object>}
   */
  let ofText = new WeakSet(composed.parts.map((/** @type {any} */ p) => p.record).filter((/** @type {unknown} */ r) => r !== null && typeof r === "object"));
  /** A part's param declarations in a text. @param {Text} t @param {string} part @returns {Record<string, any>} */
  const paramsIn = (t, part) => t.composed.parts.find((/** @type {any} */ p) => p.name === part)?.record?.params ?? {};
  /** The run's page, once it is made (`attach`): its build is asked before then. @type {Page} */
  let page;
  /**
   * The run's build (a build-time param's input, a preview): from the text the record in force was built from, so a
   * rewind that applies an input from before an edited text builds what played.
   * @param {string} part @param {Record<string, unknown>} params @param {{ args?: Record<string, unknown> }} [more]
   */
  const built = (part, params, more) => {
    const t = (page ? textOfRecord.get(recordOf(part)) : undefined) ?? text;
    const record = /** @type {NonNullable<Text["rebuild"]>} */ (t.rebuild)(part, params, more);
    builtFrom(record, t);
    if (t === text && record !== null && typeof record === "object" && !Object.keys(more?.args ?? {}).length) ofText.add(record);
    return record;
  };
  /** The record in force for a part (a rebuild changes it, one that keeps the key included). @param {string} part @returns {Record<string, any>} */
  const recordOf = (part) => (page.run.composed ?? composed).parts.find((/** @type {any} */ p) => p.name === part)?.record ?? {};
  /** Each part whose text failed to rebuild after a scrub: the record in force it left and the params it was built with. @type {Map<string, { was: object, params: string }>} */
  const unrestored = new Map();
  /** The parts whose failed restore was said, once per text. */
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
    const then = textOfRecord.get(recordOf(part));
    const before = then ? paramsIn(then, part) : {};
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
   * Puts a record of the text in force at once (kit/run's inputNow: no frame shows the text new and the record old),
   * unsetting the params it was not built with.
   * @param {string} part @param {ReturnType<typeof recordFrom>} made
   */
  function putInForce(part, made) {
    ofText.add(made.record);
    builtFrom(made.record, text);
    page.run.inputNow(rebuildOf(part, made));
  }
  /**
   * The text is the source of truth, and a rewind moves the run, not the text (the integrator's ruling, 2026-11-27):
   * after a scrub or a seek, each part whose record in force is not the text's gets the text's, built with the run's
   * params, at the new T, as `install` does. It is no edit, so the later history stays. `parts`: those to look at.
   * @param {readonly string[]} [parts]
   */
  function restore(parts = userParts) {
    for (const part of parts) {
      const was = recordOf(part);
      if (ofText.has(was)) continue;
      // the same record in force and params rebuild the same way: a scrub held there does not log the failure again
      const params = JSON.stringify(page.run.params(part));
      const last = unrestored.get(part);
      if (last && last.was === was && last.params === params) continue;
      /** @type {ReturnType<typeof recordFrom> | undefined} */
      let made;
      /** Why the Program did not build with the run's values, when it threw. */
      let threw = "";
      try { made = recordFrom(text, part); } catch (e) { threw = e instanceof Error ? e.message : String(e); }
      if (made?.record) {
        putInForce(part, made);
        if (ofText.has(recordOf(part))) { unrestored.delete(part); continue; }
      } else if (!threw) continue;
      unrestored.set(part, { was, params });
      if (unrestoredSaid.has(part)) continue;
      unrestoredSaid.add(part);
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
   * and clock), each part's rebuild is logged (built with the run's set params, so the record is the last
   * preview's and the part does not restart again; `recordFrom` says which are kept), and the texts follow.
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
    const edited = { rebuild: next.rebuild, composed: next.composed };
    // every part's record is built before anything changes: a Program may refuse the run's values together with the
    // text's new ones, and then the run cannot take the text as an edit
    /** @type {Map<string, ReturnType<typeof recordFrom>>} */
    const records = new Map();
    for (const part of userParts) {
      try { records.set(part, recordFrom(edited, part)); } catch (e) {
        return { ok: false, reload: true, why: `the edited text does not build with the run's param values (${e instanceof Error ? e.message : e}), so it runs again as a new run at its own` };
      }
    }
    // the run's build reads which text a record is from, so the text is the new one while the records go in, and
    // the one before again when they do not
    const was = { text, ofText };
    const back = () => ({ text, ofText } = was);
    text = edited;
    ofText = new WeakSet();
    /** @type {ReturnType<typeof page.run.rebuildNow>} */
    let failed;
    try {
      // every part or none (kit/run's rebuildNow), an edit from an earlier point discarding the later history
      failed = page.run.rebuildNow(userParts.map((/** @type {string} */ part) => {
        const made = /** @type {ReturnType<typeof recordFrom>} */ (records.get(part));
        ofText.add(made.record);
        builtFrom(made.record, edited);
        return rebuildOf(part, made);
      }));
    } catch (e) {
      back();
      throw e;
    }
    if (failed.length) {
      // the records go in one at a time, each planned against the others' old ones, so this may be a text that runs
      // whole: a new run is its judge
      back();
      const why = failed.map((d) => `the run cannot rebuild part ${d.part} by this text in place: ${d.message}`).join("; ");
      return { ok: false, reload: true, why: `${why}, so it runs again as a new run` };
    }
    // the commit point: the run holds the text, and nothing from here takes that back
    unrestored.clear();
    unrestoredSaid.clear();
    for (const part of userParts) if (next.source) texts[part] = next.source;
    committed();
    after("dropping the drags the run moved under", o.dropDrags);
    after("telling the panels", o.notify);
    return { ok: true };
  }

  return {
    /** Each part's Program text, as the page reads it. */
    texts,
    /** The text in force: its rebuild and its composition. */
    get text() { return text; },
    /** The run's build, from the text of the record in force. */
    build: built,
    recordOf,
    /** @param {Page} made  the run's page */
    attach(made) { page = made; },
    inForce: () => userParts.every((/** @type {string} */ part) => ofText.has(recordOf(part))),
    restore,
    install,
  };
}
