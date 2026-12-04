// One package example run alone: a one-part workbench, shown on the page. The example is a Program file's default
// export, `($) => <builder chain>`, built through kit/define's `run`, so a build-time read of `$` gets the param's
// declared value and is recorded in the record's `reads`; kit/workbench's `presetOf` wraps the chain, and the composed
// part carries run's record, so kit/run knows which param edits rebuild the part, and `build` is the rebuild it calls
// (the example run again with the new values). No DOM, no Node built-ins: importing the example is the host's.

import { run, BuildError, scanHandleTests, followOverrides, overriddenBy, overridesLost } from "../define/index.js";
import { programOf } from "../define/grammar.js";
import { presetOf, composedOf, isPagePart } from "../workbench/index.js";
import { unsafeName } from "../workbench/alone.js";

/** @import { BuildOptions, BuildDiagnostic } from "../define/define.js" */
/** @import { Overridden } from "../define/sites.js" */
/** @import { Composed } from "../workbench/types.js" */

/**
 * A preset, or why there is none. `composed` is kit/workbench's composed record, null when it did not build, and
 * `plan` its wires as text. `build(part, params, { args })` is createRun's rebuild, and a Grip's preview (kit/define's
 * run, `args`); with `from`, what the record in force was built with, it keeps those edits (`carried`). `diagnostics` are the check's, the example's own warnings among them; the example's B codes when its
 * Program does not build; or H005.
 * @typedef {{ composed: Composed | null, plan: string[], build: ((part: string, params: Record<string, unknown>, more?: { args?: Record<string, unknown>, from?: Overridden }) => Record<string, any>) | null, diagnostics: Array<{ code: string, severity?: string, message: string }> }} Preset
 */

/** @param {unknown} e */
const messageOf = (e) => (e instanceof Error ? e.message : String(e));

/** @param {Preset["diagnostics"]} diagnostics @returns {Preset} */
const none = (diagnostics) => ({ composed: null, plan: [], build: null, diagnostics });

/** @param {string} message @param {unknown} [error]  what was thrown: `run` puts its place in the file on it, as `site` @returns {Preset} */
const refused = (message, error) => {
  const site = /** @type {{ site?: { file: string, loc: import("../parse/ast.js").Loc } } | undefined} */ (error)?.site;
  return none([{ code: "H005", severity: "error", message, ...(site ? { file: site.file, loc: site.loc } : {}) }]);
};

/**
 * The one-part workbench of a built chain, checked and built. What is said of a call made here, not in the example, is
 * placed at the Program's opening: the example has no line for it.
 * @param {any} chain @param {string} name @param {boolean} wirePage @param {BuildOptions} options
 * @returns {{ composed: Composed | null, plan: string[], diagnostics: BuildDiagnostic[] }}
 */
function wrapped(chain, name, wirePage, options) {
  const opening = /** @type {NonNullable<ReturnType<typeof programOf>>} */ (programOf(chain)).root;
  const here = new URL("../workbench/composed.js", import.meta.url).href;
  /** @param {BuildDiagnostic[]} ds */
  const placed = (ds) => ds.map((d) => (d.file === here && opening ? { ...d, file: opening.file, loc: opening.loc } : d));
  try {
    const whole = presetOf(chain, { name, wirePage });
    const diagnostics = placed(whole.check(options));
    if (diagnostics.some((d) => d.severity === "error")) return { composed: null, plan: [], diagnostics };
    return { ...composedOf(whole.build(options)), diagnostics };
  } catch (e) {
    // a call the builder refuses as it is made (a part's name that is no identifier) is thrown, not collected
    if (e instanceof BuildError) return { composed: null, plan: [], diagnostics: placed(e.diagnostics) };
    throw e;
  }
}

/**
 * A rebuild that keeps the argument edits of the record in force, `from`: each stays on the call it was made on, at the
 * address these params give that call, and one whose call they take away is left out (the run says so, N020).
 * @param {(args?: Record<string, unknown>) => ReturnType<typeof run>} attempt  the example built with these params @param {Overridden} from
 */
function carried(attempt, from) {
  /** @type {ReturnType<typeof run> | null} */
  let same = null;
  // an address no call is at any more is thrown
  try { same = attempt(from.args); } catch { /* followed below */ }
  if (same?.record && !overridesLost(from, overriddenBy(same.record)).length) return same;
  const plain = attempt();
  // a Program that builds only with an edit shows its calls in the build with them at their old addresses
  const calls = plain.record ?? same?.record;
  return calls ? attempt(followOverrides(calls, from)) : attempt(from.args);
}

/**
 * H017 for the part that is not named as its Program is, at the Program's opening.
 * @param {Composed} composed @param {{ file: string, loc: import("../parse/ast.js").Loc }} at
 * @returns {BuildDiagnostic[]}
 */
function renamedWarnings(composed, at) {
  return composed.parts.flatMap((p) => (p.program === undefined ? [] : [{
    code: "H017", severity: /** @type {const} */ ("warning"),
    message: `the example's Program is named '${p.program}', and ${unsafeName(p.program)}, so it plays alone as the part '${p.name}'`,
    tip: `rename the Program: ${p.dialect}("${p.name}")`,
    file: at.file, loc: at.loc, range: /** @type {[number, number]} */ ([0, 0]),
  }]));
}

/**
 * Builds one example alone, as the workbench `name`: kit/workbench's `presetOf`, so the page plays each Control of its
 * package's UI that has an Event input.
 * @param {string} name  the workbench's name: the package's, say (lowercase letters, digits and `-`)
 * @param {unknown} programFn  the example's default export
 * @param {BuildOptions} [build]  the example's module scope (kit/define's `moduleScope`)
 * @param {{ wirePage?: boolean, path?: string }} [options]  `wirePage: false` hides every Control, as a test's run needs
 *   (its records go in by `in`); `path`: how a diagnostic of the example's text names its file
 * @returns {Preset}
 */
export function examplePreset(name, programFn, build = {}, { wirePage = true, path } = {}) {
  if (typeof programFn !== "function") return refused(`the example's default export is ${programFn === undefined ? "missing" : `not a function but ${typeof programFn}`}: an example is export default ($) => <builder chain>`);
  const fn = /** @type {(params: any) => unknown} */ (programFn);
  // the Program's own function is not one of its helpers, though the file may declare it at the top level
  const options = build.scope ? { ...build, scope: Object.fromEntries(Object.entries(build.scope).filter(([, v]) => v !== fn)) } : build;
  /** @type {any} */
  let chain = null;
  /** @type {ReturnType<typeof run>} */
  let built;
  // `$` answers the params of the Program `run` is given the return of, so the example is run alone and wrapped after
  try { built = run(($) => (chain = fn($)), options); } catch (e) { return refused(`the example did not make a Program: ${messageOf(e)}`, e); }
  if (!built.record) return none(built.diagnostics);
  const record = built.record;
  const opening = /** @type {{ file: string, loc: import("../parse/ast.js").Loc }} */ (programOf(chain)?.root);
  // only an example that holds Programs has handles, and in any other a chain shaped like one is plain data
  const tested = Object.keys(built.programs).length && typeof build.file === "string" ? scanHandleTests(build.file, path ?? opening.file) : [];
  if (tested.length) return none([...built.diagnostics, ...tested]);
  const made = wrapped(chain, name, wirePage, options);
  if (!made.composed) return none(made.diagnostics);
  return {
    // the one part (the page, when a Control is wired to it, keeps its own), with the record run built: the same
    // Program, with its build-time reads
    composed: { ...made.composed, parts: made.composed.parts.map((p) => (isPagePart(p) ? p : { ...p, record })) },
    plan: made.plan,
    diagnostics: [...made.diagnostics, ...renamedWarnings(made.composed, opening)],
    build(_part, params, more = {}) {
      const attempt = (/** @type {Record<string, unknown> | undefined} */ args) => run(fn, { ...options, values: params, ...(args ? { args } : {}) });
      const again = more.from ? carried(attempt, more.from) : attempt(more.args);
      if (!again.record) throw new Error(`the example did not build with ${JSON.stringify(params)}: ${again.diagnostics.map((d) => `${d.code} ${d.message}`).join("; ")}`);
      return again.record;
    },
  };
}
