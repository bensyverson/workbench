// What a person's previews have put in force that no write has taken yet (a drag still held, or a release whose write is
// still building), so a host that moves its run along the timeline can take them out first. A part's record is only
// named: the host puts its text's back. A param is held with the value it had before its first preview, which no
// record or text says. No DOM and no run: page.js reads and logs the values.

/** @typedef {{ part: string, name: string, before: unknown, shown: unknown }} HeldParam  `shown`: the latest previewed value */

export function createUnwritten() {
  /** @type {Set<string>} */
  const records = new Set();
  /** @type {Map<string, HeldParam>} */
  const params = new Map();
  const key = (/** @type {string} */ part, /** @type {string} */ name) => JSON.stringify([part, name]);
  return {
    /** A preview of an argument changed a part's record. @param {string} part */
    record(part) { records.add(part); },
    /**
     * A preview changed a param from `before` to `shown`. It carries on what is held when `before` is what that
     * showed; else something else has set the param since, and this one starts from there.
     * @param {string} part @param {string} name @param {unknown} before @param {unknown} shown
     */
    param(part, name, before, shown) {
      const held = params.get(key(part, name));
      if (held && Object.is(held.shown, before)) held.shown = shown;
      else params.set(key(part, name), { part, name, before, shown });
    },
    /** A param set on purpose (a param field), which is no preview. @param {string} part @param {string} name */
    forget(part, name) { params.delete(key(part, name)); },
    /**
     * A param's release of `value` is handed to a writer; call what this answers as the write ends. Written, the value
     * is what the param goes back to from here; refused, it stays set. A later preview of it is held either way. What
     * was taken (`take`) since the release is not touched, nor what has been held since.
     * @param {string} part @param {string} name @param {unknown} value @returns {(written: boolean) => void}
     */
    releasing(part, name, value) {
      const k = key(part, name);
      const held = params.get(k);
      return (written) => {
        if (!held || params.get(k) !== held) return;
        if (Object.is(held.shown, value)) params.delete(k);
        else if (written) held.before = value;
      };
    },
    /** All that is held, which is then held no more. @returns {{ records: string[], params: HeldParam[] }} */
    take() {
      const all = { records: [...records], params: [...params.values()] };
      records.clear();
      params.clear();
      return all;
    },
  };
}
