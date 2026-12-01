// A Core's subscribers. One that throws changes nothing of what the Core was doing: the others are told, and the throw
// is handed back to be listed.

/** @import { CoreChange } from "./types.js" */

/** @param {(change: CoreChange, thrown: unknown) => void} threw */
export function createListeners(threw) {
  /** @type {Set<(change: CoreChange) => void>} */
  const all = new Set();
  return {
    /** @param {(change: CoreChange) => void} listener @returns {() => void} unsubscribes */
    add(listener) {
      all.add(listener);
      return () => { all.delete(listener); };
    },
    /** @param {CoreChange} change */
    tell(change) {
      for (const listener of all) {
        try { listener(change); } catch (e) { threw(change, e); }
      }
    },
  };
}
