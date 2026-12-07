// The in-page agent's thin layer: it calls `claude.use("sample")` with the prompt and the one tool the core made, and forwards
// each call of the tool and its answer to the core. The core decides everything else (what is asked, what a call may write,
// what an error means); this knows only where the bytes go.

/**
 * @typedef {object} Sample
 * @property {(prompt: string, options: { tools: any[], signal: AbortSignal, onText: (u: { text: string }) => void }) => Promise<{ text: string, truncated: boolean }>} call
 * @property {() => Promise<{ tools?: unknown } | undefined>} limits
 */

/**
 * @param {{ core: (op: string, args: any[]) => Promise<any>, claude?: () => any, log?: () => ((line: string) => void) | undefined }} deps  `core` calls an op on the editor core; `claude` gives the host object; `log` gives the Events panel's line writer while the panel is on (what the host sends `sample`'s callers, for a person to read: no behavior hangs on it)
 */
export function createAgent(deps) {
  /** @type {Map<number, AbortController>} */
  const aborts = new Map();
  /** @type {any} */
  let sample = null;

  /** Asks the host for `sample`; the Ask view appears when it resolves and takes tools. It never resolves where there is no host. */
  async function probe() {
    try {
      const asked = deps.claude?.()?.use?.("sample");
      if (!asked || typeof asked.then !== "function") return;
      const s = await asked;
      const limits = typeof s?.limits === "function" ? await s.limits() : null;
      if (typeof s !== "function" && typeof s?.sample !== "function") return;
      if (!limits?.tools) return;
      sample = typeof s === "function" ? s : s.sample.bind(s);
      await deps.core("agentenable", [1]);
    } catch { /* no host, or none that samples: the page has no Ask view */ }
  }

  /** A fresh core (after a restart) is told again that `sample` is there. */
  async function reenable() {
    // the requests of the core that is gone are over, and the new core numbers its own from 1 again: what they still say must not reach it
    for (const controller of aborts.values()) controller.abort();
    aborts.clear();
    if (sample) await deps.core("agentenable", [1]);
  }

  /**
   * Calls `sample` for request `id`. Each call of the tool goes to the core, whose answer is the tool's result; the end is
   * told to the core by its code, never judged here.
   * @param {number} id
   * @param {string} prompt
   * @param {string} toolJson  `{ name, description, inputSchema }`
   */
  async function ask(id, prompt, toolJson) {
    const controller = new AbortController();
    aborts.set(id, controller);
    let said = "";
    const mine = () => aborts.get(id) === controller;
    const note = (/** @type {string} */ line) => deps.log?.()?.(`sample ${id} ${line}`);
    try {
      note(`start prompt=${prompt.length}`);
      const described = JSON.parse(toolJson);
      const tool = {
        ...described,
        async execute(/** @type {{ code?: unknown }} */ input) {
          if (!mine()) return "Error: the request is over, so the code was not run and nothing was written.";
          const r = await deps.core("agenttool", [id, typeof input?.code === "string" ? input.code : ""]);
          return typeof r?.result === "string" ? r.result : "Error: the page could not run the code";
        },
      };
      // a host that never answers the abort must not leave the request running: the abort itself ends the wait
      const aborted = new Promise((_, reject) => {
        controller.signal.addEventListener("abort", () => reject({ code: "cancelled", text: said }));
      });
      const result = await Promise.race([aborted, sample(prompt, {
        tools: [tool],
        signal: controller.signal,
        onText: (/** @type {{ text: string }} */ u) => {
          note(typeof u?.text === "string" ? `text length=${u.text.length} delta=${u.text.length - said.length}` : `text of an unexpected shape: ${typeof u} ${u && typeof u === "object" ? Object.keys(u).join(",") : ""}`);
          said = u.text;
          if (mine()) void deps.core("agenttext", [id, u.text]);
        },
      })]);
      if (!mine()) return;
      note(`end text=${String(result?.text ?? "").length} truncated=${result?.truncated ? 1 : 0}`);
      await deps.core("agentdone", [id, String(result?.text ?? ""), result?.truncated ? 1 : 0]);
    } catch (e) {
      if (!mine()) return;
      const err = /** @type {{ code?: unknown, reason?: unknown, text?: unknown }} */ (e ?? {});
      note(`failed code=${String(err.code ?? "")} text=${typeof err.text === "string" ? err.text.length : said.length}`);
      const text = typeof err.text === "string" ? err.text : said;
      await deps.core("agentfailed", [id, typeof err.code === "string" ? err.code : "", typeof err.reason === "string" ? err.reason : "", text]);
    } finally {
      if (mine()) aborts.delete(id);
    }
  }

  /** Aborts the `sample` call of request `id`. @param {number} id */
  function abort(id) {
    aborts.get(id)?.abort();
  }

  return { probe, reenable, ask, abort };
}
