// A held Program, as its holder's analysis takes it: analyzed by its own Grammar, then lowered once, as its host
// would lower it to run it. One that does not lower has failed like one that did not build, so its holder judges no
// use of it. What lowering found of its frames is kept for `ctx.programs` (programs.js).

import { lowerRecord, LAMBDA_AT } from "./lower.js";
import { readDiagnostics } from "./handle-reads.js";

/** @import * as T from "./define.js" */

/**
 * Lowers a Program that built, keeping its frames' boxes and its Dialect's edges on it. A diagnostic comes back at a
 * line of the file: a lambda's, whose own `loc` is inside its source, at the call that holds it, and a helper's or a
 * constant's at the Program's opening, each with that source and `loc` under `lambda`, as B008 gives them.
 * @param {any} program  the Program (grammar.js) @param {Array<{ name: string, kind: "fn" | "const", src: string }>} units
 * @returns {T.BuildDiagnostic[]}
 */
function lowerHeld(program, units) {
  const record = program.built(units);
  const lowered = lowerRecord(program.g, record);
  program.facts = { extents: lowered.seams?.extents ?? {}, edges: lowered.seams?.edges ?? [] };
  const opening = { file: program.root.file, loc: program.root.loc };
  const lambdas = new Map(lowered.lambdas.map((l) => [l.ref.id, l.src]));
  const named = new Map([...program.g.dialect.library, ...(record.units ?? [])].map((u) => [u.name, u.src]));
  return lowered.diagnostics.map((/** @type {any} */ d) => {
    const severity = d.severity === "warning" ? "warning" : "error";
    const call = d.unit !== undefined ? opening : LAMBDA_AT.get(d);
    if (!call) return { ...d, severity }; // already at its call, or at the Dialect's line
    const src = d.unit !== undefined ? named.get(d.unit) : lambdas.get(d.ref.id);
    return { ...d, severity, tip: d.tip ?? "", file: call.file, loc: call.loc, range: [0, 0], lambda: { src: src ?? "", loc: d.loc } };
  });
}

/**
 * Analyzes a Program another holds, once a build: its own diagnostics, then its lowering's, then S301 for each of its
 * handles read as a value. A lowering error marks it failed in `seen`.
 * @param {any} program @param {T.BuildOptions} options @param {Map<any, { failed: boolean, units: any[] } | null>} seen
 * @returns {T.BuildDiagnostic[]}
 */
export function analyzeHeld(program, options, seen) {
  const { diagnostics } = program.analyze(options, seen);
  const result = /** @type {{ failed: boolean, units: any[] }} */ (seen.get(program));
  const lowering = result.failed ? [] : lowerHeld(program, result.units);
  if (lowering.some((d) => d.severity === "error")) result.failed = true;
  return [...diagnostics, ...lowering, ...readDiagnostics(program)];
}
