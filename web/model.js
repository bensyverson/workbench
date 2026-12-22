// A Program's asks in a Claude artifact: it calls `claude.use("sample")` with the call the core made and hands back
// what `sample` said, as JSON. The core decides everything else (what is asked, of which model, what a reply means);
// this knows only where the bytes go. What comes back is outside data.

/** How long the host's `use("sample")`, or the `sample`'s `limits()`, may take before the ask is told it is missing.
 * Both are a handshake with the host, with nothing of the person's to wait for. The call itself has no timeout: the
 * first one may wait for the person's consent, and an answer may take minutes. */
export const USE_MS = 10_000;

/** A string with each lone surrogate replaced, which the core could not read as JSON. The replacement is
 * written as an escape: an artifact host refuses a page that holds the character. */
const wellFormed = (/** @type {string} */ _key, /** @type {unknown} */ v) => (typeof v === "string" ? v.replace(/\p{Surrogate}/gu, "\u{fffd}") : v);

/** @param {unknown} said  empty where it cannot be written, which the core reads as no answer it can take */
function write(said) {
  try {
    return JSON.stringify(said, wellFormed) ?? "";
  } catch {
    return "";
  }
}

/**
 * @param {{ claude?: () => any, setTimer?: (fn: () => void, ms: number) => unknown, clearTimer?: (h: unknown) => void }} deps  `claude` gives the host object
 */
export function createModel(deps) {
  const setTimer = deps.setTimer ?? ((fn, ms) => setTimeout(fn, ms));
  const clearTimer = deps.clearTimer ?? ((h) => clearTimeout(/** @type {any} */ (h)));
  /** The host's `use("sample")`, while it is out or once it gave a function: a late answer serves the next ask. @type {Promise<any> | null} */
  let asked = null;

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

  /** The host's `sample`, or undefined. */
  async function found() {
    if (!asked) {
      const use = deps.claude?.()?.use;
      if (typeof use !== "function") return undefined;
      const out = Promise.resolve()
        .then(() => deps.claude?.().use("sample"))
        .then((s) => (typeof s === "function" ? s : undefined));
      // a host that gives nothing, or refuses, is asked again by the next ask
      const forget = () => { if (asked === out) asked = null; };
      void out.then((s) => { if (!s) forget(); }, forget);
      asked = out;
    }
    const out = asked;
    return within(() => out);
  }

  /**
   * Makes the core's `call` of `sample` (`{ input, options, requires }`, as JSON) and answers what came of it:
   * `{ result }`, `{ error }`, or `{ missing }` for no `sample` or one whose `limits()` lack what the call requires.
   * Never rejects.
   * @param {string} call
   * @returns {Promise<string>}
   */
  async function perform(call) {
    try {
      const { input, options, requires } = JSON.parse(call);
      const sample = await found();
      if (!sample) return write({ missing: "sample" });
      if (requires.length) {
        const limits = await within(() => sample.limits?.());
        const lacks = requires.find((/** @type {string} */ r) => !limits?.[r]);
        if (lacks) return write({ missing: lacks });
      }
      try {
        return write({ result: await sample(input, options) });
      } catch (e) {
        const err = /** @type {{ code?: unknown, message?: unknown }} */ (e ?? {});
        return write({ error: { code: err.code, message: err.message } });
      }
    } catch {
      return "";
    }
  }

  return { perform };
}
