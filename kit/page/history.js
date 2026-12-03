// The Program text's history (project/2026-11-27-controls-draft.md, requirement 8): a release, an action's edits or an
// applied edit is one step. An undo gives the previous text, which the host builds and logs as a rebuild (an undo is
// an edit, not a rewind); a new edit after an undo drops the redo. Each step has an identity, which undo and redo go
// back to: two steps may leave equal texts, so a text does not say whose step is in force. Pure.

/** @typedef {{ text: string, step: number }} Entry */
/** A history as `save` gives it. @typedef {{ before: Entry[], now: Entry, after: Entry[] }} SavedHistory */

/** @param {string} text  the text as it is */
export function createHistory(text) {
  /** @type {Entry[]} */
  const before = [];
  /** @type {Entry[]} */
  const after = [];
  /** How many steps have been made: a dropped redo's number is not used again. */
  let made = 0;
  /** @type {Entry} */
  let now = { text, step: made };
  /** The entry taken from `from` becomes the one in force, which goes to `to`. @param {Entry[]} from @param {Entry[]} to */
  const go = (from, to) => {
    const next = from.pop();
    if (!next) return null;
    to.push(now);
    now = next;
    return now.text;
  };
  return {
    get text() { return now.text; },
    /** The identity of the step in force; the first text's before any. */
    get step() { return now.step; },
    get canUndo() { return before.length > 0; },
    get canRedo() { return after.length > 0; },
    /** The text `undo` would give, or null at the first: read before it is moved to. */
    get previous() { return before.at(-1)?.text ?? null; },
    /** The text `redo` would give, or null when there is none. */
    get next() { return after.at(-1)?.text ?? null; },
    /** The history as it stands, for a host to put back (`load`): where a timeline moves to an earlier moment. */
    save: () => ({ before: [...before], now, after: [...after] }),
    /** Puts back what `save` gave. A step made from here is numbered past every one made before. @param {SavedHistory} was */
    load(was) { before.splice(0, before.length, ...was.before); after.splice(0, after.length, ...was.after); now = was.now; },
    /** Whether a step is still reachable (behind, in force or ahead): a redo that a new text dropped is not. @param {number} step */
    has: (step) => [...before, now, ...after].some((e) => e.step === step),
    /** A new text, one step; the same text is no step. @param {string} next */
    commit(next) { if (next === now.text) return; before.push(now); now = { text: next, step: ++made }; after.length = 0; },
    /** The previous text, or null at the first. @returns {string | null} */
    undo: () => go(before, after),
    /** The next text, or null when there is none. @returns {string | null} */
    redo: () => go(after, before),
  };
}
