// What the page's adapters to a Claude artifact share (model.js, tools.js): asking the host for a capability within
// a time limit, and writing what it said as JSON for the core to read.

/** How long the host's `use(…)`, or a question to it that waits for nothing of the person's (`limits()`, a listing),
 * may take before it is taken not to come. */
export const USE_MS = 10_000;

/** A string with each lone surrogate replaced, which the core could not read as JSON. The replacement is
 * written as an escape: an artifact host refuses a page that holds the character. */
const wellFormed = (/** @type {string} */ _key, /** @type {unknown} */ v) => (typeof v === "string" ? v.replace(/\p{Surrogate}/gu, "\u{fffd}") : v);

/** @param {unknown} said  empty where it cannot be written, which the core reads as no answer it can take */
export function write(said) {
  try {
    return JSON.stringify(said, wellFormed) ?? "";
  } catch {
    return "";
  }
}

/**
 * @param {{ claude?: () => any, setTimer?: (fn: () => void, ms: number) => unknown, clearTimer?: (h: unknown) => void }} deps  `claude` gives the host object
 */
export function createClaudeUse(deps) {
  const setTimer = deps.setTimer ?? ((fn, ms) => setTimeout(fn, ms));
  const clearTimer = deps.clearTimer ?? ((h) => clearTimeout(/** @type {any} */ (h)));
  /** A capability's `use`, while it is out or once it gave one: a late answer serves the next request. @type {Map<string, Promise<any>>} */
  const asked = new Map();

  /** `work`'s value, or undefined when it fails or takes too long. @param {() => any} work */
  async function within(work) {
    /** @type {unknown} */
    let timer;
    const late = new Promise((resolve) => { timer = setTimer(() => resolve(undefined), USE_MS); });
    try {
      return await Promise.race([work(), late]);
    } catch {
      return undefined;
    } finally {
      clearTimer(timer);
    }
  }

  /** The host's capability `name`, or undefined where it gives none `is` takes. @param {string} name @param {(c: any) => boolean} is */
  async function capability(name, is) {
    let out = asked.get(name);
    if (!out) {
      const use = deps.claude?.()?.use;
      if (typeof use !== "function") return undefined;
      const given = Promise.resolve()
        .then(() => deps.claude?.().use(name))
        .then((c) => (is(c) ? c : undefined));
      // a host that gives nothing, or refuses, is asked again by the next request
      const forget = () => { if (asked.get(name) === given) asked.delete(name); };
      void given.then((c) => { if (!c) forget(); }, forget);
      asked.set(name, given);
      out = given;
    }
    const kept = out;
    return within(() => kept);
  }

  return { within, capability };
}
