// What the kit says of a leg's final text, asked as the page's own eval tool asks it, so a verdict is the in-page loop's.

import { createEvalTool } from "../../../kit/agent/index.js";
import { ENV, openCore } from "../../slice-trial/session.js";

/** @import { Probe } from "./types.d.ts" */

/** Where the code leaves its data: a tool's answer is cut at 16 KB, and a run's state is longer. */
const SLOT = "__requestSuiteProbe";

const CODE = `
const out = { check: await wb.check(), show: await wb.show(), run: null, runError: null };
const taps = out.show.parts.flatMap((p) => p.ports.filter((x) => x.side === "out" && x.seam.startsWith("Event<")).map((x) => x.address));
try { out.run = await wb.run({ seconds: 4, state: true, taps }); }
catch (e) {
  // a workbench with no clock takes no seconds
  try { out.run = await wb.run({ state: true, taps }); } catch (e2) { out.runError = String(e2.message).split("\\n")[0]; }
}
globalThis.${SLOT} = JSON.parse(JSON.stringify(out));
return "ok";
`;

/** @param {any} check wb.check's result */
const errorsOf = (check) => /** @type {any[]} */ (check.diagnostics).filter((d) => d.severity === "error");

/**
 * Opens `text` as the workbench file `file` (its packages are the folders beside it) and checks, shows and plays it.
 * @param {string} file @param {string} text
 * @returns {Promise<Probe>}
 */
export async function probe(file, text) {
  const none = (/** @type {string} */ why) => ({ builds: false, why, check: null, show: null, run: null, runError: null });
  /** @type {{ tool: { execute(input: { code: string }): Promise<string> } }} */
  let made;
  try {
    made = createEvalTool({ core: await openCore(file, text), env: ENV });
  } catch (e) {
    return none(`the text does not open as a workbench file: ${e instanceof Error ? e.message : e}`);
  }
  const g = /** @type {Record<string, any>} */ (globalThis);
  delete g[SLOT];
  const said = await made.tool.execute({ code: CODE });
  const out = g[SLOT];
  delete g[SLOT];
  if (!out) return none(`the probe did not finish: ${said.split("\n")[0]}`);
  const errors = errorsOf(out.check);
  const built = out.show.built && !errors.length;
  return {
    builds: built,
    why: built ? null : (errors[0]?.text ?? out.show.diagnostics[0]?.text ?? "wb show says it does not build").split("\n")[0],
    check: out.check, show: out.show, run: out.run, runError: out.runError,
  };
}
