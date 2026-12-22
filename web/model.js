// A Program's asks in a Claude artifact: it calls `claude.use("sample")` with the call the core made and hands back
// what `sample` said, as JSON. The core decides everything else (what is asked, of which model, what a reply means);
// this knows only where the bytes go. What comes back is outside data.

import { createClaudeUse, write } from "./claude-use.js";

/**
 * @param {Parameters<typeof createClaudeUse>[0]} deps  `claude` gives the host object
 */
export function createModel(deps) {
  // `use("sample")` and the `sample`'s `limits()` are handshakes with the host, with nothing of the person's to wait
  // for, so they have the time limit. The call itself has none: the first one may wait for the person's consent, and an
  // answer may take minutes.
  const host = createClaudeUse(deps);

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
      const sample = await host.capability("sample", (s) => typeof s === "function");
      if (!sample) return write({ missing: "sample" });
      if (requires.length) {
        const limits = await host.within(() => sample.limits?.());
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
