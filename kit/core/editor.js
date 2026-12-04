// The editor stage's model (project/2026-11-27-controls-draft.md, requirements 8 and 9; the generated view `editor`):
// the Program's text (the workbench file, or a preset's example) and its history (kit/page's createHistory). A step
// holds the packages' versions beside the text (`held`), which a package file's edit (`revise`) changes. A release (a
// Grip, a Control with `to`, a custom element's commit), an action's edits and an applied edit are each one step: written
// with kit/page's writeBack, then built and put in force by the host's rebuild. A refused write is a listed diagnostic,
// never silent, and keeps nothing: H011 (the argument is not a literal), H012 (the text changed since the record was
// built, or the edited text does not build or cannot be run). The history moves at one point, as the host's rebuild
// puts the text in force (`commit`): before it, whatever fails or throws is such a refusal with nothing moved; after
// it the write has succeeded. An undo builds the previous text: an edit, not a rewind. Writes run one
// at a time, each on the text the one before it left, and says which history step it left in force, for a writer that
// undoes its own. The history is that of the moment shown: a host that moves along a timeline of its run puts back the
// history of the moment it moved to (`restore`), and a write asked for before that, or before a move that changes no
// text (`abandon`), keeps nothing and says it was dropped. A person's unapplied draft of any of these files is
// `createDraft`'s. No DOM: the host's editor-panel.js draws each textarea over a <pre>.

import { createHistory, writeBack, writeBackAll } from "../page/index.js";

/** H011 is a warning (the Grip or Control is drawn disabled); every other refusal is an error. */
const WARNING_CODES = new Set(["H011"]);

/** `blames`: what a refusal is of, where it is not the text: `moment`, when it was asked, so its own message and fix are what is said. @typedef {{ code: string, severity: "error" | "warning", message: string, fix?: string, blames?: typeof BLAMES.MOMENT }} EditorDiagnostic */
/**
 * What a write answers. `step`: the history step in force after it; `prior`: the one in force before it, the same when
 * nothing changed. `stale`: nothing was done because the writer no longer may: what it named (`from`) was no longer in
 * force by its turn, or its `may` said so. `cause`: the timeline moved while it waited, so what was asked is dropped,
 * its diagnostic a warning that says what.
 * @typedef {{ ok: true, text: string, changed: boolean, step: number, prior: number } | { ok: false, diagnostics: EditorDiagnostic[], stale?: true, cause?: typeof STALE_CAUSE[keyof typeof STALE_CAUSE] }} Outcome
 */
/** @typedef {{ ok: true } | { ok: false, diagnostics: EditorDiagnostic[], stale?: true }} Built */
/** What a refused write may be of other than its text. */
export const BLAMES = Object.freeze({ MOMENT: "moment" });
/** Why a write is stale, where its writer is not the one to say so. */
export const STALE_CAUSE = Object.freeze({ TIMELINE: "timeline" });
/** Where a text to be put in force is from: a write makes a new one; an undo or a redo puts back one that was in force. */
export const TEXT_FROM = Object.freeze({ WRITE: "write", HISTORY: "history" });
/** @typedef {typeof TEXT_FROM[keyof typeof TEXT_FROM]} TextFrom */
/** Asked once a text is built, before it is put in force. @typedef {() => boolean} May */
/** A commit to write back: a part's target and its value (the caller has already rounded it). @typedef {{ part: string, to: string, value: unknown }} Commit */
/** What `revise`'s maker answers: what the step is to hold (what it holds now when that does not change), the text when it changes too and what to advise if the two do not build; or why not. @typedef {{ ok: true, held: any, text?: string, fix?: string } | { ok: false, diagnostics: EditorDiagnostic[] }} Revision */

/**
 * @param {{ code: string, message: string, fix?: string }} d @returns {EditorDiagnostic}
 */
const diagnostic = (d) => ({ code: d.code, severity: WARNING_CODES.has(d.code) ? "warning" : "error", message: d.message, ...(d.fix ? { fix: d.fix } : {}) });

/** What a write asked for before the timeline moved is told. @param {string} what @returns {{ ok: false, stale: true, cause: typeof STALE_CAUSE.TIMELINE, diagnostics: EditorDiagnostic[] }} */
export const dropped = (what) => ({ ok: false, stale: true, cause: STALE_CAUSE.TIMELINE, diagnostics: [{ code: "H012", severity: "warning", message: `the timeline moved before ${what} was put in force, so it is dropped and nothing of it is kept`, fix: "make the change again at the moment shown" }] });

/**
 * @param {{ text: string, held?: unknown, textFile: import("../page/writeback.js").TextFile, recordOf: (part: string) => Record<string, any>, rebuild: (text: string, may?: May, commit?: () => void, from?: TextFrom, held?: any) => Promise<Built>, inForce?: () => boolean }} o
 *   `text` the Program's text as loaded; `textFile` the file it is (load.js's `textFileOf`): a call made in another is
 *   not written; `recordOf(part)` the record in force for a part, which the text was built
 *   from; `rebuild(text, may, commit, from, held)` builds a text on `held` (the first step's is `o.held`) and puts both
 *   in force (rebuildWith below), calling `commit` at that point, or says why it did not (one that answers ok without
 *   calling it is committed on its answer);
 *   `inForce()` whether the record in force was built from the text (the session's `textInForce`), so an Apply of the
 *   unchanged text puts it in force again when it is not
 */
export function createEditor(o) {
  const history = createHistory(o.text, o.held ?? null);
  /** The writes in turn: each starts when the one before it ends. @type {Promise<unknown>} */
  let queue = Promise.resolve();
  let busy = 0;
  /** How many times the timeline has moved under the writes (`restore`, `abandon`). */
  let moves = 0;
  /** @param {string} what @param {(still: (may?: May) => May) => Promise<Outcome>} job @returns {Promise<Outcome>} */
  const inTurn = (what, job) => {
    busy += 1;
    const asked = moves;
    /** Whether the writer still may, once its text is built: the timeline has not moved, and its own `may` allows it. @param {May} [may] @returns {May} */
    const still = (may) => () => moves === asked && (!may || may());
    // the history moves only inside `put`, which does not throw, so a job that throws has moved nothing
    // whatever a write the timeline overtook failed with, it is one that was dropped
    const next = queue.then(() => (moves === asked ? job(still) : dropped(what))).catch((e) => /** @type {Outcome} */ (threw("making the change", e)))
      .then((r) => (!r.ok && moves !== asked ? dropped(what) : r)).finally(() => { busy -= 1; });
    queue = next.catch(() => {});
    return next;
  };
  /** Nothing moved. @returns {Outcome} */
  const same = () => ({ ok: true, text: history.text, changed: false, step: history.step, prior: history.step });
  /** The history moved from the step `prior`. @param {number} prior @returns {Outcome} */
  const moved = (prior) => ({ ok: true, text: history.text, changed: true, step: history.step, prior });
  /** @param {string} what @param {unknown} e @returns {{ ok: false, diagnostics: EditorDiagnostic[] }} */
  const threw = (what, e) => ({ ok: false, diagnostics: [{ code: "LOAD", severity: "error", message: `${what} threw, so nothing is kept: ${e instanceof Error ? e.message : e}` }] });
  /** @param {string} message @returns {Outcome} */
  const stale = (message) => ({ ok: false, stale: true, diagnostics: [{ code: "H012", severity: "error", message, fix: "make the change to the text in force" }] });

  /**
   * `o.rebuild`, with `move` (the history's own step, which cannot fail) made as it puts the text in force. A throw
   * or a refusal before that is the answer, nothing moved; once moved, the write has succeeded whatever followed.
   * @param {string} text @param {() => unknown} move @param {May} [may] @param {TextFrom} [from] @param {unknown} [held] @returns {Promise<Built>}
   */
  async function put(text, move, may, from = TEXT_FROM.WRITE, held = history.held) {
    let committed = false;
    const commit = () => { if (!committed) { committed = true; move(); } };
    /** @type {Built} */
    let built;
    try { built = await o.rebuild(text, may, commit, from, held); } catch (e) { built = threw("putting the text in force", e); }
    if (built.ok) commit();
    return committed ? { ok: true } : built;
  }

  /**
   * A text that some write made: built, then kept as one step, or refused as H012 when it does not build.
   * @param {string} text @param {string} what @param {May} may @returns {Promise<Outcome>}
   */
  async function keep(text, what, may) {
    if (text === history.text) return same();
    const prior = history.step;
    const built = await put(text, () => history.commit(text), may);
    if (built.ok) return moved(prior);
    if (built.stale) return built;
    return refused(`${what}: the edited text does not build or cannot be run, so nothing is kept and the text is unchanged`, built, "write a value the Program accepts");
  }

  /** @param {string} message @param {{ diagnostics: EditorDiagnostic[] }} built @param {string} fix @returns {Outcome} */
  const refused = (message, built, fix) => ({ ok: false, diagnostics: [{ code: "H012", severity: "error", message: `${message}: ${built.diagnostics.map((d) => `${d.code} ${d.message}`).join("; ")}`, fix }] });
  /** Whether a build's refusal is of the moment alone, so no text is to blame and the writer's wrapping would mislead. @param {{ diagnostics: EditorDiagnostic[] }} built */
  const ofTheMoment = (built) => built.diagnostics.length > 0 && built.diagnostics.every((d) => d.blames === BLAMES.MOMENT);

  return {
    /** The text in force. */
    get text() { return history.text; },
    get canUndo() { return history.canUndo; },
    get canRedo() { return history.canRedo; },
    /** What the step in force holds beside the text. */
    get held() { return history.held; },
    /** Whether a history step can still be reached by undo or redo, or is in force. @param {number} step */
    has: (step) => history.has(step),
    /** How many times the timeline has moved under the writes: for a writer that prepares one before it asks. */
    get moves() { return moves; },
    /** Whether a write is in flight. */
    get busy() { return busy > 0; },
    /** A release's value written back: one step. @param {Commit} c @returns {Promise<Outcome>} */
    write: (c) => inTurn(`the write-back of ${c.to} = ${JSON.stringify(c.value)}`, async (still) => {
      const r = writeBack(history.text, o.recordOf(c.part), c.to, c.value, o.textFile);
      if (!r.ok) return { ok: false, diagnostics: [diagnostic(r)] };
      return keep(r.text, `the write-back of ${c.to} = ${JSON.stringify(c.value)}`, still());
    }),
    /** An action's edits, written as one edit of the text: one step. @param {string} part @param {Array<{ to: string, value: unknown }>} edits @returns {Promise<Outcome>} */
    writeAll: (part, edits) => inTurn(`the edits of ${edits.map((e) => e.to).join(", ")}`, async (still) => {
      const r = writeBackAll(history.text, o.recordOf(part), edits, o.textFile);
      if (!r.ok) return { ok: false, diagnostics: [diagnostic(r)] };
      return keep(r.text, `the edits of ${edits.map((e) => e.to).join(", ")}`, still());
    }),
    /** The history as it stands, to be put back by `restore`. */
    snapshot: () => history.save(),
    /**
     * The timeline moved to a moment with another history: it is put in its place. Nothing is built, since the run
     * holds that moment's records already, and a write still waiting, asked of the text shown before, keeps nothing.
     * @param {import("../page/history.js").SavedHistory} was
     */
    restore(was) { history.load(was); moves += 1; },
    /** The timeline is being moved, whether or not the text changes: every write asked for and not yet in force keeps nothing. */
    abandon() { moves += 1; },
    /**
     * The person's text, built: one step; a text that does not build is its build's own diagnostics, and the history
     * is unchanged. The unchanged text is no step: it is built and put in force again only when the record in force
     * is not its own (`inForce`). `from`: the text the draft was made from, for a writer that must not write over
     * another's: refused (`stale`) when another is in force by its turn. `may`: for a writer that can be stopped
     * while its text builds; false then keeps nothing (`stale`).
     * @param {string} draft @param {string} [from] @param {May} [may] @returns {Promise<Outcome>}
     */
    apply: (draft, from, may) => inTurn("the Apply", async (still) => {
      if (from !== undefined && from !== history.text) return stale("the text changed since this draft was made from it, so nothing is kept");
      if (draft === history.text) {
        if (o.inForce?.() ?? true) return same();
        const built = await put(draft, () => {}, still(may));
        return built.ok ? same() : built;
      }
      const prior = history.step;
      const built = await put(draft, () => history.commit(draft), still(may));
      return built.ok ? moved(prior) : built;
    }),
    /**
     * Another version of what the step holds, with the same text or another, one step: `make` builds it from the one
     * in force at its turn, and the text is built on it and put in force. Refused, nothing moves.
     * @param {string} what @param {(held: any) => Promise<Revision>} make @returns {Promise<Outcome>}
     */
    revise: (what, make) => inTurn(what, async (still) => {
      const made = await make(history.held);
      if (!made.ok) return made;
      const text = made.text ?? history.text;
      if (made.held === history.held && text === history.text) return same();
      const prior = history.step;
      const built = await put(text, () => history.commit(text, made.held), still(), TEXT_FROM.WRITE, made.held);
      if (built.ok) return moved(prior);
      if (built.stale || ofTheMoment(built)) return built;
      return refused(`${what}: the Program does not build or cannot be run on the new version, so nothing is kept`, built, made.fix ?? "correct the draft and Apply it again");
    }),
    /**
     * The previous text, built and put in force. `from`: the history step the caller means to undo (an Outcome's
     * `step`), refused (`stale`) when another is in force by its turn, one that left an equal text included. `may`: as
     * apply's.
     * @param {number} [from] @param {May} [may] @returns {Promise<Outcome>}
     */
    undo: (from, may) => inTurn("the Undo", async (still) => (from !== undefined && from !== history.step ? stale("another step is in force since, so nothing is undone") : move(history.previous, history.previousHeld, history.undo, still(may)))),
    /** The next text, built and put in force. @returns {Promise<Outcome>} */
    redo: () => inTurn("the Redo", (still) => move(history.next, history.nextHeld, history.redo, still())),
  };

  /**
   * The step one away, built and put in force, the history stepping there (`go`) as it is; one that cannot be is
   * H012, the history unmoved.
   * @param {string | null} text @param {unknown} held @param {() => unknown} go @param {May} [may] @returns {Promise<Outcome>}
   */
  async function move(text, held, go, may) {
    if (text === null) return same();
    const prior = history.step;
    const built = await put(text, go, may, TEXT_FROM.HISTORY, held);
    if (built.ok) return moved(prior);
    if (built.stale || ofTheMoment(built)) return built;
    return refused("that text cannot be put in force again, so the history stays where it was", built, "edit the text and Apply it");
  }
}

/** The one span two texts differ in: `a`'s `start..end`, which `b` has as `text`. @param {string} a @param {string} b */
function changeOf(a, b) {
  let start = 0;
  const n = Math.min(a.length, b.length);
  while (start < n && a[start] === b[start]) start++;
  let ea = a.length, eb = b.length;
  while (ea > start && eb > start && a[ea - 1] === b[eb - 1]) { ea--; eb--; }
  return { start, end: ea, text: b.slice(start, eb) };
}

/**
 * A draft rebased onto a written text: both were made from `base`, and when the draft's change and the write's do not
 * meet (each is the one span its text differs from `base` in; spans that overlap or touch meet), the written text with
 * the draft's change, else `{ ok: false }`, and the panel keeps the draft and says the text changed under it.
 * @param {string} base @param {string} draft @param {string} written @returns {{ ok: true, text: string } | { ok: false }}
 */
export function rebaseDraft(base, draft, written) {
  if (draft === base) return { ok: true, text: written };
  if (written === base) return { ok: true, text: draft };
  const d = changeOf(base, draft), w = changeOf(base, written);
  if (d.start <= w.end && w.start <= d.end) return { ok: false };
  const [first, second] = d.start < w.start ? [d, w] : [w, d];
  return { ok: true, text: base.slice(0, first.start) + first.text + base.slice(first.end, second.start) + second.text + base.slice(second.end) };
}

/**
 * A person's unapplied draft of one file's text, held while the file moves under it (a write, an undo or redo, a move
 * along the timeline): rebased onto the new text when the two changes do not meet (rebaseDraft), else kept and said
 * to be `under` a changed text. Only its own Apply replaces it. Back on a text it was shown on, it reads as it did
 * there, until the person types again. A draft nobody typed in follows the file.
 * @param {string} text  the file's text as it is
 */
export function createDraft(text) {
  let value = text;
  /** The text the person's draft was made from. */
  let shown = text;
  let under = false;
  /** How the draft read on each text it left, until the person types again. @type {Map<string, string>} */
  const left = new Map();
  /** The texts whose Apply is in flight. @type {Set<string>} */
  const sent = new Set();
  /** The file's text takes the draft's place. @param {string} t */
  const take = (t) => { value = t; shown = t; under = false; left.clear(); };
  /** The file's text is now `t`. @param {string} t */
  const follow = (t) => {
    // the person's own text landing: what they have typed since is already on it, and a rebase would put back what
    // they took out of it while it built
    if (sent.delete(t)) { shown = t; under = false; left.clear(); return; }
    if (value === shown && !left.size) return take(t);
    if (t === shown) { under = false; return; }
    left.set(shown, value);
    // as it read there before: a rebase there and back again need not give the same text
    const was = left.get(t);
    const r = was === undefined ? rebaseDraft(shown, value, t) : /** @type {const} */ ({ ok: true, text: was });
    if (r.ok) { value = r.text; shown = t; under = false; } else under = true;
  };
  return {
    get value() { return value; },
    /** The text the draft was typed on: the draft is the file's own while `value` is this. */
    get base() { return shown; },
    get under() { return under; },
    /** The file the draft was typed on is shown again, in another view of it: an Apply asked from the last is not waited for. */
    resume() { sent.clear(); under = false; },
    /** The person typed. @param {string} v */
    type(v) { value = v; left.clear(); },
    follow,
    take,
    /** The person asked to Apply `submitted`; `applied` or `refused` says how it ended. @param {string} submitted */
    submit(submitted) { if (submitted !== shown) sent.add(submitted); },
    /** @param {string} submitted */
    refused(submitted) { sent.delete(submitted); },
    /**
     * The person's Apply of `submitted` succeeded, the file now `t`: the draft is that text, unless they typed on
     * while it built, and then what they typed stays, a draft made on `submitted`.
     * @param {string} submitted @param {string} t
     */
    applied(submitted, t) {
      sent.delete(submitted);
      if (value === submitted) return take(t);
      shown = submitted;
      under = false;
      left.clear();
      follow(t);
    },
  };
}

/**
 * The host's rebuild for an editor: the text built on the packages its step holds (load.js's `reloadText`), then put
 * in force on the running session (`session.install`: each part's rebuild logged, all or none), or, when the session
 * cannot take it as an edit, or `restarts(next)` says why it must not (new package code), as a new run (`remount`,
 * told why and where the text is from). A text that does not build
 * is its error diagnostics; so is one `remount` refuses (its answer) or throws for, which must then have changed
 * nothing. As the text is put in force `installed(next)` (in place only: the host keeps that load) and `commit` are
 * called, neither of which may fail; `remount` calls the `commit` it is handed at its own swap. `current()` is null
 * once what the editor writes to has been replaced, and the text is then `stale`.
 * @param {{ reload: (text: string, held?: any) => Promise<import("./load.js").Loaded>, restarts?: (next: import("./load.js").Loaded) => string | null, current: () => { session: { install: (next: import("./load.js").Loaded, committed?: () => void) => import("./types.js").Installed } | null } | null, remount: (next: import("./load.js").Loaded, why: string, commit: () => void, from: TextFrom) => unknown, installed?: (next: import("./load.js").Loaded) => unknown }} o
 * @returns {(text: string, may?: May, commit?: () => void, from?: TextFrom, held?: any) => Promise<Built>}
 */
export function rebuildWith(o) {
  return async (text, may, commit = () => {}, from = TEXT_FROM.WRITE, held) => {
    const next = await o.reload(text, held);
    /** @param {string} why @returns {Built} */
    const stopped = (why) => ({ ok: false, stale: true, diagnostics: [{ code: "H012", severity: "error", message: `${why} while the text built, so nothing is kept` }] });
    // nothing awaits from here to the install, so what `may` and `current` say holds for it
    if (may && !may()) return stopped("the writer was stopped");
    const now = o.current();
    if (!now) return stopped("what the text is written to was replaced");
    if (!next.composed) {
      const errors = next.diagnostics.filter((d) => d.severity === "error");
      return { ok: false, diagnostics: (errors.length ? errors : [{ code: "LOAD", severity: /** @type {const} */ ("error"), message: "the text did not build" }]).map((/** @type {any} */ d) => ({ code: d.code, severity: d.severity, message: d.message, ...(d.fix ? { fix: d.fix } : {}) })) };
    }
    let taken = false;
    const installed = () => { if (taken) return; taken = true; o.installed?.(next); commit(); };
    const restart = o.restarts?.(next) ?? (now.session ? null : "nothing is running");
    const r = restart === null && now.session ? now.session.install(next, installed) : /** @type {const} */ ({ ok: false, reload: true, why: restart ?? "" });
    if (r.ok) installed();
    else {
      try {
        const refused = /** @type {EditorDiagnostic[] | undefined} */ (await o.remount(next, r.why, commit, from));
        if (refused?.length) return { ok: false, diagnostics: refused };
      } catch (e) {
        return { ok: false, diagnostics: [{ code: "LOAD", severity: "error", message: `no run could be made of the text, so the one before it stays: ${e instanceof Error ? e.message : e}` }] };
      }
    }
    return { ok: true };
  };
}
