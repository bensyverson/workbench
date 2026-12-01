// What a tool is handed (`facts`) and what it may ask (`act`): a tool is outside workbench time, so nothing of it is
// logged. The Core's, over what it holds.

import { TOOL_ACTIONS, actionProblem } from "../define/tool-contract.js";

/** @import { ListedDiagnostic, ActingTool, Facts, Selection } from "./types.js" */

/**
 * @param {object} o
 * @param {() => ListedDiagnostic[]} o.list  the one list
 * @param {(source: string, ds: readonly any[]) => void} o.listedOnce
 * @param {() => import("./load.js").Loaded | null} o.loaded  the load of the text in force
 * @param {(at: Selection) => void} o.select  a line to be shown
 */
export function createToolActs(o) {
  /** What reads each fact: every name in TOOL_FACTS has one. @type {Record<string, () => unknown>} */
  const FACTS = { diagnostics: () => o.list() };
  /** A value copied and frozen all the way down. @param {any} v @returns {any} */
  const handed = (v) => (v !== null && typeof v === "object" ? Object.freeze(Array.isArray(v) ? v.map(handed) : Object.fromEntries(Object.entries(v).map(([k, x]) => [k, handed(x)]))) : v);

  /**
   * Why a tool's reveal cannot be done, or null: the editor holds the workbench file (or the preset's example) and no other.
   * @param {{ file: string, line: number }} at @returns {{ message: string, fix: string } | null}
   */
  function unshowable({ file, line }) {
    const loaded = o.loaded();
    if (!loaded?.sourceName) return { message: "there is no text to show a line of", fix: "open a workbench" };
    if (file !== loaded.sourceName) return { message: `the editor holds ${loaded.sourceName}, not ${file}, so line ${line} of it cannot be shown`, fix: `open ${file} in your own editor` };
    const lines = loaded.source.split("\n").length;
    return line > lines ? { message: `${file} has ${lines} lines, so line ${line} cannot be shown: the diagnostic is of an earlier text`, fix: "reveal a diagnostic of the text in force" } : null;
  }

  /**
   * One action a tool's view asked for. A refusal is listed under `tool`, once.
   * @param {ActingTool} tool @param {string} action @param {unknown} data @returns {boolean} whether it was done
   */
  function act(tool, action, data) {
    const who = `${tool.name}.view.${tool.view}`;
    const refuse = (/** @type {"H018" | "H019"} */ code, /** @type {string} */ message, /** @type {string} */ fix) => {
      o.listedOnce("tool", [{ code, severity: "error", message: `${who}: ${message}`, fix }]);
      return false;
    };
    if (!Object.hasOwn(TOOL_ACTIONS, action)) return refuse("H018", `"${action}" is no action`, `use one of: ${Object.keys(TOOL_ACTIONS).join(", ")}`);
    if (!tool.acts.includes(action)) return refuse("H018", `it asked to ${action}, which the tool's acts does not name`, `declare it: acts: ["${action}"]`);
    const problem = actionProblem(action, data);
    if (problem) return refuse("H018", `${action} ${problem}`, TOOL_ACTIONS[action].fix);
    // reveal is the only action there is
    const at = /** @type {{ file: string, line: number }} */ (data);
    const no = unshowable(at);
    if (no) return refuse("H019", no.message, no.fix);
    o.select(Object.freeze({ file: at.file, line: at.line }));
    return true;
  }

  return {
    /**
     * What a tool that reads these facts is handed: plain frozen copies, by name.
     * @param {readonly string[]} reads @returns {Facts}
     */
    facts: (reads) => Object.freeze(Object.fromEntries(reads.map((name) => [name, handed(FACTS[name]())]))),
    act,
  };
}
